//! Port of CoreKitTests/TypedNumberTests.swift — «Typed amounts and the canonical number text».
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::kit::decimal_math::{self as DecimalMath};
use core_kit::kit::number_text::{NumberStyle, NumberText};
use core_kit::kit::typed_number::TypedNumber;
use core_kit::{AmountE4, Decimal};

fn amount_minus(amount: AmountE4, minus: &str) -> String {
    NumberText::amount_with(amount, true, minus, NumberStyle::Point)
}

#[test]
fn readsATypedAmount() {
    let cases = [
        ("1,5", "1.5", "1.5"),
        ("1,50", "1.5", "1.50"),
        ("1,500", "1500", "1,500"),
        ("12,345", "12345", "12,345"),
        ("100,200", "100200", "100,200"),
        ("0,500", "0.5", "0.500"),
        ("1,234,567", "1234567", "1,234,567"),
        ("1 234,56", "1234.56", "1,234.56"),
        ("1.234,56", "1234.56", "1,234.56"),
        ("1234.5", "1234.5", "1,234.5"),
        ("250,00", "250", "250.00"),
        ("1500,5", "1500.5", "1,500.5"),
        ("1.500", "1.5", "1.500"),
        ("250", "250", "250"),
        ("1500", "1500", "1,500"),
        ("1,5000", "1.5", "1.5000"),
        ("1234,567", "1234.567", "1,234.567"),
        ("1 234,567", "1234.567", "1,234.567"),
        ("1,234.56", "1234.56", "1,234.56"),
        ("1.234.567", "1234567", "1,234,567"),
        ("1.234.567,89", "1234567.89", "1,234,567.89"),
        ("1 250 000", "1250000", "1,250,000"),
        ("1\u{00A0}250,50", "1250.5", "1,250.50"),
        (",5", "0.5", "0.5"),
        ("007", "7", "7"),
        ("-1,500", "-1500", "-1,500"),
        ("\u{2212}2,5", "-2.5", "-2.5"),
        ("+1,500", "1500", "1,500"),
        (" 1,500 ", "1500", "1,500"),
    ];
    for (text, value, canonical) in cases {
        let reading = TypedNumber::read(text).unwrap_or_else(|| panic!("«{text}»"));
        assert_eq!(reading.value, dec(value), "«{text}»");
        assert_eq!(reading.canonical(), canonical, "«{text}»");
        assert_eq!(TypedNumber::parse(&reading.canonical()), Some(reading.value), "«{text}»");
    }
}

#[test]
fn refusesGarbage() {
    for text in [
        "",
        "abc",
        "12abc",
        "1..2",
        "1,2.3",
        "1.2,3",
        "1,250,00",
        "1,25,000",
        "1,,250",
        "1 5",
        "1 25,50",
        "1,5 120",
        "1.234.567,8,9",
        "1.5,000",
        "1\u{00B2}",
        "-",
    ] {
        assert_eq!(TypedNumber::read(text), None, "«{text}»");
    }
}

/// Where a decimal gives up differs: Foundation holds 38 digits and exponents to ±128, a Rust
/// decimal 28 digits. The rule is the same on both sides of that edge.
#[test]
fn refusesANumberTooLongForADecimal() {
    let nines = "9".repeat(200);
    assert_eq!(TypedNumber::read(&nines), None);
    assert_eq!(TypedNumber::parse(&nines), None);
    assert!(TypedNumber::is_too_large(&nines));
    assert!(TypedNumber::is_too_large(&format!("-{nines}")));
    let tiny = format!("0.{}1", "0".repeat(200));
    assert_eq!(TypedNumber::read(&tiny), None);
    assert!(!TypedNumber::is_too_large(&tiny));
    assert!(!TypedNumber::is_too_large("abc"));
    assert!(!TypedNumber::is_too_large("1,500"));
    // A long number a decimal still holds keeps its value: 130 digits in Swift, 28 here.
    let long = "9".repeat(28);
    assert_eq!(TypedNumber::read(&long).map(|r| r.value), Some(dec(&long)));
}

#[test]
fn aPointBeforeThreeDigitsMayBeTakenForThousands() {
    let cases = [
        ("1.500", true),
        ("15.000", true),
        ("250.000", true),
        ("-1.250", true),
        ("4.625", true),
        ("1.5", false),
        ("1.50", false),
        ("0.500", false),
        ("1500.500", false),
        ("1,500", false),
        ("1,234.567", false),
        ("1 234.567", false),
        ("250", false),
        ("abc", false),
        ("1.2345", false),
    ];
    for (text, may) in cases {
        assert_eq!(TypedNumber::may_be_taken_for_thousands(text), may, "«{text}»");
    }
}

#[test]
fn loneCommaBeforeKIsDecimal() {
    let before_k = TypedNumber::read_with("1,500", true).unwrap();
    assert_eq!(before_k.value, dec("1.5"));
    assert_eq!(before_k.canonical(), "1.500");
    assert_eq!(TypedNumber::read_with("12,345", true).map(|r| r.value), Some(dec("12.345")));
    assert_eq!(TypedNumber::read("1,500").map(|r| r.value), Some(Decimal::from(1500)));
    assert_eq!(TypedNumber::read_with("1,500,000", true).map(|r| r.value), Some(Decimal::from(1_500_000)));
    assert_eq!(TypedNumber::read_with("1.234,5", true).map(|r| r.value), Some(dec("1234.5")));
    assert_eq!(TypedNumber::read_with("2,5", true).map(|r| r.value), Some(dec("2.5")));
}

