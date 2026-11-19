//! Port of CoreAccountingTests/SavingsRateChangeTests.swift: the rate a bank announces for a
//! savings account and the base it counts the interest on. Synthetic numbers; 2026 has 365 days.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::accounts::deposit_interest::{DepositInterest, Segment};
use core_accounting::accounts::deposit_schedule::DepositPeriod;
use core_kit::kit::interest_math::InterestMath;
use core_kit::model::{DepositTerms, InterestBase, InterestPeriod};
use core_kit::{AmountE4, DateOnly, Decimal};

fn april() -> DepositPeriod {
    DepositPeriod { start: day("2026-03-31"), pay_date: day("2026-04-30") }
}

fn steps(list: &[(&str, i64)]) -> Vec<Segment> {
    list.iter().map(|(d, n)| (day(d), AmountE4::whole(*n))).collect()
}

fn cents(value: Decimal) -> String {
    InterestMath::cents(value).decimal().normalize().to_string()
}

fn terms(rate: i64, period: InterestPeriod) -> DepositTerms {
    DepositTerms { rate: Decimal::from(rate), period, ..Default::default() }
}

#[test]
fn theDaysBeforeTheAnnouncedDayEarnAtTheCurrentRate() {
    let t = DepositTerms {
        next_rate: Some(Decimal::from(8)),
        next_rate_on: Some(day("2026-04-16")),
        ..terms(16, InterestPeriod::Monthly)
    };
    let segments = steps(&[("2026-03-31", 100_000)]);
    let accrued = DepositInterest::accrued(&t, &segments, april(), day("2026-04-30"));
    // 15 days at 16 % and 15 days at 8 % of 100,000.
    assert_eq!(cents(accrued), "986.3");
    assert_eq!(DepositInterest::expected(&t, &segments, april()), AmountE4::new(9_863_000));
}

#[test]
fn aChangeThatAlreadyStartedIsTheWholePeriodAtTheNewRate() {
    let t = DepositTerms {
        next_rate: Some(Decimal::from(8)),
        next_rate_on: Some(day("2026-04-01")),
        ..terms(16, InterestPeriod::Monthly)
    };
    let accrued = DepositInterest::accrued(&t, &steps(&[("2026-03-31", 100_000)]), april(), day("2026-04-30"));
    assert_eq!(cents(accrued), "657.53");
}

#[test]
fn aChangeAfterThePayDateAndAHalfAnnouncementChangeNothing() {
    let segments = steps(&[("2026-03-31", 100_000)]);
    let later = DepositTerms {
        next_rate: Some(Decimal::from(8)),
        next_rate_on: Some(day("2026-05-10")),
        ..terms(16, InterestPeriod::Monthly)
    };
    let plain = terms(16, InterestPeriod::Monthly);
    let lonely = DepositTerms { next_rate: Some(Decimal::from(8)), ..terms(16, InterestPeriod::Monthly) };
    for t in [later, lonely] {
        assert_eq!(
            DepositInterest::accrued(&t, &segments, april(), day("2026-04-30")),
            DepositInterest::accrued(&plain, &segments, april(), day("2026-04-30"))
        );
    }
    assert_eq!(cents(DepositInterest::accrued(&plain, &segments, april(), day("2026-04-30"))), "1315.07");
}

#[test]
fn theLowestBalanceOfTheMonthIsWhatEarnsAllMonth() {
    // 100,000 with 40,000 taken out for two days, from the end of the 10th to the end of the 11th.
    let segments = steps(&[("2026-03-31", 100_000), ("2026-04-10", 60_000), ("2026-04-12", 100_000)]);
    let daily = terms(16, InterestPeriod::Monthly);
    let lowest = DepositTerms { base: InterestBase::MinBalance, ..terms(16, InterestPeriod::Monthly) };
    let through = day("2026-04-30");
    assert_eq!(cents(DepositInterest::accrued(&daily, &segments, april(), through)), "1280");
    // 60,000 for the 30 days.
    assert_eq!(cents(DepositInterest::accrued(&lowest, &segments, april(), through)), "789.04");
}

#[test]
fn eachMonthOfAQuarterHasItsOwnLowestBalance() {
    let segments = steps(&[("2026-01-31", 100_000), ("2026-02-14", 50_000), ("2026-02-20", 100_000)]);
    let quarter = DepositPeriod { start: day("2026-01-31"), pay_date: day("2026-03-31") };
    let lowest = DepositTerms { base: InterestBase::MinBalance, ..terms(16, InterestPeriod::Quarterly) };
    // February 50,000 for 28 days, March 100,000 for 31.
    assert_eq!(cents(DepositInterest::accrued(&lowest, &segments, quarter, quarter.pay_date)), "1972.6");
    let held = DepositInterest::monthly_minimum(&segments, quarter.start, quarter.pay_date);
    assert_eq!(held.len(), 2);
    assert!(held[0].0 == day("2026-01-31") && held[0].1 == AmountE4::whole(50_000));
    assert!(held[1].0 == day("2026-02-28") && held[1].1 == AmountE4::whole(100_000));
}

#[test]
fn theRateThatHoldsOnADayIsTheAnnouncedOneFromItsDayOn() {
    let t = DepositTerms {
        next_rate: Some("12.5".parse::<Decimal>().unwrap()),
        next_rate_on: Some(day("2026-12-01")),
        ..terms(16, InterestPeriod::Monthly)
    };
    assert_eq!(t.rate_on(day("2026-11-30")), Decimal::from(16));
    assert_eq!(t.rate_on(day("2026-12-01")), "12.5".parse::<Decimal>().unwrap());
    assert_eq!(terms(16, InterestPeriod::Monthly).rate_on(day("2030-01-01")), Decimal::from(16));
    let _: Option<DateOnly> = None;
}

#[test]
fn termsWrittenBeforeTheNewFieldsStillDecode() {
    let old = br#"{"rate":16,"period":"monthly"}"#;
    let decoded: DepositTerms = serde_json::from_slice(old).unwrap();
    assert!(decoded.base == InterestBase::Daily && decoded.next_rate.is_none() && decoded.next_rate_on.is_none());
    let full = DepositTerms {
        base: InterestBase::MinBalance,
        next_rate: Some(Decimal::from(9)),
        next_rate_on: Some(day("2027-01-01")),
        ..terms(16, InterestPeriod::Monthly)
    };
    let round: DepositTerms = serde_json::from_slice(&serde_json::to_vec(&full).unwrap()).unwrap();
    assert!(round.base == InterestBase::MinBalance && round.next_rate == Some(Decimal::from(9)));
}
