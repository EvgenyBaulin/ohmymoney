//! HKDF with HMAC-SHA-256 (RFC 5869): one secret, several keys that say what they are for. The
//! sync key never seals anything itself; the journal and the snapshot each get a key of their
//! own from it, so a key that leaks from one use says nothing about the other.

use crate::hmac_sha256::{self, CODE_BYTE_COUNT, HmacSha256};

/// More than 255 blocks of output is not defined by the RFC.
pub const MAX_OUTPUT_BYTE_COUNT: usize = 255 * CODE_BYTE_COUNT;

/// Step 1: a pseudorandom key from the input key material. An empty salt is a salt of 32 zero
/// bytes, as the RFC says.
pub fn extract(salt: &[u8], input_key_material: &[u8]) -> [u8; CODE_BYTE_COUNT] {
    if salt.is_empty() {
        return hmac_sha256::code(&[0u8; CODE_BYTE_COUNT], input_key_material);
    }
    hmac_sha256::code(salt, input_key_material)
}

/// Step 2: `length` bytes of keys from the pseudorandom key and the purpose `info`. `None`
/// beyond `MAX_OUTPUT_BYTE_COUNT` (or for a negative length).
pub fn expand(pseudorandom_key: &[u8], info: &[u8], length: i64) -> Option<Vec<u8>> {
    let length = usize::try_from(length).ok()?;
    if length > MAX_OUTPUT_BYTE_COUNT {
        return None;
    }
    let mac = HmacSha256::new(pseudorandom_key);
    let mut output = Vec::with_capacity(length + CODE_BYTE_COUNT);
    let mut previous: Vec<u8> = Vec::new();
    let mut counter: u8 = 1;
    while output.len() < length {
        let mut message = previous.clone();
        message.extend_from_slice(info);
        message.push(counter);
        previous = mac.authentication_code(&message).to_vec();
        output.extend_from_slice(&previous);
        counter = counter.wrapping_add(1);
    }
    output.truncate(length);
    Some(output)
}

/// Both steps.
pub fn derive_key(input_key_material: &[u8], salt: &[u8], info: &[u8], length: i64) -> Option<Vec<u8>> {
    expand(&extract(salt, input_key_material), info, length)
}
