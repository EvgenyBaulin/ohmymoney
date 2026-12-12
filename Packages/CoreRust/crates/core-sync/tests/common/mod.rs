//! Helpers shared by the tests of the exchange. Synthetic data only.
#![allow(dead_code)]

use core_sync::*;

/// `2026-10-21T10:MM:SSZ` (or another day), `s` seconds after ten.
pub fn at_on(day: &str, s: i64) -> SyncInstant {
    SyncInstant::new(&format!("{day}T10:{:02}:{:02}Z", s / 60, s % 60)).unwrap()
}

pub fn at(s: i64) -> SyncInstant {
    at_on("2026-10-21", s)
}

pub fn stamp_on(day: &str, time: i64, device: &str) -> VersionStamp {
    VersionStamp::new(at_on(day, time), device)
}

pub fn stamp(time: i64, device: &str) -> VersionStamp {
    stamp_on("2026-10-21", time, device)
}

/// An entry of the main test file: a note, an amount, a flag and a null.
pub fn entry_full(
    uuid: &str,
    op: SyncOp,
    note: &str,
    time: i64,
    base: Option<VersionStamp>,
    table: &str,
    amount: i64,
) -> SyncEntry {
    let mut e = SyncEntry::new(
        table,
        uuid,
        op,
        fields([
            ("note", SyncValue::string(note)),
            ("amount_e4", SyncValue::Int(amount)),
            ("flag", SyncValue::Bool(true)),
            ("x", SyncValue::Null),
        ]),
        at(time),
    );
    e.base = base;
    e
}

pub fn entry(uuid: &str, op: SyncOp, note: &str, time: i64) -> SyncEntry {
    entry_full(uuid, op, note, time, None, "transactions", 1_000_000)
}

pub fn entry_on(uuid: &str, op: SyncOp, note: &str, time: i64, base: VersionStamp) -> SyncEntry {
    entry_full(uuid, op, note, time, Some(base), "transactions", 1_000_000)
}

pub type NamedFile = (JournalFile, String, Vec<u8>);

pub fn file(device: &str, seq: i64, entries: Vec<SyncEntry>) -> NamedFile {
    let f = JournalFile::new(device, &format!("Name {device}"), seq, entries);
    let name = f.name();
    let data = JournalCoder::encode(&f, &IdentityCodec).unwrap();
    (f, name, data)
}

pub fn state(files: &[NamedFile]) -> Result<SyncState, SyncError> {
    let mut s = SyncState::new();
    for (f, n, d) in files {
        s.ingest(f, n, d)?;
    }
    Ok(s)
}

pub fn permutations<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = Vec::new();
    for i in 0..items.len() {
        let mut rest = items.to_vec();
        let x = rest.remove(i);
        for p in permutations(&rest) {
            let mut order = vec![x.clone()];
            order.extend(p);
            out.push(order);
        }
    }
    out
}

pub struct SplitMix {
    pub s: u64,
}

impl SplitMix {
    pub fn next(&mut self) -> u64 {
        self.s = self.s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        if items.len() <= 1 {
            return;
        }
        let mut i = items.len() - 1;
        while i > 0 {
            let j = (self.next() % (i as u64 + 1)) as usize;
            items.swap(i, j);
            i -= 1;
        }
    }
}

pub fn note(value: &str) -> SyncValue {
    SyncValue::string(value)
}

/// The error a seam failed with, as a `SyncError`.
pub fn sync_error(error: SeamError) -> SyncError {
    SyncError::of(&error).cloned().expect("a SyncError")
}

/// A stand-in for AES-256-GCM that checks the format, not the cryptography: a keystream from
/// FNV-1a over key, nonce and counter, and a 16-byte tag over key, nonce and ciphertext — the
/// one of the Swift tests, byte for byte. The real cipher is checked against published vectors
/// in core-archive.
pub struct FakeCipher;

impl FakeCipher {
    fn mix(bytes: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in bytes {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }

    fn stream(count: usize, key: &[u8], nonce: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut counter: u64 = 0;
        while out.len() < count {
            let mut seed = key.to_vec();
            seed.extend_from_slice(nonce);
            seed.extend_from_slice(&counter.to_le_bytes());
            out.extend_from_slice(&Self::mix(&seed).to_le_bytes());
            counter += 1;
        }
        out.truncate(count);
        out
    }

    /// Associated data goes after the nonce and after the key: without any, the tag of before.
    fn tag(key: &[u8], nonce: &[u8], aad: &[u8], cipher: &[u8]) -> Vec<u8> {
        let a = Self::mix(&[key, nonce, aad, cipher].concat());
        let b = Self::mix(&[cipher, nonce, key, aad].concat());
        [a.to_le_bytes(), b.to_le_bytes()].concat()
    }
}

impl core_archive::ArchiveCipher for FakeCipher {
    fn seal(&self, plaintext: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, core_archive::CipherError> {
        self.seal_authenticating(plaintext, key, nonce, &[])
    }

    fn open(&self, sealed: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, core_archive::CipherError> {
        self.open_authenticating(sealed, key, nonce, &[])
    }

    fn seal_authenticating(
        &self,
        plaintext: &[u8],
        key: &[u8],
        nonce: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, core_archive::CipherError> {
        let s = Self::stream(plaintext.len(), key, nonce);
        let c: Vec<u8> = plaintext.iter().zip(s).map(|(p, k)| p ^ k).collect();
        let tag = Self::tag(key, nonce, aad, &c);
        Ok([c, tag].concat())
    }

    fn open_authenticating(
        &self,
        sealed: &[u8],
        key: &[u8],
        nonce: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, core_archive::CipherError> {
        if sealed.len() < 16 {
            return Err(core_archive::CipherError::SealedTooShort);
        }
        let (c, tag) = sealed.split_at(sealed.len() - 16);
        if tag != Self::tag(key, nonce, aad, c).as_slice() {
            return Err(core_archive::CipherError::AuthenticationFailed);
        }
        let s = Self::stream(c.len(), key, nonce);
        Ok(c.iter().zip(s).map(|(c, k)| c ^ k).collect())
    }
}

pub fn fake_codec(key: &[u8], nonce: u8, accepts_plain: bool) -> SealedPayloadCodec {
    SealedPayloadCodec::with_nonces(Box::new(FakeCipher), key, accepts_plain, Box::new(move || vec![nonce; 12]))
}
/// Standard base64 with padding, as Foundation's `base64EncodedString()` writes it.
pub fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let triple = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            if index <= chunk.len() {
                text.push(char::from(ALPHABET[((triple >> (18 - 6 * index)) & 0x3F) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// Base64 back to bytes; `None` for a character outside the alphabet.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}
