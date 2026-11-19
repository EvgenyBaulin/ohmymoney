//! Port of CashbackSettingsTests.swift.
#![allow(non_snake_case)]

mod common;

use common::{day, dec};
use core_kit::model::{
    CashbackPayout, CashbackRounding, Direction, PaymentMethod, PaymentMethodKind, Precision, Timing,
};
use core_kit::{CalendarContext, Decimal, MonthKey};

fn rounding(precision: Precision, direction: Direction) -> CashbackRounding {
    CashbackRounding { precision, direction }
}

fn int(value: i64) -> Decimal {
    Decimal::from(value)
}

// The rounding of a cashback

#[test]
fn anAccountStartsWithWholeUnitsAndTheNearest() {
    assert_eq!(CashbackRounding::standard(), rounding(Precision::Whole, Direction::Nearest));
    assert_eq!(PaymentMethod::new("Sber", PaymentMethodKind::Card).cashback_rounding, CashbackRounding::standard());
}

#[test]
fn wholeAndNearest() {
    let rounding = CashbackRounding::standard();
    assert_eq!(rounding.apply(dec("17.5")), int(18));
    assert_eq!(rounding.apply(dec("17.49")), int(17));
    assert_eq!(rounding.apply(dec("0.5")), int(1));
    assert_eq!(rounding.apply(dec("0.49")), int(0));
    assert_eq!(rounding.apply(dec("350")), int(350));
}

#[test]
fn wholeAndDownOrUp() {
    let down = rounding(Precision::Whole, Direction::Down);
    assert_eq!(down.apply(dec("17.99")), int(17));
    assert_eq!(down.apply(dec("17")), int(17));
    assert_eq!(down.apply(dec("0.99")), int(0));
    let up = rounding(Precision::Whole, Direction::Up);
    assert_eq!(up.apply(dec("17.01")), int(18));
    assert_eq!(up.apply(dec("17")), int(17));
    assert_eq!(up.apply(dec("0.01")), int(1));
}

#[test]
fn kopecks() {
    let nearest = rounding(Precision::Cents, Direction::Nearest);
    assert_eq!(nearest.apply(dec("17.505")), dec("17.51"));
    assert_eq!(nearest.apply(dec("17.504")), dec("17.50"));
    assert_eq!(rounding(Precision::Cents, Direction::Down).apply(dec("17.509")), dec("17.50"));
    let up = rounding(Precision::Cents, Direction::Up);
    assert_eq!(up.apply(dec("17.501")), dec("17.51"));
    assert_eq!(up.apply(dec("17.50")), dec("17.50"));
}

#[test]
fn aNegativeValueIsRoundedByItsMagnitude() {
    assert_eq!(CashbackRounding::standard().apply(dec("-17.5")), int(-18));
    assert_eq!(CashbackRounding::standard().apply(dec("-17.49")), int(-17));
    assert_eq!(rounding(Precision::Whole, Direction::Down).apply(dec("-17.99")), int(-17));
    assert_eq!(rounding(Precision::Whole, Direction::Up).apply(dec("-17.01")), int(-18));
    assert_eq!(CashbackRounding::standard().apply(Decimal::ZERO), int(0));
}

#[test]
fn theChoicesAreStoredAsWords() {
    assert_eq!(Precision::ALL.iter().map(|p| p.raw_value()).collect::<Vec<_>>(), ["whole", "cents"]);
    assert_eq!(Direction::ALL.iter().map(|d| d.raw_value()).collect::<Vec<_>>(), ["nearest", "down", "up"]);
}

// The payout of a cashback

fn month(year: i64, month: i64) -> MonthKey {
    MonthKey { year, month }
}

#[test]
fn laterNeedsADayOfAMonth() {
    assert_eq!(CashbackPayout::later(10).and_then(|p| p.day), Some(10));
    assert!(CashbackPayout::later(1).is_some() && CashbackPayout::later(31).is_some());
    assert_eq!(CashbackPayout::later(0), None);
    assert_eq!(CashbackPayout::later(32), None);
    assert_eq!(CashbackPayout::IMMEDIATELY.day, None);
}

#[test]
fn aStoredPairIsReadOnlyWhenItBelongsTogether() {
    assert_eq!(CashbackPayout::from_stored(Timing::Immediately, None), Some(CashbackPayout::IMMEDIATELY));
    assert_eq!(CashbackPayout::from_stored(Timing::Later, Some(5)), CashbackPayout::later(5));
    assert_eq!(CashbackPayout::from_stored(Timing::Immediately, Some(5)), None);
    assert_eq!(CashbackPayout::from_stored(Timing::Later, None), None);
    assert_eq!(CashbackPayout::from_stored(Timing::Later, Some(40)), None);
}

#[test]
fn theDayIsInTheNextMonth() {
    let calendar = CalendarContext::utc();
    let payout = CashbackPayout::later(10).unwrap();
    assert_eq!(payout.due_date(month(2026, 9), &calendar), Some(day(2026, 10, 10)));
    // December's is paid in January of the next year.
    assert_eq!(payout.due_date(month(2026, 12), &calendar), Some(day(2027, 1, 10)));
}

#[test]
fn aMissingDayIsTheLastDay() {
    let calendar = CalendarContext::utc();
    let end = CashbackPayout::later(31).unwrap();
    assert_eq!(end.due_date(month(2026, 9), &calendar), Some(day(2026, 10, 31)));
    assert_eq!(end.due_date(month(2026, 1), &calendar), Some(day(2026, 2, 28)));
    assert_eq!(end.due_date(month(2027, 1), &calendar), Some(day(2027, 2, 28)));
    assert_eq!(end.due_date(month(2028, 1), &calendar), Some(day(2028, 2, 29)));
    let thirtieth = CashbackPayout::later(30).unwrap();
    assert_eq!(thirtieth.due_date(month(2026, 1), &calendar), Some(day(2026, 2, 28)));
}

#[test]
fn aBankThatPaysWithThePurchaseHasNoDay() {
    assert_eq!(CashbackPayout::IMMEDIATELY.due_date(month(2026, 9), &CalendarContext::utc()), None);
}
