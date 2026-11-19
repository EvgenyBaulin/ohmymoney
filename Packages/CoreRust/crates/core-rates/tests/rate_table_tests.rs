//! Rate lookup, fetching and merging follow the rules of currency rates.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeMap;

use common::*;
use core_kit::model::{RateSnapshot, RateSource};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal};
use core_rates::*;

fn usd() -> CurrencyCode {
    code("USD")
}
const WEDNESDAY: DateOnly = DateOnly::new(2026, 9, 16);
const THURSDAY: DateOnly = DateOnly::new(2026, 9, 17);
const FRIDAY: DateOnly = DateOnly::new(2026, 9, 18);
const SATURDAY: DateOnly = DateOnly::new(2026, 9, 19);
const SUNDAY: DateOnly = DateOnly::new(2026, 9, 20);
const MONDAY: DateOnly = DateOnly::new(2026, 9, 21);

fn wednesday_snapshot() -> RateSnapshot {
    CBRDocumentParser::parse(&cbr_wednesday(), RateSource::Cbr).unwrap()
}

fn friday_snapshot() -> RateSnapshot {
    CBRDocumentParser::parse(&cbr_friday(), RateSource::Cbr).unwrap()
}

fn published_week() -> RateTable {
    RateTable::default().merging(&wednesday_snapshot()).merging(&friday_snapshot())
}

fn usage(day: DateOnly, source: Option<RateSource>, provisional: bool, applied: Option<DateOnly>) -> RateUsage {
    RateUsage { source, is_provisional: provisional, applied_rate_date: applied, ..RateUsage::new(usd(), day) }
}

fn with_unpublished(table: &RateTable, days: &[(DateOnly, DateOnly)]) -> RateTable {
    RateTable::new(&table.rates(), &days.iter().copied().collect())
}

fn monday_snapshot() -> RateSnapshot {
    RateSnapshot {
        date: MONDAY,
        rates: BTreeMap::from([(usd(), rate("USD", MONDAY, "84.10", RateSource::Cbr))]),
        source: RateSource::Cbr,
    }
}

#[test]
fn aPublishedDayReturnsItsOwnRate() {
    let table = published_week();
    assert_eq!(table.rate(&usd(), WEDNESDAY).map(|r| r.date), Some(WEDNESDAY));
    assert_eq!(table.rate(&usd(), FRIDAY).map(|r| r.date), Some(FRIDAY));
}

#[test]
fn aWeekendTakesTheLastPublishedRate() {
    let table = published_week();
    let on_saturday = table.rate(&usd(), SATURDAY).unwrap();
    assert_eq!(Some(&on_saturday), table.rate(&usd(), FRIDAY).as_ref());
    assert_eq!(on_saturday.date, FRIDAY);
    assert_eq!(table.rate(&usd(), SUNDAY).map(|r| r.date), Some(FRIDAY));
    assert_eq!(table.published_rate(&usd(), SATURDAY), None);
    assert_eq!(table.rate(&usd(), THURSDAY).map(|r| r.date), Some(WEDNESDAY));
}

#[test]
fn aDayBeforeAnyPublicationHasNoRate() {
    assert_eq!(published_week().rate(&usd(), DateOnly::new(2026, 9, 15)), None);
}

#[test]
fn aDayBeforeAnyPublicationTakesTheNearestKnownRateProvisionally() {
    let table = published_week();
    let tuesday = DateOnly::new(2026, 9, 15);
    let resolution = table.resolve(&usd(), tuesday).unwrap();
    assert_eq!(resolution.rate.date, WEDNESDAY);
    assert!(resolution.is_provisional);
    assert!(table.needs_fetch(&usd(), tuesday));
    let u = usage(tuesday, Some(RateSource::Cbr), true, Some(WEDNESDAY));
    assert!(RateTable::refinement(std::slice::from_ref(&u), &table).is_empty());
    let arrived = table.merging_rates(&[rate("USD", tuesday, "80.90", RateSource::Cbr)]);
    let refined = RateTable::refinement(&[u], &arrived).into_iter().next().unwrap();
    assert_eq!(refined.rate.date, tuesday);
    assert!(!refined.is_provisional);
}

#[test]
fn theRubleConvertsToItself() {
    let table = published_week();
    let rate = table.rate(&CurrencyCode::rub(), SATURDAY).unwrap();
    assert_eq!(rate.per_unit(), Decimal::ONE);
    assert_eq!(rate.to_rubles(AmountE4::whole(500)).unwrap(), AmountE4::whole(500));
    assert!(!table.needs_fetch(&CurrencyCode::rub(), SATURDAY));
}

#[test]
fn aDayThatIsAlreadyStoredIsNeverRequestedAgain() {
    let table = published_week();
    assert!(!table.needs_fetch(&usd(), WEDNESDAY));
    assert!(!table.needs_fetch(&usd(), FRIDAY));
}

