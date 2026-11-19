//! The key of the exchange between devices, its recovery code and the keys taken from it.
//!
//! The key is 32 random bytes, made once on the first device and kept in the keychain of every
//! device that joins (the platform's job, never the database's, the archive's or the journal's).
//! It seals nothing itself: the journal files and the snapshot each take a key of their own from
//! it (`hkdf`). A device that lost it is given it back by the recovery code, the same 32 bytes as
//! 24 words of BIP-39.

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

use core_kit::model::seams::RandomSource;

use crate::{hkdf, sha256};

/// The English word list of BIP-39: 2048 words, in their order. A word's place is its 11-bit
/// value, so the list is part of the recovery code's format and never changes; a test checks its
/// SHA-256 against the published list.
pub fn recovery_word_list() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| include_str!("data/bip39_english.txt").split_whitespace().collect())
}

pub mod recovery_code {
    use super::*;

    pub const WORD_COUNT: usize = 24;
    pub const ENTROPY_BYTE_COUNT: usize = 32;

    /// Why typed words are not a recovery code. `index` counts from 0.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum Problem {
        WrongCount {
            found: usize,
        },
        UnknownWord {
            index: usize,
        },
        /// Every word is known but the last bits do not match: a word is wrong or two are swapped.
        Checksum,
    }

    /// The 24 words of `entropy` (exactly 32 bytes; `None` otherwise).
    pub fn words(entropy: &[u8]) -> Option<Vec<String>> {
        if entropy.len() != ENTROPY_BYTE_COUNT {
            return None;
        }
        let mut bits = entropy.to_vec();
        bits.push(sha256::hash(entropy)[0]);
        let list = recovery_word_list();
        Some((0..WORD_COUNT).map(|index| list[value_at(&bits, index * 11)].to_string()).collect())
    }

    /// Swift's `Character.isWhitespace` for the separators a typed code may have.
    fn is_separator(character: char) -> bool {
        character.is_whitespace() || matches!(character, ',' | ';' | '-')
    }

    /// The 32 bytes the words stand for. Spaces, line breaks, commas and case do not matter; a
    /// word may be typed by its first four letters, which in this list name exactly one word.
    pub fn entropy(text: &str) -> Result<Vec<u8>, Problem> {
        let lowered = text.to_lowercase();
        let typed: Vec<&str> = lowered.split(is_separator).filter(|word| !word.is_empty()).collect();
        if typed.len() != WORD_COUNT {
            return Err(Problem::WrongCount { found: typed.len() });
        }
        let mut values = Vec::with_capacity(WORD_COUNT);
        for (index, word) in typed.iter().enumerate() {
            values.push(value_of(word).ok_or(Problem::UnknownWord { index })?);
        }
        let mut bits = [0u8; ENTROPY_BYTE_COUNT + 1];
        for (index, value) in values.iter().enumerate() {
            for bit in 0..11 {
                if value & (1 << (10 - bit)) != 0 {
                    let position = index * 11 + bit;
                    bits[position / 8] |= 0x80 >> (position % 8);
                }
            }
        }
        let entropy = bits[..ENTROPY_BYTE_COUNT].to_vec();
        if sha256::hash(&entropy)[0] != bits[ENTROPY_BYTE_COUNT] {
            return Err(Problem::Checksum);
        }
        Ok(entropy)
    }

    /// The place of each word, and of each first four letters (the first word that has them).
    type Indexes = (HashMap<&'static str, usize>, HashMap<String, usize>);

    fn indexes() -> &'static Indexes {
        static INDEXES: OnceLock<Indexes> = OnceLock::new();
        INDEXES.get_or_init(|| {
            let list = recovery_word_list();
            let exact = list.iter().enumerate().map(|(i, w)| (*w, i)).collect();
            let mut prefixes = HashMap::new();
            for (index, word) in list.iter().enumerate() {
                let prefix: String = word.chars().take(4).collect();
                prefixes.entry(prefix).or_insert(index);
            }
            (exact, prefixes)
        })
    }

    /// The place of a word in the list, by the whole word or by its first four letters.
    pub fn value_of(word: &str) -> Option<usize> {
        let (exact, prefixes) = indexes();
        if let Some(value) = exact.get(word) {
            return Some(*value);
        }
        if word.chars().count() < 4 {
            return None;
        }
        let prefix: String = word.chars().take(4).collect();
        prefixes.get(&prefix).copied()
    }

    /// The 11 bits of `bytes` that start at bit `offset`, the most significant first.
    fn value_at(bytes: &[u8], offset: usize) -> usize {
        let mut value = 0;
        for bit in offset..offset + 11 {
            let set = bytes[bit / 8] & (0x80 >> (bit % 8)) != 0;
            value = (value << 1) | usize::from(set);
        }
        value
    }
}

