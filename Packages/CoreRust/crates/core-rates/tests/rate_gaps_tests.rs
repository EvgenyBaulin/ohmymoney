//! Days without a published rate.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeMap;

use common::*;
use core_kit::model::{Rate, RateSnapshot, RateSource};
use core_kit::{CurrencyCode, Decimal};
use core_rates::*;

fn usd() -> CurrencyCode {
    code("USD")
}

fn r(day: &str, value: &str) -> Rate {
    rate("USD", iso(day), value, RateSource::Cbr)
}

fn table(rates: &[Rate], unpublished: &[(&str, &str)]) -> RateTable {
    RateTable::new(rates, &unpublished.iter().map(|(d, h)| (iso(d), iso(h))).collect())
}

#[test]
fn aStretchNobodyAskedAboutIsStillRequested() {
    let t = table(&[r("2020-01-15", "61.7000"), r("2026-09-18", "83.5600")], &[]);
    let midway = iso("2023-05-05");
    assert!(t.needs_fetch(&usd(), midway));
    let resolution = t.resolve(&usd(), midway).unwrap();
    assert_eq!(resolution.rate.date, iso("2020-01-15"));
    assert!(resolution.is_provisional);
}

#[test]
fn aWeekendIsAskedAboutOnceAndThenTakesTheRateBeforeIt() {
    let rates = [r("2026-09-19", "83.5600"), r("2026-09-22", "84.1000")];
    let unasked = table(&rates, &[]);
    for d in ["2026-09-20", "2026-09-21"] {
        assert!(unasked.needs_fetch(&usd(), iso(d)), "{d}");
        assert_eq!(unasked.resolve(&usd(), iso(d)).map(|r| r.is_provisional), Some(true), "{d}");
    }
    let answered = table(&rates, &[("2026-09-20", "2026-09-19"), ("2026-09-21", "2026-09-19")]);
    for d in ["2026-09-20", "2026-09-21"] {
        assert!(!answered.needs_fetch(&usd(), iso(d)), "{d}");
        let resolution = answered.resolve(&usd(), iso(d)).unwrap();
        assert_eq!(resolution.rate.date, iso("2026-09-19"), "{d}");
        assert!(!resolution.is_provisional, "{d}");
    }
}

#[test]
fn anAnsweredDayPastTheEndOfTheCacheIsFinal() {
    let t = table(&[r("2026-09-19", "83.5600")], &[("2026-09-20", "2026-09-19")]);
    assert!(!t.needs_fetch(&usd(), iso("2026-09-20")));
    assert_eq!(t.resolve(&usd(), iso("2026-09-20")).map(|r| r.is_provisional), Some(false));
    assert!(t.needs_fetch(&usd(), iso("2026-09-21")));
    assert_eq!(t.resolve(&usd(), iso("2026-09-21")).map(|r| r.is_provisional), Some(true));
}

#[test]
fn theNewYearBreakIsAskedAboutDayByDay() {
    let t = table(
        &[r("2025-12-31", "80.0000"), r("2026-01-13", "81.5000")],
        &[("2026-01-01", "2025-12-31"), ("2026-01-05", "2025-12-31"), ("2026-01-08", "2025-12-31")],
    );
    for d in ["2026-01-01", "2026-01-05", "2026-01-08"] {
        assert!(!t.needs_fetch(&usd(), iso(d)), "{d}");
        assert_eq!(t.resolve(&usd(), iso(d)).map(|r| r.is_provisional), Some(false), "{d}");
    }
    assert!(t.needs_fetch(&usd(), iso("2026-01-06")));
}

#[test]
fn anAnsweredDayStillWaitsForACurrencyMissingFromThatPublication() {
    let eur = code("EUR");
    let euro =
        Rate { date: iso("2026-09-10"), currency: eur.clone(), rub_per_unit: Decimal::from(95), ..Default::default() };
    let t = table(&[r("2026-09-19", "83.5600"), euro], &[("2026-09-20", "2026-09-19")]);
    assert!(t.needs_fetch(&eur, iso("2026-09-20")));
    assert_eq!(t.resolve(&eur, iso("2026-09-20")).map(|r| r.is_provisional), Some(true));
    assert!(!t.needs_fetch(&usd(), iso("2026-09-20")));
}

#[test]
fn onlyTheBanksOwnAnswerForAPastDaySaysTheDayHadNoRate() {
    let today = iso("2026-09-24");
    let saturday = iso("2026-09-19");
    let answer = |date, source| RateSnapshot { date, rates: BTreeMap::new(), source };
    let sunday = iso("2026-09-20");
    assert_eq!(RateTable::publication_holding(sunday, &answer(saturday, RateSource::Cbr), today), Some(saturday));
    assert_eq!(RateTable::publication_holding(sunday, &answer(saturday, RateSource::CbrMirror), today), None);
    assert_eq!(RateTable::publication_holding(sunday, &answer(sunday, RateSource::Cbr), today), None);
    let tomorrow = iso("2026-09-25");
    assert_eq!(RateTable::publication_holding(tomorrow, &answer(today, RateSource::Cbr), today), None);
}

#[test]
fn mergingKeepsWhatTheBankSaidAboutDaysOff() {
    let t = table(&[r("2026-09-19", "83.5600")], &[("2026-09-20", "2026-09-19")]);
    let merged = t.merging_rates(&[r("2026-09-22", "84.1000")]);
    assert_eq!(merged.unpublished_days, t.unpublished_days);
    assert!(!merged.needs_fetch(&usd(), iso("2026-09-20")));
}

#[test]
fn aBusinessDayInsideAShortHoleIsStillRequested() {
    let t = table(&[r("2026-09-01", "81.1000"), r("2026-09-10", "83.2000")], &[]);
    let friday = iso("2026-09-04");
    assert!(t.needs_fetch(&usd(), friday));
    let resolution = t.resolve(&usd(), friday).unwrap();
    assert_eq!(resolution.rate.date, iso("2026-09-01"));
    assert!(resolution.is_provisional);
}

#[test]
fn aSingleDayBetweenTwoStoredDaysIsRequestedToo() {
    let t = table(&[r("2026-09-01", "81.1000"), r("2026-09-03", "81.9000")], &[]);
    let wednesday = iso("2026-09-02");
    assert!(t.needs_fetch(&usd(), wednesday));
    assert_eq!(t.resolve(&usd(), wednesday).map(|r| r.is_provisional), Some(true));
}

#[test]
fn aMonthLongHoleIsRequested() {
    let t = table(&[r("2026-02-02", "80.0000"), r("2026-03-10", "81.5000")], &[]);
    assert!(t.needs_fetch(&usd(), iso("2026-02-20")));
}

#[test]
fn aStoredDayIsNeverRequestedWhateverItsSource() {
    let t = table(
        &[
            r("2026-09-16", "83.1250"),
            rate("USD", iso("2026-09-17"), "90.0000", RateSource::Manual),
            rate("USD", iso("2026-09-18"), "83.5600", RateSource::CbrMirror),
        ],
        &[],
    );
    for d in ["2026-09-16", "2026-09-17", "2026-09-18"] {
        assert!(!t.needs_fetch(&usd(), iso(d)), "{d}");
    }
}