#[test]
fn aGapInsideThePublishedHistoryIsRequestedUntilTheBankAnswersForIt() {
    let table = published_week();
    assert!(table.needs_fetch(&usd(), THURSDAY));
    assert!(!with_unpublished(&table, &[(THURSDAY, WEDNESDAY)]).needs_fetch(&usd(), THURSDAY));
}

#[test]
fn daysOutsideTheHistoryAreRequested() {
    let table = published_week();
    assert!(table.needs_fetch(&usd(), SATURDAY));
    assert!(table.needs_fetch(&usd(), MONDAY));
    assert!(table.needs_fetch(&usd(), DateOnly::new(2026, 9, 15)));
    assert!(table.needs_fetch(&code("NZD"), FRIDAY));
    assert!(RateTable::default().needs_fetch(&usd(), FRIDAY));
}

#[test]
fn theWeekendIsSettledByTheBanksAnswerNotByALaterDay() {
    let mut table = published_week();
    assert!(table.needs_fetch(&usd(), SATURDAY));
    table = table.merging(&monday_snapshot());
    assert!(table.needs_fetch(&usd(), SATURDAY));
    assert!(table.needs_fetch(&usd(), SUNDAY));
    table = with_unpublished(&table, &[(SATURDAY, FRIDAY), (SUNDAY, FRIDAY)]);
    assert!(!table.needs_fetch(&usd(), SATURDAY));
    assert!(!table.needs_fetch(&usd(), SUNDAY));
    assert_eq!(table.rate(&usd(), SATURDAY).map(|r| r.date), Some(FRIDAY));
}

#[test]
fn aDayPastTheHistoryResolvesToAProvisionalRate() {
    let resolution = published_week().resolve(&usd(), MONDAY).unwrap();
    assert_eq!(resolution.rate.date, FRIDAY);
    assert!(resolution.is_provisional);
}

#[test]
fn aWeekendTheBankAnsweredForIsNotProvisional() {
    let spanned = published_week().merging(&monday_snapshot());
    assert_eq!(spanned.resolve(&usd(), SATURDAY).map(|r| r.is_provisional), Some(true));
    let table = with_unpublished(&spanned, &[(SATURDAY, FRIDAY)]);
    let on_saturday = table.resolve(&usd(), SATURDAY).unwrap();
    assert_eq!(on_saturday.rate.date, FRIDAY);
    assert!(!on_saturday.is_provisional);
    assert!(!table.resolve(&usd(), FRIDAY).unwrap().is_provisional);
}

#[test]
fn aManualRateIsNeverOverwritten() {
    let manual = rate("USD", FRIDAY, "90.0000", RateSource::Manual);
    let merged = RateTable::from_rates(std::slice::from_ref(&manual)).merging(&friday_snapshot());
    assert_eq!(merged.rate(&usd(), FRIDAY), Some(manual));
    assert_eq!(merged.rate(&usd(), FRIDAY).map(|r| r.source), Some(RateSource::Manual));
    assert_eq!(merged.rate(&code("EUR"), FRIDAY).map(|r| r.source), Some(RateSource::Cbr));
}

#[test]
fn aRateFromAnImportIsNeverOverwritten() {
    let imported = rate("USD", FRIDAY, "88.0000", RateSource::Imported);
    let merged = RateTable::from_rates(std::slice::from_ref(&imported)).merging(&friday_snapshot());
    assert_eq!(merged.rate(&usd(), FRIDAY), Some(imported));
}

#[test]
fn theBankOutranksItsMirrorForTheSameDay() {
    let mirror_snapshot = CBRMirrorParser::parse(&mirror(), RateSource::CbrMirror).unwrap();
    let bank = friday_snapshot();
    let mirror_first = RateTable::default().merging(&mirror_snapshot).merging(&bank);
    assert_eq!(mirror_first.rate(&usd(), FRIDAY).map(|r| r.source), Some(RateSource::Cbr));
    let bank_first = RateTable::default().merging(&bank).merging(&mirror_snapshot);
    assert_eq!(bank_first.rate(&usd(), FRIDAY).map(|r| r.source), Some(RateSource::Cbr));
}

#[test]
fn theMirrorFillsDaysTheBankHasNotGiven() {
    let table = RateTable::default().merging(&CBRMirrorParser::parse(&mirror(), RateSource::CbrMirror).unwrap());
    assert_eq!(table.rate(&usd(), FRIDAY).map(|r| r.source), Some(RateSource::CbrMirror));
    assert!(!table.needs_fetch(&usd(), FRIDAY));
}

#[test]
fn mergingIsOrderIndependentAndKeepsOneRatePerDay() {
    let forwards = RateTable::default().merging(&wednesday_snapshot()).merging(&friday_snapshot());
    let backwards = RateTable::default().merging(&friday_snapshot()).merging(&wednesday_snapshot());
    assert_eq!(forwards, backwards);
    assert_eq!(forwards.rates().iter().filter(|r| r.currency == usd()).count(), 2);
    assert_eq!(forwards.merging(&friday_snapshot()), forwards);
}

