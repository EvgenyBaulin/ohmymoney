//! What the archive tests share: hex from the RFCs, a stand-in cipher, a seeded generator and a
//! small archive of the layout the format prescribes.
#![allow(dead_code)]

use std::collections::BTreeMap;

use core_archive::archive_paths;
use core_archive::cipher::{ArchiveCipher, CipherError};
use core_archive::encryption_header::TAG_BYTE_COUNT;
use core_archive::hmac_sha256::{self, HmacSha256};
use core_archive::sha256;
use core_archive::{ArchiveBuilder, Metadata};
use core_kit::DateOnly;
use core_kit::model::seams::RandomSource;

/// Hexadecimal literal from an RFC turned into bytes. Whitespace is ignored so the vectors can
/// be pasted in the grouping the document uses.
pub fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<u8> = hex.chars().filter_map(|c| c.to_digit(16)).map(|d| d as u8).collect();
    assert!(digits.len().is_multiple_of(2), "a hexadecimal string needs an even number of digits");
    digits.chunks(2).map(|pair| (pair[0] << 4) | pair[1]).collect()
}

pub fn repeated(byte: u8, count: usize) -> Vec<u8> {
    vec![byte; count]
}

/// Stand-in for AES-256-GCM used by the archive tests.
///
/// It checks the *format*, not the cryptography: a keystream of SHA-256 blocks over
/// `key || nonce || counter`, and an HMAC-SHA-256 over `nonce || ciphertext` truncated to the 16
/// bytes AES-GCM would spend on its tag — the same stand-in the Swift tests use, byte for byte.
#[derive(Debug, Clone, Copy, Default)]
pub struct TestCipher;

impl TestCipher {
    fn keystream(count: usize, key: &[u8], nonce: &[u8]) -> Vec<u8> {
        let mut stream = Vec::with_capacity(count + 32);
        let mut counter: u32 = 0;
        while stream.len() < count {
            let mut block = key.to_vec();
            block.extend_from_slice(nonce);
            block.extend_from_slice(&counter.to_be_bytes());
            stream.extend_from_slice(&sha256::hash(&block));
            counter += 1;
        }
        stream
    }

    fn tag(key: &[u8], nonce: &[u8], ciphertext: &[u8]) -> Vec<u8> {
        let mut message = nonce.to_vec();
        message.extend_from_slice(ciphertext);
        HmacSha256::new(key).authentication_code(&message)[..TAG_BYTE_COUNT].to_vec()
    }
}

impl ArchiveCipher for TestCipher {
    fn seal(&self, plaintext: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, CipherError> {
        let stream = Self::keystream(plaintext.len(), key, nonce);
        let mut output: Vec<u8> = plaintext.iter().zip(&stream).map(|(p, s)| p ^ s).collect();
        let tag = Self::tag(key, nonce, &output);
        output.extend_from_slice(&tag);
        Ok(output)
    }

    fn open(&self, sealed: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, CipherError> {
        if sealed.len() < TAG_BYTE_COUNT {
            return Err(CipherError::SealedTooShort);
        }
        let (ciphertext, received) = sealed.split_at(sealed.len() - TAG_BYTE_COUNT);
        if !hmac_sha256::equal(received, &Self::tag(key, nonce, ciphertext)) {
            return Err(CipherError::AuthenticationFailed);
        }
        let stream = Self::keystream(ciphertext.len(), key, nonce);
        Ok(ciphertext.iter().zip(&stream).map(|(c, s)| c ^ s).collect())
    }
}

/// Deterministic generator for the tests: the archive format needs a salt and a nonce, the tests
/// need the same ones every run.
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64 { state: seed }
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut result = self.state;
        result = (result ^ (result >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        result = (result ^ (result >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        result ^ (result >> 31)
    }
}

impl RandomSource for SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.next()
    }
}

pub fn counts(pairs: &[(&str, i64)]) -> BTreeMap<String, i64> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

pub fn metadata(schema_version: i64, created_at: DateOnly, row_counts: &[(&str, i64)]) -> Metadata {
    Metadata {
        app_version: "1.0.0".into(),
        schema_version,
        created_at,
        platform: "macOS".into(),
        row_counts: counts(row_counts),
    }
}

/// A small archive with the layout the transfer format prescribes.
pub fn sample_builder_with(schema_version: i64, created_at: DateOnly) -> ArchiveBuilder {
    let mut builder = ArchiveBuilder::new(metadata(schema_version, created_at, &[("transactions", 2), ("people", 1)]));
    builder.add(archive_paths::DATABASE, vec![0x53, 0x51, 0x4C, 0x69, 0x74, 0x65]).unwrap();
    builder
        .add_text(
            &archive_paths::csv("transactions"),
            "id,date,amount\n1,2026-09-17,250.0000\n2,2026-09-18,-120.0000\n",
        )
        .unwrap();
    builder.add_text(&archive_paths::csv("people"), "id,name\n1,Sample\n").unwrap();
    builder.add_text(archive_paths::SETTINGS, "{\"language\":\"ru\"}").unwrap();
    builder
}

pub fn sample_builder() -> ArchiveBuilder {
    sample_builder_with(7, DateOnly::new(2026, 9, 18))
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

/// `count` bytes of SplitMix64 from `seed`, the low byte of each word: the drawn bytes of the
/// Swift vectors.
pub fn drawn_bytes(count: usize, seed: u64) -> Vec<u8> {
    let mut source = SplitMix64::new(seed);
    (0..count).map(|_| source.next() as u8).collect()
}
