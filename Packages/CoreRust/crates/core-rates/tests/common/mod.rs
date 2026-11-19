//! Helpers the ported tests share: the sample documents of the Swift tests (read in place, one
//! copy of each) and decimals written the way the Swift tests write them.
#![allow(dead_code)]

use std::path::PathBuf;

use core_kit::model::{Rate, RateSource};
use core_kit::{CurrencyCode, DateOnly, Decimal};

/// A sample document of `Packages/AppCore/Tests/CoreRatesTests/Fixtures`, as raw bytes: the XML
/// files are stored in windows-1251, exactly as the bank serves them.
pub fn fixture(name: &str) -> Vec<u8> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../AppCore/Tests/CoreRatesTests/Fixtures").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("fixture {} is missing: {e}", path.display()))
}

pub fn cbr_wednesday() -> Vec<u8> {
    fixture("cbr_2026-09-16.xml")
}

pub fn cbr_friday() -> Vec<u8> {
    fixture("cbr_2026-09-18.xml")
}

pub fn mirror() -> Vec<u8> {
    fixture("mirror_2026-09-18.json")
}

/// `Decimal(string:locale:)` of a literal the test knows is a number.
pub fn dec(text: &str) -> Decimal {
    core_kit::kit::decimal_math::foundation_decimal(text).unwrap_or_else(|| panic!("not a decimal: {text}"))
}

pub fn day(year: i64, month: i64, day: i64) -> DateOnly {
    DateOnly::new(year, month, day)
}

pub fn iso(text: &str) -> DateOnly {
    DateOnly::from_iso(text).unwrap_or_else(|| panic!("not a day: {text}"))
}

pub fn code(text: &str) -> CurrencyCode {
    CurrencyCode::new(text)
}

pub fn rate(currency: &str, date: DateOnly, value: &str, source: RateSource) -> Rate {
    Rate { date, currency: code(currency), rub_per_unit: dec(value), nominal: 1, source, fetched_at: None }
}
