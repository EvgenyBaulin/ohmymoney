//! The check value in the CRC-32 specification is the one for "123456789"; the rest are the
//! values zip tools produce for the same bytes.
#![allow(non_snake_case)]

use core_archive::crc32;

#[test]
fn checkValueOfTheStandardString() {
    assert_eq!(crc32::checksum_text("123456789"), 0xCBF4_3926);
}

#[test]
fn emptyInputIsZero() {
    assert_eq!(crc32::checksum(&[]), 0);
}

#[test]
fn singleLetter() {
    assert_eq!(crc32::checksum_text("a"), 0xE8B7_BE43);
}

#[test]
fn quickBrownFox() {
    assert_eq!(crc32::checksum_text("The quick brown fox jumps over the lazy dog"), 0x414F_A339);
}

#[test]
fn nonAsciiTextIsCheckedAsUTF8Bytes() {
    assert_eq!(crc32::checksum_text("Итого"), 0xE98C_825E);
}

#[test]
fn aChangedByteChangesTheChecksum() {
    let mut data = vec![0x2Au8; 1000];
    let before = crc32::checksum(&data);
    data[500] ^= 0x01;
    assert_ne!(crc32::checksum(&data), before);
}
