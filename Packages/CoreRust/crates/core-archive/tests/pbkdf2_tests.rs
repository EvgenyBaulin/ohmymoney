//! PBKDF2-HMAC-SHA256 matches the RFC 6070 vectors (the SHA-256 variants published for it).
#![allow(non_snake_case)]

mod common;

use common::repeated;
use core_archive::hmac_sha256;
use core_archive::pbkdf2;
use core_archive::sha256::hex_string;

fn derive(password: &str, salt: &str, iterations: u32, length: usize) -> String {
    hex_string(&pbkdf2::derive_key_text(password, salt.as_bytes(), iterations, length).unwrap())
}

#[test]
fn oneIteration() {
    assert_eq!(derive("password", "salt", 1, 32), "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b");
}

#[test]
fn twoIterations() {
    assert_eq!(derive("password", "salt", 2, 32), "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43");
}

#[test]
fn fourThousandNinetySixIterations() {
    assert_eq!(
        derive("password", "salt", 4096, 32),
        "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a"
    );
}

#[test]
fn longPasswordAndSaltWithFortyByteKey() {
    assert_eq!(
        derive("passwordPASSWORDpassword", "saltSALTsaltSALTsaltSALTsaltSALTsalt", 4096, 40),
        "348c89dbcbd32b2f32d814b8116e84cf2b17347ebc1800181c4e2a1fb8dd53e1c635518c7dac47e9"
    );
}

#[test]
fn embeddedNullBytesAreSignificant() {
    let key = pbkdf2::derive_key(b"pass\0word", b"sa\0lt", 4096, 16).unwrap();
    assert_eq!(hex_string(&key), "89b69d0516f829893c696226650a8687");
}

#[test]
fn keyLengthIsHonouredBetweenBlockBoundaries() {
    let full = pbkdf2::derive_key_text("password", b"salt", 2, 64).unwrap();
    for length in [1, 31, 32, 33, 64] {
        let short = pbkdf2::derive_key_text("password", b"salt", 2, length).unwrap();
        assert_eq!(short, full[..length]);
    }
}

#[test]
fn differentSaltsGiveDifferentKeys() {
    let first = pbkdf2::derive_key_text("password", &repeated(0x01, 16), 100, 32).unwrap();
    let second = pbkdf2::derive_key_text("password", &repeated(0x02, 16), 100, 32).unwrap();
    assert_ne!(first, second);
}

#[test]
fn anAllZeroSaltAndAnEmptySaltAreDifferentInputs() {
    let zero_salt = pbkdf2::derive_key_text("password", &repeated(0x00, 16), 10, 32).unwrap();
    let empty_salt = pbkdf2::derive_key_text("password", &[], 10, 32).unwrap();
    assert_eq!(zero_salt.len(), 32);
    assert_eq!(empty_salt.len(), 32);
    assert_ne!(zero_salt, empty_salt);
}

#[test]
fn aPasswordWithAnEmojiIsTakenAsItsUTF8Bytes() {
    let via_string = pbkdf2::derive_key_text("пароль🙂", &repeated(0x01, 16), 10, 32).unwrap();
    let via_bytes = pbkdf2::derive_key("пароль🙂".as_bytes(), &repeated(0x01, 16), 10, 32).unwrap();
    assert_eq!(via_string, via_bytes);
}

#[test]
fn oneIterationIsJustThePseudorandomFunctionOverSaltAndCounter() {
    let salt = repeated(0x2A, 16);
    let mut seed = salt.clone();
    seed.extend_from_slice(&[0, 0, 0, 1]);
    let expected = hmac_sha256::code(b"password", &seed);
    assert_eq!(pbkdf2::derive_key_text("password", &salt, 1, 32).unwrap(), expected);
}

/// Where the Swift core stops on a precondition, the Rust core answers `None`.
#[test]
fn parametersPbkdf2DoesNotDefineGiveNoKey() {
    assert!(pbkdf2::derive_key(b"p", b"s", 0, 32).is_none());
    assert!(pbkdf2::derive_key(b"p", b"s", 1, 0).is_none());
    assert!(pbkdf2::derive_key(b"p", b"s", 1, pbkdf2::MAXIMUM_KEY_BYTE_COUNT + 1).is_none());
}
