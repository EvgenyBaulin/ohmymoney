//! PBKDF2 with HMAC-SHA-256 as the pseudorandom function (RFC 8018, section 5.2), over
//! RustCrypto's `pbkdf2`. This is how the archive password becomes a 256-bit key; the iteration
//! count lives in the archive header, so raising the recommendation keeps old archives readable.

/// Upper bound on the derived key; the format asks for 32 bytes, the bound only keeps a
/// malformed header from making us allocate without end.
pub const MAXIMUM_KEY_BYTE_COUNT: usize = 4096;

/// The key, or `None` for parameters PBKDF2 does not define (no iteration, no key, or a key
/// beyond the bound) — where the Swift core stops on a precondition.
pub fn derive_key(password: &[u8], salt: &[u8], iterations: u32, key_byte_count: usize) -> Option<Vec<u8>> {
    if iterations < 1 || !(1..=MAXIMUM_KEY_BYTE_COUNT).contains(&key_byte_count) {
        return None;
    }
    let mut key = vec![0u8; key_byte_count];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password, salt, iterations, &mut key);
    Some(key)
}

/// The password is taken as UTF-8, exactly as given: this is the primitive of RFC 8018. The
/// archive normalises its password to NFC first (`EncryptionHeader::password_bytes`).
pub fn derive_key_text(password: &str, salt: &[u8], iterations: u32, key_byte_count: usize) -> Option<Vec<u8>> {
    derive_key(password.as_bytes(), salt, iterations, key_byte_count)
}
