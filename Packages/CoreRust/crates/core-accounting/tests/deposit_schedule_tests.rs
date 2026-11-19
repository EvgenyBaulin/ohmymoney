//! Port of CoreAccountingTests/DepositScheduleTests.swift: the pay dates of a deposit.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::accounts::deposit_schedule::{DepositDays, DepositPeriod, DepositSchedule};
use core_kit::Decimal;
use core_kit::model::{DepositTerms, InterestPeriod};

fn terms(
    rate: i64,
    period: InterestPeriod,
    pay_day: Option<i64>,
    opened: Option<&str>,
    ends: Option<&str>,
) -> DepositTerms {
    DepositTerms {
        rate: Decimal::from(rate),
        period,
        day: pay_day,
        opened_on: opened.map(day),
        ends_on: ends.map(day),
        ..Default::default()
    }
}

fn dates(terms: &DepositTerms, after: &str, through: &str) -> Vec<String> {
    DepositSchedule::pay_dates(terms, day(after), day(through)).iter().map(|d| d.iso()).collect()
}

fn period(start: &str, pay: &str) -> Option<DepositPeriod> {
    Some(DepositPeriod { start: day(start), pay_date: day(pay) })
}

#[test]
fn monthlyOnTheDayOfTheTermsAfterTheDayItWasOpened() {
    let t = terms(16, InterestPeriod::Monthly, Some(15), Some("2026-01-10"), None);
    assert_eq!(dates(&t, "2026-01-01", "2026-04-30"), ["2026-01-15", "2026-02-15", "2026-03-15", "2026-04-15"]);
    assert_eq!(dates(&t, "2026-02-15", "2026-03-15"), ["2026-03-15"]);
    assert!(dates(&t, "2026-03-15", "2026-03-15").is_empty());
}

#[test]
fn aDayTheMonthDoesNotHaveIsItsLastDay() {
    let t = terms(10, InterestPeriod::Monthly, Some(31), None, None);
    assert_eq!(dates(&t, "2026-01-31", "2026-04-30"), ["2026-02-28", "2026-03-31", "2026-04-30"]);
    assert_eq!(dates(&t, "2028-01-31", "2028-02-29"), ["2028-02-29"]);
}

#[test]
fn withoutADayTheDayItWasOpenedElseTheLastDay() {
    let opened = terms(10, InterestPeriod::Monthly, None, Some("2026-01-31"), None);
    assert_eq!(dates(&opened, "2026-01-01", "2026-03-31"), ["2026-02-28", "2026-03-31"]);
    let never = terms(10, InterestPeriod::Monthly, None, None, None);
    assert_eq!(dates(&never, "2026-01-31", "2026-03-31"), ["2026-02-28", "2026-03-31"]);
}

#[test]
fn nothingIsPaidOnOrBeforeTheDayItWasOpened() {
    let t = terms(10, InterestPeriod::Monthly, Some(20), Some("2026-03-20"), None);
    assert_eq!(dates(&t, "2026-01-01", "2026-05-31"), ["2026-04-20", "2026-05-20"]);
}

#[test]
fn quarterlyFromTheMonthItWasOpened() {
    let t = terms(12, InterestPeriod::Quarterly, None, Some("2026-01-20"), None);
    assert_eq!(dates(&t, "2026-01-01", "2026-12-31"), ["2026-04-20", "2026-07-20", "2026-10-20"]);
    assert_eq!(dates(&t, "2026-05-01", "2026-12-31"), ["2026-07-20", "2026-10-20"]);
    assert_eq!(dates(&t, "2026-07-20", "2027-01-20"), ["2026-10-20", "2027-01-20"]);
}

#[test]
fn quarterlyNeverOpenedPaysAtTheEndOfEachCalendarQuarter() {
    let t = terms(12, InterestPeriod::Quarterly, None, None, None);
    assert_eq!(dates(&t, "2026-01-01", "2026-12-31"), ["2026-03-31", "2026-06-30", "2026-09-30", "2026-12-31"]);
}

