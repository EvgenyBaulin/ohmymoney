//! Port of CoreAccountingTests/Fixtures.swift: the amount literals of the fixtures.
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::AmountE4;

#[test]
fn aTypoIsAFailedTest() {
    for text in ["1 000", "1,000", "1000 ₽", "1e3", ".5", "0.12345", "abc", ""] {
        assert!(money_text(text).is_none(), "{text}");
    }
}

#[test]
fn aPlainDecimalIsTheAmount() {
    assert_eq!(m("-1234.5"), AmountE4::new(-12_345_000));
    assert_eq!(m("0.0001"), AmountE4::new(1));
}
