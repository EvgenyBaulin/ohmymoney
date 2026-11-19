//! HMAC-SHA-256 matches the RFC 4231 vectors.
#![allow(non_snake_case)]

mod common;

use common::repeated;
use core_archive::hmac_sha256::{self, CODE_BYTE_COUNT, HmacSha256};
use core_archive::sha256::hex_string;

#[test]
fn case1ShortKey() {
    let code = hmac_sha256::code(&repeated(0x0b, 20), b"Hi There");
    assert_eq!(hex_string(&code), "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7");
}

#[test]
fn case2TextKeyAndText() {
    let code = HmacSha256::new_text("Jefe").authentication_code_text("what do ya want for nothing?");
    assert_eq!(hex_string(&code), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
}

#[test]
fn case3FullLengthKeyAndFiftyBytes() {
    let code = hmac_sha256::code(&repeated(0xaa, 20), &repeated(0xdd, 50));
    assert_eq!(hex_string(&code), "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe");
}

#[test]
fn case4CountingKey() {
    let key: Vec<u8> = (1..=25).collect();
    let code = hmac_sha256::code(&key, &repeated(0xcd, 50));
    assert_eq!(hex_string(&code), "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b");
}

#[test]
fn case5TruncationVectorKeepsItsFirst128Bits() {
    let code = hmac_sha256::code(&repeated(0x0c, 20), b"Test With Truncation");
    assert_eq!(hex_string(&code), "a3b6167473100ee06e0c796c2955552bfa6f7c0a6a8aef8b93f860aab0cd20c5");
    assert_eq!(hex_string(&code[..16]), "a3b6167473100ee06e0c796c2955552b");
}

#[test]
fn case6KeyLongerThanOneBlockIsHashedFirst() {
    let code = hmac_sha256::code(&repeated(0xaa, 131), b"Test Using Larger Than Block-Size Key - Hash Key First");
    assert_eq!(hex_string(&code), "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54");
}

#[test]
fn case7LongKeyAndLongMessage() {
    let message = concat!(
        "This is a test using a larger than block-size key and a larger ",
        "than block-size data. The key needs to be hashed before being ",
        "used by the HMAC algorithm."
    );
    let code = hmac_sha256::code(&repeated(0xaa, 131), message.as_bytes());
    assert_eq!(hex_string(&code), "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2");
}

#[test]
fn aKeyOfExactlyOneBlockIsNotHashed() {
    let code = hmac_sha256::code(&repeated(0xaa, 64), b"boundary");
    let other = hmac_sha256::code(&repeated(0xaa, 65), b"boundary");
    assert_ne!(code, other);
    assert_eq!(code.len(), CODE_BYTE_COUNT);
}

#[test]
fn constantTimeComparisonAgreesWithEquality() {
    let left = hmac_sha256::code(&[1, 2, 3], &[4, 5, 6]);
    let mut right = left;
    assert!(hmac_sha256::equal(&left, &right));
    right[31] ^= 0x01;
    assert!(!hmac_sha256::equal(&left, &right));
    assert!(!hmac_sha256::equal(&left, &left[..31]));
}