#[test]
fn atTheEndOnceOnTheDayItEnds() {
    let t = terms(15, InterestPeriod::AtEnd, None, Some("2026-01-10"), Some("2026-07-10"));
    assert_eq!(dates(&t, "2026-01-01", "2026-12-31"), ["2026-07-10"]);
    assert!(dates(&t, "2026-01-01", "2026-07-09").is_empty());
    assert!(dates(&t, "2026-07-10", "2026-12-31").is_empty());
}

#[test]
fn aDepositEndingBetweenTwoPayDatesPaysItsLastShortPeriodOnItsLastDay() {
    let t = terms(16, InterestPeriod::Monthly, Some(15), Some("2025-12-15"), Some("2026-03-10"));
    assert_eq!(dates(&t, "2026-01-01", "2026-12-31"), ["2026-01-15", "2026-02-15", "2026-03-10"]);
    let on_a_pay_date = DepositTerms { ends_on: Some(day("2026-03-15")), ..t };
    assert_eq!(dates(&on_a_pay_date, "2026-01-01", "2026-12-31"), ["2026-01-15", "2026-02-15", "2026-03-15"]);
}

#[test]
fn theDaysOfAPeriodAreAfterItsStartThroughItsPayDate() {
    let t = terms(16, InterestPeriod::Monthly, Some(15), Some("2026-01-10"), None);
    let of = |iso: &str| DepositSchedule::period(&t, day(iso), None);
    assert_eq!(of("2026-02-15"), period("2026-01-15", "2026-02-15"));
    assert_eq!(of("2026-02-16"), period("2026-02-15", "2026-03-15"));
    assert_eq!(of("2026-01-11"), period("2026-01-10", "2026-01-15"));
    assert_eq!(of("2026-01-10"), None);
}

#[test]
fn aPeriodWithNothingBeforeItStartsAtTheFirstCount() {
    let t = terms(15, InterestPeriod::AtEnd, None, None, Some("2026-07-10"));
    assert_eq!(
        DepositSchedule::period(&t, day("2026-03-01"), Some(day("2026-02-01"))),
        period("2026-02-01", "2026-07-10")
    );
    assert_eq!(DepositSchedule::period(&t, day("2026-01-15"), Some(day("2026-02-01"))), None);
    assert_eq!(DepositSchedule::period(&t, day("2026-03-01"), None), None);
    assert_eq!(DepositSchedule::period(&t, day("2026-07-11"), Some(day("2026-02-01"))), None);
}

#[test]
fn aSavingsAccountPeriodRunsFromThePayDateBefore() {
    let t = terms(16, InterestPeriod::Monthly, None, None, None);
    assert_eq!(
        DepositSchedule::period(&t, day("2026-03-01"), Some(day("2026-02-20"))),
        period("2026-02-28", "2026-03-31")
    );
}

#[test]
fn thePeriodsCoverEveryDayOnce() {
    let all = [
        terms(10, InterestPeriod::Monthly, Some(31), Some("2025-11-30"), None),
        terms(10, InterestPeriod::Monthly, Some(5), Some("2025-11-30"), Some("2027-01-17")),
        terms(10, InterestPeriod::Quarterly, None, Some("2025-11-30"), Some("2027-02-01")),
        terms(10, InterestPeriod::AtEnd, None, Some("2025-11-30"), Some("2026-11-29")),
    ];
    for t in all {
        let mut previous: Option<DepositPeriod> = None;
        let mut current = day("2025-12-01");
        let last = t.ends_on.unwrap_or(day("2026-12-31"));
        while current <= last {
            let found = DepositSchedule::period(&t, current, None);
            let Some(found) = found else { panic!("{} earns in no period", current.iso()) };
            assert!(found.start < current && current <= found.pay_date);
            if let Some(previous) = previous
                && previous != found
            {
                assert_eq!(previous.pay_date, found.start);
            }
            previous = Some(found);
            current = DepositDays::adding_days(1, current);
        }
    }
}
