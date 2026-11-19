//! SHA-256 (FIPS 180-4, RFC 6234), as the archive digests every file it carries. The primitive
//! is RustCrypto's `sha2`; this module keeps the shape the rest of the core asks for — one-shot
//! digests, lower-case hex, an incremental hasher — and the tests hold it to the RFC vectors.

use sha2::Digest;

pub const DIGEST_BYTE_COUNT: usize = 32;
pub const BLOCK_BYTE_COUNT: usize = 64;

/// An incremental SHA-256: content that arrives in pieces is hashed without being held whole.
#[derive(Clone, Default)]
pub struct Sha256 {
    inner: sha2::Sha256,
}

impl Sha256 {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.inner.update(bytes);
    }

    /// The digest of everything given so far.
    pub fn finalize(self) -> [u8; DIGEST_BYTE_COUNT] {
        self.inner.finalize().into()
    }
}

/// The digest of `bytes`.
pub fn hash(bytes: &[u8]) -> [u8; DIGEST_BYTE_COUNT] {
    sha2::Sha256::digest(bytes).into()
}

/// The digest of the UTF-8 of `text`.
pub fn hash_text(text: &str) -> [u8; DIGEST_BYTE_COUNT] {
    hash(text.as_bytes())
}

/// Lower-case hex of the digest of `bytes`: the spelling the manifest and the attachments use.
pub fn hex_digest(bytes: &[u8]) -> String {
    hex_string(&hash(bytes))
}

/// Lower-case hex of the digest of the UTF-8 of `text`.
pub fn hex_digest_text(text: &str) -> String {
    hex_digest(text.as_bytes())
}

/// Lower-case hex, two digits a byte.
pub fn hex_string(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0F)]));
    }
    text
}
