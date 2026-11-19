//! Rates of custom currencies come from their own history.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeMap;

use common::*;
use core_kit::model::{Rate, RateSnapshot, RateSource};
use core_kit::{CurrencyCode, DateOnly, Decimal};
use core_rates::*;

fn tether() -> CurrencyCode {
    code("UST")
}
fn first() -> DateOnly {
    day(2026, 9, 10)
}
fn second() -> DateOnly {
    day(2026, 9, 20)
}

fn typed(day: DateOnly, value: i64) -> Rate {
    Rate {
        date: day,
        currency: tether(),
        rub_per_unit: Decimal::from(value),
        nominal: 1,
        source: RateSource::Manual,
        fetched_at: None,
    }
}

fn table() -> RateTable {
    RateTable::from_rates(&[typed(first(), 95), typed(second(), 97)])
}

#[test]
fn theRateOfADayIsTheLastTypedNotAfterIt() {
    let per_unit = |d: DateOnly| table().rate(&tether(), d).map(|r| r.per_unit());
    assert_eq!(per_unit(first()), Some(Decimal::from(95)));
    assert_eq!(per_unit(day(2026, 9, 15)), Some(Decimal::from(95)));
    assert_eq!(per_unit(second()), Some(Decimal::from(97)));
    assert_eq!(per_unit(day(2026, 12, 31)), Some(Decimal::from(97)));
}

#[test]
fn beforeTheFirstRateThereIsNone() {
    let before = day(2026, 9, 9);
    assert_eq!(table().rate(&tether(), before), None);
    assert_eq!(table().resolve(&tether(), before), None);
    assert_eq!(RateTable::default().resolve(&tether(), first()), None);
}

#[test]
fn itIsNeverProvisionalAndNeverAskedOfTheBank() {
    let between = day(2026, 9, 15);
    let resolved = table().resolve(&tether(), between).unwrap();
    assert_eq!(resolved.rate.date, first());
    assert!(!resolved.is_provisional);
    assert!(!table().needs_fetch(&tether(), between));
    assert!(!RateTable::default().needs_fetch(&tether(), between));
    assert!(!RateTable::is_asked_of_the_bank(&tether()));
    assert!(!RateTable::is_asked_of_the_bank(&CurrencyCode::rub()));
    assert!(RateTable::is_asked_of_the_bank(&CurrencyCode::usd()));
    assert!(RateTable::default().needs_fetch(&CurrencyCode::usd(), between));
}

#[test]
fn theBanksSnapshotLeavesItAlone() {
    let usd_rate = Rate {
        date: second(),
        currency: CurrencyCode::usd(),
        rub_per_unit: Decimal::from(80),
        source: RateSource::Cbr,
        ..Default::default()
    };
    let snapshot = RateSnapshot {
        date: second(),
        rates: BTreeMap::from([(CurrencyCode::usd(), usd_rate)]),
        source: RateSource::Cbr,
    };
    let merged = table().merging(&snapshot);
    assert_eq!(merged.history(&tether()).iter().map(|r| r.date).collect::<Vec<_>>(), vec![second(), first()]);
    assert_eq!(merged.rate(&CurrencyCode::usd(), second()).map(|r| r.per_unit()), Some(Decimal::from(80)));
}

#[test]
fn theBankNeverOverwritesATypedRate() {
    let bank_rate = Rate { date: second(), currency: tether(), rub_per_unit: Decimal::ONE, ..Default::default() };
    let bank = RateSnapshot { date: second(), rates: BTreeMap::from([(tether(), bank_rate)]), source: RateSource::Cbr };
    assert_eq!(table().merging(&bank).rate(&tether(), second()).map(|r| r.per_unit()), Some(Decimal::from(97)));
}

#[test]
fn anOperationInItIsNeverRefinedByTheBank() {
    let usage = RateUsage {
        source: Some(RateSource::Manual),
        is_provisional: true,
        applied_rate_date: Some(first()),
        ..RateUsage::new(tether(), second())
    };
    assert!(RateTable::refinement(&[usage], &table()).is_empty());
}
