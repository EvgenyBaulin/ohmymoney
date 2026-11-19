//! Port of CoreAccountingTests/CashbackScheduleTests.swift: the payout day of a cashback.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::cards::cashback_account::{CashbackPayoutStatus, CashbackSchedule};
use core_kit::model::CashbackPayout;
use core_kit::{CalendarContext, DateOnly, MonthKey};

fn status(payout: Option<CashbackPayout>, today: &str, expected: i64, received: i64) -> CashbackPayoutStatus {
    CashbackSchedule::status(
        MonthKey::new(2026, 9),
        payout.as_ref(),
        DateOnly::from_iso(today).unwrap(),
        money(expected),
        money(received),
        &CalendarContext::utc(),
    )
}

fn d(iso: &str) -> DateOnly {
    DateOnly::from_iso(iso).unwrap()
}

#[test]
fn anAccountThatHasNotSaidIsNotTold() {
    assert_eq!(status(None, "2026-10-20", 280, 0), CashbackPayoutStatus::Unknown);
}

#[test]
fn aBankThatPaysWithThePurchase() {
    let now = Some(CashbackPayout::IMMEDIATELY);
    assert_eq!(status(now.clone(), "2026-09-15", 280, 0), CashbackPayoutStatus::Immediately);
    assert_eq!(status(now, "2026-11-15", 280, 0), CashbackPayoutStatus::Immediately);
}

#[test]
fn beforeTheDayItIsDue() {
    let later = CashbackPayout::later(10);
    assert_eq!(status(later.clone(), "2026-09-30", 280, 0), CashbackPayoutStatus::Due(d("2026-10-10")));
    assert_eq!(status(later, "2026-10-10", 280, 0), CashbackPayoutStatus::Due(d("2026-10-10")));
}

#[test]
fn afterTheDayWithNothingReceivedItIsLate() {
    assert_eq!(
        status(CashbackPayout::later(10), "2026-10-11", 280, 0),
        CashbackPayoutStatus::Late { since: d("2026-10-10"), expected_rub: money(280) }
    );
}

#[test]
fn somethingReceivedIsPaid() {
    assert_eq!(status(CashbackPayout::later(10), "2026-10-11", 280, 250), CashbackPayoutStatus::Paid(d("2026-10-10")));
}

#[test]
fn nothingExpectedIsNeverLate() {
    assert_eq!(status(CashbackPayout::later(10), "2026-10-20", 0, 0), CashbackPayoutStatus::Due(d("2026-10-10")));
}

#[test]
fn theLastDayOfTheMonth() {
    let end = CashbackPayout::later(31);
    assert_eq!(status(end.clone(), "2026-10-31", 280, 0), CashbackPayoutStatus::Due(d("2026-10-31")));
    assert_eq!(
        status(end, "2026-11-01", 280, 0),
        CashbackPayoutStatus::Late { since: d("2026-10-31"), expected_rub: money(280) }
    );
}