#[test]
fn ratesKeepTheLoneDecimalSeparator() {
    assert_eq!(DecimalMath::parse("83,125"), Some(dec("83.125")));
    assert_eq!(DecimalMath::parse("1,500"), Some(dec("1.5")));
    assert_eq!(TypedNumber::parse("83,125"), Some(Decimal::from(83_125)));
}

#[test]
fn writesAmounts() {
    NumberText::set_style(NumberStyle::Point);
    assert_eq!(NumberText::amount(whole(250)), "250");
    assert_eq!(NumberText::amount(raw(12_345_000)), "1,234.50");
    assert_eq!(NumberText::amount(raw(46_250)), "4.625");
    assert_eq!(NumberText::amount(raw(1)), "0.0001");
    assert_eq!(NumberText::amount(whole(1_234_567)), "1,234,567");
    assert_eq!(NumberText::amount(whole(-3_400)), "\u{2212}3,400");
    assert_eq!(amount_minus(whole(-3_400), "-"), "-3,400");
    assert_eq!(NumberText::amount_with(raw(15_005_000), false, NumberText::MINUS, NumberStyle::Point), "1500.50");
    assert_eq!(NumberText::amount(AmountE4::ZERO), "0");
    assert_eq!(NumberText::amount(raw(i64::MIN)), "\u{2212}922,337,203,685,477.5808");
}

#[test]
fn writesDecimals() {
    let point = NumberStyle::Point;
    let minus = NumberText::MINUS;
    assert_eq!(NumberText::decimal_with(dec("33.35"), 1, 1, true, minus, point), "33.4");
    assert_eq!(NumberText::decimal_with(dec("-33.35"), 1, 1, true, minus, point), "\u{2212}33.4");
    assert_eq!(NumberText::decimal_with(dec("-0.04"), 1, 1, true, minus, point), "0.0");
    assert_eq!(NumberText::decimal_with(dec("83.1250"), 0, 4, true, minus, point), "83.125");
    assert_eq!(NumberText::decimal_with(dec("12"), 2, 2, true, minus, point), "12.00");
    assert_eq!(NumberText::decimal_with(dec("1234.5"), 0, 0, true, minus, point), "1,235");
    assert_eq!(NumberText::decimal_with(dec("1234.5"), 0, 4, false, minus, point), "1234.5");
    assert_eq!(NumberText::integer_with(1_250, true, minus, point), "1,250");
    assert_eq!(NumberText::integer_with(-1_250_000, true, minus, point), "\u{2212}1,250,000");
    assert_eq!(NumberText::plain(dec("81.4321")), "81.4321");
    assert_eq!(NumberText::plain(dec("0.18543")), "0.18543");
    assert_eq!(NumberText::grouped("123"), "123");
    assert_eq!(NumberText::grouped("1234"), "1,234");
    assert_eq!(NumberText::grouped("123456"), "123,456");
}

#[test]
fn groupsTheCountsOfASentence() {
    let grouping = |counts: &[i64], text: &str| NumberText::grouping_counts_with(counts, text, NumberStyle::Point);
    assert_eq!(grouping(&[1_250], "Удалить 1250 операций?"), "Удалить 1,250 операций?");
    assert_eq!(grouping(&[1_250], "Удалить 1\u{00A0}250 операций?"), "Удалить 1,250 операций?");
    assert_eq!(grouping(&[25_000], "записей: 25\u{202F}000"), "записей: 25,000");
    assert_eq!(grouping(&[1_250_000], "1\u{00A0}250\u{00A0}000 rows"), "1,250,000 rows");
    assert_eq!(grouping(&[1_250], "Delete 1,250 operations?"), "Delete 1,250 operations?");
    assert_eq!(grouping(&[7, 1_250], "Tables: 7, rows: 1250"), "Tables: 7, rows: 1,250");
    assert_eq!(grouping(&[1_250_000], "1250000 rows"), "1,250,000 rows");
    assert_eq!(grouping(&[999], "999 rows"), "999 rows");
    assert_eq!(grouping(&[1_250], "used 1250 times, 1250 in all"), "used 1,250 times, 1,250 in all");
    assert_eq!(grouping(&[1_250], "12501 or 2026"), "12501 or 2026");
    assert_eq!(grouping(&[1_250], "12.1250 $ and 1250,5"), "12.1250 $ and 1250,5");
    assert_eq!(grouping(&[1_250], "1\u{00A0}2500 and 1 250"), "1\u{00A0}2500 and 1 250");
    assert_eq!(grouping(&[], "no counts 1250"), "no counts 1250");
}

#[test]
fn theSplitOfThirtySevenReadsBack() {
    let share = AmountE4::from_decimal(Decimal::from(37) / Decimal::from(8)).unwrap();
    let text = amount_minus(share, "-");
    assert_eq!(text, "4.625");
    assert_eq!(TypedNumber::parse(&text), Some(dec("4.625")));
    for value in [1i64, 99, 10_000, 12_345_000, 999_999_999, 10_000_000, 46_250, 123_456_789] {
        let amount = raw(value);
        assert_eq!(TypedNumber::parse(&amount_minus(amount, "-")), Some(amount.decimal()));
        assert_eq!(TypedNumber::parse(&amount_minus(-amount, "-")), Some((-amount).decimal()));
    }
}
