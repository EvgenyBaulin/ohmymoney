//! windows-1251 decodes the same way on every platform.
#![allow(non_snake_case)]

use core_rates::CP1251;

#[test]
fn asciiRangeIsUnchanged() {
    let bytes: Vec<u8> = (0..=0x7F).collect();
    let decoded = CP1251::decode(&bytes);
    assert_eq!(decoded.chars().count(), 128);
    for (offset, scalar) in decoded.chars().enumerate() {
        assert_eq!(scalar as usize, offset);
    }
}

#[test]
fn russianLettersDecode() {
    assert_eq!(CP1251::decode(&[0xCF, 0xF0, 0xE8, 0xE2, 0xE5, 0xF2, 0x2C, 0x20, 0xEC, 0xE8, 0xF0]), "Привет, мир");
}

#[test]
fn currencyNameFromTheFeedDecodes() {
    let bytes = [
        0xC0, 0xE2, 0xF1, 0xF2, 0xF0, 0xE0, 0xEB, 0xE8, 0xE9, 0xF1, 0xEA, 0xE8, 0xE9, 0x20, 0xE4, 0xEE, 0xEB, 0xEB,
        0xE0, 0xF0,
    ];
    assert_eq!(CP1251::decode(&bytes), "Австралийский доллар");
}

#[test]
fn upperHalfCoversTheWholeCyrillicAlphabet() {
    let upper: Vec<u8> = (0xC0..=0xDF).collect();
    let lower: Vec<u8> = (0xE0..=0xFF).collect();
    assert_eq!(CP1251::decode(&upper), "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ");
    assert_eq!(CP1251::decode(&lower), "абвгдежзийклмнопрстуфхцчшщъыьэюя");
}

#[test]
fn punctuationAndSignsInTheHighRange() {
    assert_eq!(CP1251::decode(&[0xA0]), "\u{00A0}");
    assert_eq!(CP1251::decode(&[0xA8]), "Ё");
    assert_eq!(CP1251::decode(&[0xB8]), "ё");
    assert_eq!(CP1251::decode(&[0xB9]), "№");
    assert_eq!(CP1251::decode(&[0x88]), "€");
    assert_eq!(CP1251::decode(&[0x96]), "–");
    assert_eq!(CP1251::decode(&[0x99]), "™");
}

#[test]
fn everyByteFromEightyUpwardsDecodesToOneScalar() {
    for value in 0x80..=0xFFu8 {
        assert_eq!(CP1251::decode(&[value]).chars().count(), 1, "byte {value} did not give one scalar");
    }
}

#[test]
fn onlyTheUndefinedByteGivesAReplacement() {
    let replacements: Vec<u8> = (0..=0xFFu8).filter(|v| CP1251::decode(&[*v]) == "\u{FFFD}").collect();
    assert_eq!(replacements, vec![0x98]);
}

#[test]
fn everyDefinedByteRoundTrips() {
    for value in (0..=0xFFu8).filter(|v| *v != 0x98) {
        let text = CP1251::decode(&[value]);
        assert_eq!(CP1251::encode(&text), Some(vec![value]), "byte {value} failed the round trip");
    }
}

#[test]
fn charactersOutsideTheCodePageAreReported() {
    assert_eq!(CP1251::encode("日本"), None);
}
