//! Port of CoreAccountingTests/DepositInterestTests.swift: the interest a deposit earns.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::accounts::deposit_interest::{DepositInterest, Segment};
use core_accounting::accounts::deposit_schedule::{DepositDays, DepositPeriod};
use core_accounting::category_tree::CategoryTree;
use core_kit::kit::interest_math::InterestMath;
use core_kit::kit::zone::Zone;
use core_kit::model::{
    BalanceKey, DepositTerms, InterestPeriod, PaymentMethod, ReconciledBalance, Reconciliation, ReconciliationKind,
    Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal};

fn savings() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Savings".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    }
}

fn key() -> BalanceKey {
    BalanceKey::new(id(1), CurrencyCode::rub())
}

fn operation(number: u64, amount: i64, kind: TransactionKind, iso: &str, hour: i64) -> TransactionEntry {
    let when = moment(iso).adding_seconds(hour * 3600);
    TransactionEntry {
        transaction: Transaction {
            id: id(number),
            payment_method_id: Some(id(1)),
            ..Transaction::new(kind, when, CurrencyCode::rub(), money(amount))
        },
        parts: vec![TransactionPart { id: id(number * 10), ..TransactionPart::new(id(number), money(amount)) }],
    }
}

fn balances_with(
    entries: &[TransactionEntry],
    count_on: Option<&str>,
    amount: i64,
    now: &str,
    calendar: &CalendarContext,
) -> AccountBalances {
    let mut reconciliations = Vec::new();
    let mut counts = Vec::new();
    if let Some(count_on) = count_on {
        let at = moment(count_on).adding_seconds(10 * 3600);
        reconciliations.push(Reconciliation {
            id: id(900),
            date: day(count_on),
            reconciled_at: Some(at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Accounts,
            ..Default::default()
        });
        counts.push(ReconciledBalance {
            id: id(901),
            reconciliation_id: id(900),
            account_id: id(1),
            currency: CurrencyCode::rub(),
            actual_e4: money(amount),
            ..Default::default()
        });
    }
    AccountBalances::build(
        entries,
        &[],
        &[],
        &HashMap::new(),
        &reconciliations,
        &counts,
        &[savings()],
        &CategoryTree::new(&[]),
        moment(now).adding_seconds(15 * 3600),
        calendar,
    )
}

fn balances(entries: &[TransactionEntry]) -> AccountBalances {
    balances_with(entries, Some("2026-03-01"), 100_000, "2026-03-20", &CalendarContext::utc())
}

fn steps(list: &[(&str, i64)]) -> Vec<Segment> {
    list.iter().map(|(d, a)| (day(d), money(*a))).collect()
}

fn monthly(rate: i64) -> DepositTerms {
    DepositTerms { rate: Decimal::from(rate), period: InterestPeriod::Monthly, ..Default::default() }
}

#[test]
fn theBalanceAtTheEndOfEachDayPastAndWrittenAhead() {
    let books = balances(&[
        operation(1, 50_000, TransactionKind::Income, "2026-03-10", 12),
        operation(2, 20_000, TransactionKind::Expense, "2026-03-25", 12),
    ]);
    let segments = DepositInterest::segments(&key(), &books, day("2026-02-28"), day("2026-03-31"), day("2026-03-20"));
    assert_eq!(
        segments,
        Some(steps(&[("2026-02-28", 0), ("2026-03-01", 100_000), ("2026-03-10", 150_000), ("2026-03-25", 130_000)]))
    );
}

#[test]
fn neverCountedThereIsNoInterestToWorkOut() {
    let books = balances_with(
        &[operation(1, 50_000, TransactionKind::Income, "2026-03-10", 12)],
        None,
        100_000,
        "2026-03-20",
        &CalendarContext::utc(),
    );
    assert_eq!(
        DepositInterest::segments(&key(), &books, day("2026-03-01"), day("2026-03-31"), day("2026-03-20")),
        None
    );
}

#[test]
fn theDayIsTheOwnersDay() {
    let books = balances_with(
        &[operation(1, 50_000, TransactionKind::Income, "2026-03-10", 23)],
        Some("2026-03-01"),
        100_000,
        "2026-03-20",
        &CalendarContext::in_zone(Zone::moscow()),
    );
    let segments = DepositInterest::segments(&key(), &books, day("2026-03-05"), day("2026-03-15"), day("2026-03-20"));
    assert_eq!(segments, Some(steps(&[("2026-03-05", 100_000), ("2026-03-11", 150_000)])));
}

#[test]
fn interestOfAPeriodAndOfItsDaysSoFar() {
    let terms = monthly(16);
    let segments = steps(&[("2026-03-31", 100_000)]);
    let period = DepositPeriod { start: day("2026-03-31"), pay_date: day("2026-04-30") };
    assert_eq!(DepositInterest::expected(&terms, &segments, period), m("1315.07"));
    let accrued = DepositInterest::accrued(&terms, &segments, period, day("2026-04-10"));
    assert_eq!(InterestMath::cents(accrued), m("438.36"));
    assert_eq!(
        DepositInterest::accrued(&terms, &segments, period, day("2026-06-30")),
        DepositInterest::accrued(&terms, &segments, period, day("2026-04-30"))
    );
    assert_eq!(DepositInterest::accrued(&terms, &segments, period, day("2026-03-31")), Decimal::ZERO);
}

#[test]
fn moneyInEarnsFromTheNextDay() {
    let segments = steps(&[("2026-03-31", 100_000), ("2026-04-10", 200_000)]);
    let period = DepositPeriod { start: day("2026-03-31"), pay_date: day("2026-04-30") };
    assert_eq!(DepositInterest::expected(&monthly(16), &segments, period), m("2191.78"));
}

#[test]
fn toTheEndCompoundsOnlyWhatJoinsTheDeposit() {
    let segments = steps(&[("2026-04-30", 100_000)]);
    let capitalized =
        DepositTerms { opened_on: Some(day("2026-01-31")), ends_on: Some(day("2026-06-30")), ..monthly(12) };
    assert_eq!(DepositInterest::projection_to_end(&capitalized, &segments, day("2026-04-30")), Some(m("2015.53")));
    let elsewhere = DepositTerms { payout_account_id: Some(id(2)), ..capitalized };
    assert_eq!(DepositInterest::projection_to_end(&elsewhere, &segments, day("2026-04-30")), Some(m("2005.48")));
}

#[test]
fn aSavingsAccountHasNoEndAndAnEndedDepositNothingLeft() {
    let segments = steps(&[("2026-04-30", 100_000)]);
    assert_eq!(DepositInterest::projection_to_end(&monthly(12), &segments, day("2026-04-30")), None);
    let ended = DepositTerms {
        rate: Decimal::from(12),
        period: InterestPeriod::AtEnd,
        opened_on: Some(day("2026-01-31")),
        ends_on: Some(day("2026-04-30")),
        ..Default::default()
    };
    assert_eq!(DepositInterest::projection_to_end(&ended, &segments, day("2026-04-30")), Some(AmountE4::ZERO));
}

#[test]
fn moneyJoinsTheBalanceFromTheEndOfItsDay() {
    let segments = steps(&[("2026-03-01", 100), ("2026-03-10", 150)]);
    let result =
        DepositInterest::compounded(&segments, &[(day("2026-03-05"), money(1)), (day("2026-03-20"), money(2))]);
    assert_eq!(result, steps(&[("2026-03-01", 100), ("2026-03-05", 101), ("2026-03-10", 151), ("2026-03-20", 153)]));
    assert_eq!(DepositInterest::compounded(&segments, &[]), segments);
}

#[test]
fn theStepsEarnWhatEveryDayEarns() {
    let books = balances(&[
        operation(1, 50_000, TransactionKind::Income, "2026-03-10", 12),
        operation(2, 20_000, TransactionKind::Expense, "2026-03-14", 12),
        operation(3, 7_000, TransactionKind::Income, "2026-03-28", 12),
    ]);
    let from = day("2026-02-28");
    let segments = DepositInterest::segments(&key(), &books, from, day("2026-03-31"), day("2026-03-20"));
    let daily: Vec<Segment> = (0..=31)
        .map(|offset| {
            let d = DepositDays::adding_days(offset, from);
            let end = CalendarContext::utc().start_of_day(DepositDays::adding_days(1, d)).adding_millis(-1);
            (d, books.balance(&key(), end).unwrap_or_default())
        })
        .collect();
    let terms = monthly(16);
    let period = DepositPeriod { start: from, pay_date: day("2026-03-31") };
    assert_eq!(
        DepositInterest::accrued(&terms, &segments.unwrap_or_default(), period, period.pay_date),
        DepositInterest::accrued(&terms, &daily, period, period.pay_date)
    );
}