/// The generator of the operating system as a `RandomSource`. A system that cannot give random
/// bytes leaves the word at zero, and the next words differ only if the system recovers — the
/// app never runs where it cannot.
pub struct SystemRandom;

impl RandomSource for SystemRandom {
    fn next_u64(&mut self) -> u64 {
        let mut word = [0u8; 8];
        let _ = getrandom::fill(&mut word);
        u64::from_le_bytes(word)
    }
}

/// What a key is used for. Each purpose has its own key, derived with its own label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Purpose {
    Journal,
    Snapshot,
}

impl Purpose {
    pub const ALL: [Purpose; 2] = [Purpose::Journal, Purpose::Snapshot];

    pub fn raw_value(self) -> &'static str {
        match self {
            Purpose::Journal => "ohmymoney sync journal v1",
            Purpose::Snapshot => "ohmymoney sync snapshot v1",
        }
    }
}

const SALT: &[u8] = b"OhMyMoney sync key";

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SyncKey {
    /// The secret. Never logged: `Debug` and `Display` name no byte of it.
    pub bytes: [u8; 32],
}

impl SyncKey {
    pub const BYTE_COUNT: usize = 32;

    /// `None` unless exactly 32 bytes.
    pub fn new(bytes: &[u8]) -> Option<SyncKey> {
        Some(SyncKey { bytes: bytes.try_into().ok()? })
    }

    /// A new key from `generator` — the system's own generator in the app, a seeded one in tests.
    /// Bytes from 64-bit words, the low byte first.
    pub fn generate(generator: &mut dyn RandomSource) -> SyncKey {
        let mut bytes = [0u8; 32];
        let mut filled = 0;
        while filled < 32 {
            let mut word = generator.next_u64();
            for _ in 0..8 {
                if filled == 32 {
                    break;
                }
                bytes[filled] = word as u8;
                word >>= 8;
                filled += 1;
            }
        }
        SyncKey { bytes }
    }

    /// A new key from the system's generator.
    pub fn generate_system() -> SyncKey {
        SyncKey::generate(&mut SystemRandom)
    }

    /// The key typed back from its recovery code.
    pub fn recover(words: &str) -> Result<SyncKey, recovery_code::Problem> {
        let entropy = recovery_code::entropy(words)?;
        SyncKey::new(&entropy).ok_or(recovery_code::Problem::Checksum)
    }

    /// The 24 words of the recovery sheet.
    pub fn recovery_words(&self) -> Vec<String> {
        recovery_code::words(&self.bytes).unwrap_or_default()
    }

    /// The 32-byte AES-256 key for `purpose`.
    pub fn key(&self, purpose: Purpose) -> Vec<u8> {
        hkdf::derive_key(&self.bytes, SALT, purpose.raw_value().as_bytes(), 32).unwrap_or_default()
    }

    /// Eight hex digits that tell two devices' keys apart without showing either: the start of
    /// the SHA-256 of a key derived for nothing else.
    pub fn fingerprint(&self) -> String {
        let derived = hkdf::derive_key(&self.bytes, SALT, b"ohmymoney sync fingerprint", 32).unwrap_or_default();
        sha256::hex_digest(&derived)[..8].to_string()
    }
}

impl fmt::Display for SyncKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SyncKey({})", self.fingerprint())
    }
}

impl fmt::Debug for SyncKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
