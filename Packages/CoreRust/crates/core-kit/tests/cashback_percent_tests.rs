//! Port of CashbackPercentTests.swift.
#![allow(non_snake_case)]

mod common;

use common::dec;
use core_kit::Decimal;
use core_kit::model::CashbackPercent;

fn percent(text: &str) -> Option<CashbackPercent> {
    CashbackPercent::from_decimal(dec(text))
}

#[test]
fn parsesExactDecimals() {
    assert_eq!(percent("1.5").map(CashbackPercent::e4), Some(15_000));
    assert_eq!(percent("0.75").map(CashbackPercent::e4), Some(7_500));
    assert_eq!(percent("33.3333").map(CashbackPercent::e4), Some(333_333));
    assert_eq!(percent("5").map(CashbackPercent::e4), Some(50_000));
    assert_eq!(percent("0.0001").map(CashbackPercent::e4), Some(1));
}

#[test]
fn refusesFivePlaces() {
    assert_eq!(percent("1.23456"), None);
    assert_eq!(percent("0.00001"), None);
    // Trailing zeros are no places of their own.
    assert_eq!(percent("1.50000").map(CashbackPercent::e4), Some(15_000));
}

#[test]
fn refusesAboveHundredAndNegative() {
    for text in ["100.0001", "150", "-0.5", "-0.0001"] {
        assert_eq!(percent(text), None, "{text}");
    }
    assert_eq!(CashbackPercent::from_e4(-1), None);
    assert_eq!(CashbackPercent::from_e4(CashbackPercent::MAX_E4 + 1), None);
    // `Decimal.nan` has no counterpart: a Rust decimal is always a number.
}

#[test]
fn zeroAndHundredAreAllowed() {
    assert_eq!(percent("0"), Some(CashbackPercent::ZERO));
    assert_eq!(percent("100").map(CashbackPercent::e4), Some(CashbackPercent::MAX_E4));
    assert_eq!(CashbackPercent::from_e4(0), Some(CashbackPercent::ZERO));
    assert_eq!(CashbackPercent::from_e4(1_000_000).map(CashbackPercent::e4), Some(1_000_000));
}

#[test]
fn theDecimalAndTheFractionAreExact() {
    let rate = percent("1.5").unwrap();
    assert_eq!(rate.decimal(), dec("1.5"));
    assert_eq!(rate.fraction(), dec("0.015"));
    let odd = percent("33.3333").unwrap();
    assert_eq!(odd.decimal(), dec("33.3333"));
    assert_eq!(odd.fraction(), dec("0.333333"));
    assert_eq!(CashbackPercent::ZERO.fraction(), Decimal::ZERO);
}

#[test]
fn percentsCompareByTheirValue() {
    let low = percent("0.5").unwrap();
    let high = percent("10").unwrap();
    assert!(low < high);
    let mut all = vec![high, CashbackPercent::ZERO, low];
    all.sort();
    assert_eq!(all, vec![CashbackPercent::ZERO, low, high]);
}

#[test]
fn decodingRefusesAValueOutOfRange() {
    let good: CashbackPercent = serde_json::from_str(r#"{"e4":15000}"#).unwrap();
    assert_eq!(good.e4(), 15_000);
    assert_eq!(serde_json::from_str::<CashbackPercent>(&serde_json::to_string(&good).unwrap()).unwrap(), good);
    assert!(serde_json::from_str::<CashbackPercent>(r#"{"e4":1000001}"#).is_err());
}