#[test]
fn theInitialiserAppliesTheSamePrecedence() {
    let manual = rate("USD", FRIDAY, "90.0000", RateSource::Manual);
    let fetched = rate("USD", FRIDAY, "83.5600", RateSource::Cbr);
    assert_eq!(RateTable::from_rates(&[manual.clone(), fetched.clone()]).rate(&usd(), FRIDAY), Some(manual.clone()));
    assert_eq!(RateTable::from_rates(&[fetched, manual.clone()]).rate(&usd(), FRIDAY), Some(manual));
}

#[test]
fn aProvisionalOperationIsRefinedOnceTheRealRateArrives() {
    let u = usage(FRIDAY, Some(RateSource::Cbr), true, Some(WEDNESDAY));
    let offline = RateTable::default().merging(&wednesday_snapshot());
    assert!(RateTable::refinement(std::slice::from_ref(&u), &offline).is_empty());
    let online = offline.merging(&friday_snapshot());
    let refinements = RateTable::refinement(std::slice::from_ref(&u), &online);
    assert_eq!(refinements.len(), 1);
    assert_eq!(refinements[0].usage_id, u.id);
    assert_eq!(refinements[0].rate.date, FRIDAY);
    assert!(!refinements[0].is_provisional);
}

#[test]
fn refiningTwiceChangesNothingTheSecondTime() {
    let table = published_week();
    for day in [FRIDAY, SATURDAY] {
        let mut u = usage(day, None, true, Some(WEDNESDAY));
        let first = RateTable::refinement(std::slice::from_ref(&u), &table).into_iter().next().unwrap();
        u.applied_rate_date = Some(first.rate.date);
        u.is_provisional = first.is_provisional;
        assert!(RateTable::refinement(&[u], &table).is_empty(), "{}", day.iso());
    }
}

#[test]
fn settledManualAndRubleOperationsAreLeftAlone() {
    let table = published_week();
    let settled = usage(FRIDAY, Some(RateSource::Cbr), false, Some(WEDNESDAY));
    let manual = usage(FRIDAY, Some(RateSource::Manual), true, Some(WEDNESDAY));
    let imported = usage(FRIDAY, Some(RateSource::Imported), true, Some(WEDNESDAY));
    let rubles = RateUsage { is_provisional: true, ..RateUsage::new(CurrencyCode::rub(), FRIDAY) };
    assert!(RateTable::refinement(&[settled, manual, imported, rubles], &table).is_empty());
}

#[test]
fn anUnknownCurrencyStaysProvisional() {
    let u = RateUsage { is_provisional: true, ..RateUsage::new(code("NZD"), FRIDAY) };
    assert!(RateTable::refinement(&[u], &published_week()).is_empty());
}

#[test]
fn aWeekendOperationIsRefinedToTheFridayRate() {
    let refinements = RateTable::refinement(&[usage(SATURDAY, None, true, Some(WEDNESDAY))], &published_week());
    assert_eq!(refinements.len(), 1);
    assert_eq!(refinements[0].rate.date, FRIDAY);
    assert!(refinements[0].is_provisional);
}

#[test]
fn aDayOffIsSettledWithTheRateItCarriesOnceTheBankAnswersForIt() {
    let u = usage(SUNDAY, Some(RateSource::Cbr), true, Some(FRIDAY));
    let until_friday = published_week();
    assert!(RateTable::refinement(std::slice::from_ref(&u), &until_friday).is_empty());
    let tuesday = DateOnly::new(2026, 9, 22);
    let with_tuesday = until_friday.merging_rates(&[rate("USD", tuesday, "84.1000", RateSource::Cbr)]);
    assert!(RateTable::refinement(std::slice::from_ref(&u), &with_tuesday).is_empty());
    let answered = with_unpublished(&with_tuesday, &[(SUNDAY, FRIDAY)]);
    let refinements = RateTable::refinement(std::slice::from_ref(&u), &answered);
    assert_eq!(refinements.len(), 1);
    assert_eq!(refinements[0].usage_id, u.id);
    assert_eq!(Some(&refinements[0].rate), until_friday.rate(&usd(), FRIDAY).as_ref());
    assert!(!refinements[0].is_provisional);
}

#[test]
fn aWeekdayThatTurnsOutAHolidayIsSettledWithTheRateBeforeIt() {
    let u = usage(THURSDAY, Some(RateSource::Cbr), true, Some(WEDNESDAY));
    let until_wednesday = RateTable::default().merging(&wednesday_snapshot());
    assert!(RateTable::refinement(std::slice::from_ref(&u), &until_wednesday).is_empty());
    assert!(RateTable::refinement(std::slice::from_ref(&u), &published_week()).is_empty());
    let answered = with_unpublished(&published_week(), &[(THURSDAY, WEDNESDAY)]);
    let refinements = RateTable::refinement(&[u], &answered);
    assert_eq!(refinements.len(), 1);
    assert_eq!(refinements[0].rate.date, WEDNESDAY);
    assert!(!refinements[0].is_provisional);
}
