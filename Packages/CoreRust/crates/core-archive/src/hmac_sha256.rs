//! HMAC-SHA-256 (RFC 2104, FIPS 198-1) over RustCrypto's `hmac`. The keyed state is built once
//! and cloned for every code, so PBKDF2 and HKDF pay for the key only once.

use hmac::{Hmac, Mac};

pub const CODE_BYTE_COUNT: usize = crate::sha256::DIGEST_BYTE_COUNT;

type Inner = Hmac<sha2::Sha256>;

#[derive(Clone)]
pub struct HmacSha256 {
    keyed: Inner,
}

impl HmacSha256 {
    /// A key longer than one block is replaced by its digest, a shorter one is zero-padded —
    /// what the RFC asks, done by the primitive.
    pub fn new(key: &[u8]) -> Self {
        // HMAC takes a key of any length, so this never fails.
        let keyed = <Inner as hmac::digest::KeyInit>::new_from_slice(key)
            .unwrap_or_else(|_| <Inner as hmac::digest::KeyInit>::new(&Default::default()));
        HmacSha256 { keyed }
    }

    pub fn new_text(key: &str) -> Self {
        Self::new(key.as_bytes())
    }

    pub fn authentication_code(&self, message: &[u8]) -> [u8; CODE_BYTE_COUNT] {
        let mut mac = self.keyed.clone();
        mac.update(message);
        mac.finalize().into_bytes().into()
    }

    pub fn authentication_code_text(&self, message: &str) -> [u8; CODE_BYTE_COUNT] {
        self.authentication_code(message.as_bytes())
    }
}

/// The code of `message` under `key`.
pub fn code(key: &[u8], message: &[u8]) -> [u8; CODE_BYTE_COUNT] {
    HmacSha256::new(key).authentication_code(message)
}

/// Constant-time comparison: a tag compared byte by byte with an early exit would leak how much
/// of it was right.
pub fn equal(lhs: &[u8], rhs: &[u8]) -> bool {
    if lhs.len() != rhs.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in lhs.iter().zip(rhs) {
        difference |= left ^ right;
    }
    difference == 0
}
