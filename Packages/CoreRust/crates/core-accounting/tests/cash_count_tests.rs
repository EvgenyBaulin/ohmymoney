//! Port of CoreAccountingTests/CashCountTests.swift: the wallet counted by the bill.
#![allow(non_snake_case)]

use core_accounting::accounts::cash_count::{CashCount, CashDenomination, CashForm};
use core_kit::{AmountE4, CurrencyCode};

fn note(value: i64) -> CashDenomination {
    CashDenomination::new(value, CashForm::Note)
}

#[test]
fn exampleSum() {
    let mut count = CashCount::new(CurrencyCode::rub(), &[]);
    count.set(note(5000), 2);
    count.set(note(1000), 3);
    count.set(note(100), 7);
    assert_eq!(count.total(), AmountE4::whole(13_700));
    assert_eq!(count.terms(), ["5000 × 2", "1000 × 3", "100 × 7"]);
}

#[test]
fn rubleTable() {
    let table = CashCount::denominations(&CurrencyCode::rub()).unwrap();
    assert_eq!(
        table.iter().map(|d| d.value).collect::<Vec<_>>(),
        [5000, 2000, 1000, 500, 200, 100, 50, 10, 10, 5, 2, 1]
    );
    let mut count = CashCount::new(CurrencyCode::rub(), &[]);
    count.set(note(10), 1);
    count.set(CashDenomination::new(10, CashForm::Coin), 2);
    assert_eq!(count.total(), AmountE4::whole(30));
}

#[test]
fn otherCurrencies() {
    let values = |c: CurrencyCode| CashCount::denominations(&c).map(|t| t.iter().map(|d| d.value).collect::<Vec<_>>());
    assert_eq!(values(CurrencyCode::usd()), Some(vec![100, 50, 20, 10, 5, 2, 1]));
    assert_eq!(values(CurrencyCode::eur()), Some(vec![500, 200, 100, 50, 20, 10, 5]));
    assert_eq!(values(CurrencyCode::new("GEL")), None);
}

#[test]
fn clamping() {
    let mut count = CashCount::new(CurrencyCode::usd(), &[]);
    count.set(note(5000), 3);
    assert!(count.is_empty());
    count.set(note(20), -4);
    assert!(count.is_empty());
    count.set(note(20), i64::MAX);
    assert_eq!(count.count(note(20)), CashCount::MAX_PER_DENOMINATION);
    assert!(count.total() < AmountE4::INPUT_LIMIT);
}

#[test]
fn largestWallet() {
    let mut count = CashCount::new(CurrencyCode::rub(), &[]);
    for denomination in CashCount::denominations(&CurrencyCode::rub()).unwrap_or_default() {
        count.set(denomination, CashCount::MAX_PER_DENOMINATION);
    }
    assert!(count.total() < AmountE4::INPUT_LIMIT);
}

#[test]
fn empty() {
    assert_eq!(CashCount::new(CurrencyCode::eur(), &[]).total(), AmountE4::ZERO);
    assert!(CashCount::new(CurrencyCode::eur(), &[]).terms().is_empty());
}
