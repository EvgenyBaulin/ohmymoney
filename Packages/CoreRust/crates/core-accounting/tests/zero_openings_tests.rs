//! Port of CoreAccountingTests/ZeroOpeningsTests.swift: «Not counted yet» — a zero starting
//! balance written before the origin of an opening was kept is no count, so a later count that
//! has only such rows before it is the pair's first real count.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::*;
use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::accounts::zero_openings::ZeroOpenings;
use core_kit::model::{
    BalanceKey, PaymentMethod, PaymentMethodKind, ReconciledBalance, Reconciliation, ReconciliationKind,
    ReconciliationOrigin,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Uuid};

type Count = (Reconciliation, Vec<ReconciledBalance>);

fn card() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Card".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    }
}
fn cash() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "Cash".into(),
        kind: PaymentMethodKind::Cash,
        currency: Some(CurrencyCode::rub()),
        ..Default::default()
    }
}

fn key(account: Uuid) -> BalanceKey {
    BalanceKey::new(account, CurrencyCode::rub())
}

fn at(iso: &str, hour: i64) -> Instant {
    moment(iso).adding_seconds(hour * 3600)
}

/// A reconciliation `number` counting `counts` at `hour` of `iso`; its rows are
/// `id(number * 100 + index)`. `compared` gives every row an expected balance equal to 0.
fn count(
    number: u64,
    iso: &str,
    kind: ReconciliationKind,
    origin: Option<ReconciliationOrigin>,
    compared: bool,
    counts: &[(BalanceKey, i64)],
) -> Count {
    let reconciliation = Reconciliation {
        id: id(number),
        date: day(iso),
        reconciled_at: Some(at(iso, 10)),
        actual_total_rub_e4: AmountE4::ZERO,
        kind,
        origin,
        ..Default::default()
    };
    let rows = counts
        .iter()
        .enumerate()
        .map(|(index, (key, actual))| ReconciledBalance {
            id: id(number * 100 + index as u64),
            reconciliation_id: id(number),
            account_id: key.account_id,
            currency: key.currency.clone(),
            actual_e4: money(*actual),
            expected_e4: compared.then_some(AmountE4::ZERO),
            difference_e4: compared.then(|| money(*actual)),
            ..Default::default()
        })
        .collect();
    (reconciliation, rows)
}

fn opening(number: u64, iso: &str, counts: &[(BalanceKey, i64)]) -> Count {
    count(number, iso, ReconciliationKind::Opening, None, false, counts)
}
fn sheet(number: u64, iso: &str, counts: &[(BalanceKey, i64)]) -> Count {
    count(number, iso, ReconciliationKind::Accounts, None, true, counts)
}

fn balances(counts: &[Count]) -> AccountBalances {
    let c = StartingCategories::new();
    AccountBalances::build(
        &[],
        &[],
        &[],
        &HashMap::new(),
        &counts.iter().map(|c| c.0.clone()).collect::<Vec<_>>(),
        &counts.iter().flat_map(|c| c.1.clone()).collect::<Vec<_>>(),
        &[card(), cash()],
        &c.tree,
        at("2026-09-30", 23),
        &CalendarContext::utc(),
    )
}

fn by_id(counts: &[Count]) -> HashMap<Uuid, Reconciliation> {
    counts.iter().map(|c| (c.0.id, c.0.clone())).collect()
}

fn frozen(book: &AccountBalances, all: &[Count], kept: &[Uuid]) -> HashSet<Uuid> {
    ZeroOpenings::frozen_counts(
        book,
        &all.iter().map(|c| c.0.clone()).collect::<Vec<_>>(),
        &kept.iter().copied().collect(),
    )
}

fn set(ids: &[Uuid]) -> HashSet<Uuid> {
    ids.iter().copied().collect()
}

#[test]
fn aPreOneTwoZeroOpeningIsNoCount() {
    let o = opening(10, "2026-09-20", &[(key(id(1)), 0), (key(id(2)), 0)]);
    let s = sheet(20, "2026-09-26", &[(key(id(1)), 120_000)]);
    let all = vec![o.clone(), s];
    assert!(ZeroOpenings::is_pre_one_two_zero(&o.1[0], &o.0));
    let book = balances(&all);
    assert!(ZeroOpenings::rests(&key(id(1)), Some(id(2000)), &book, &by_id(&all)));
    // A new count of the sheet: every anchor of the key is such a row.
    assert!(ZeroOpenings::rests(&key(id(2)), None, &book, &by_id(&all)));
    assert_eq!(frozen(&book, &all, &[]), set(&[id(2000)]));
}

#[test]
fn aTypedZeroOfOneTwoIsACount() {
    for origin in [ReconciliationOrigin::Setup, ReconciliationOrigin::Account] {
        let o = count(10, "2026-09-20", ReconciliationKind::Opening, Some(origin), false, &[(key(id(1)), 0)]);
        let s = sheet(20, "2026-09-26", &[(key(id(1)), 5_000)]);
        let all = vec![o.clone(), s];
        let book = balances(&all);
        assert!(!ZeroOpenings::is_pre_one_two_zero(&o.1[0], &o.0));
        assert!(!ZeroOpenings::rests(&key(id(1)), Some(id(2000)), &book, &by_id(&all)));
        assert!(frozen(&book, &all, &[]).is_empty());
    }
}

#[test]
fn aMergeZeroIsACount() {
    let o = count(
        10,
        "2026-09-20",
        ReconciliationKind::Opening,
        Some(ReconciliationOrigin::Merge),
        false,
        &[(key(id(1)), 0)],
    );
    let s = sheet(20, "2026-09-26", &[(key(id(1)), 5_000)]);
    let all = vec![o.clone(), s];
    assert!(!ZeroOpenings::is_pre_one_two_zero(&o.1[0], &o.0));
    assert!(!ZeroOpenings::rests(&key(id(1)), Some(id(2000)), &balances(&all), &by_id(&all)));
}

#[test]
fn aNonZeroOpeningIsACount() {
    let o = opening(10, "2026-09-20", &[(key(id(1)), 3_000)]);
    let s = sheet(20, "2026-09-26", &[(key(id(1)), 5_000)]);
    let all = vec![o.clone(), s];
    let book = balances(&all);
    assert!(!ZeroOpenings::is_pre_one_two_zero(&o.1[0], &o.0));
    assert!(!ZeroOpenings::rests(&key(id(1)), Some(id(2000)), &book, &by_id(&all)));
    assert!(!ZeroOpenings::rests(&key(id(1)), None, &book, &by_id(&all)));
    // A zero counted by a sheet is a count as well: only an opening can be an empty field.
    let zero_sheet = count(30, "2026-09-21", ReconciliationKind::Accounts, None, false, &[(key(id(2)), 0)]);
    let later = sheet(40, "2026-09-27", &[(key(id(2)), 700)]);
    let other = vec![zero_sheet.clone(), later];
    assert!(!ZeroOpenings::is_pre_one_two_zero(&zero_sheet.1[0], &zero_sheet.0));
    assert!(!ZeroOpenings::rests(&key(id(2)), Some(id(4000)), &balances(&other), &by_id(&other)));
}

/// Once the first real count exists, the one after it compares with it: it rests on a count.
#[test]
fn aCountAfterAKeptCountDoesNotRest() {
    let o = opening(10, "2026-09-20", &[(key(id(1)), 0)]);
    let first = sheet(20, "2026-09-26", &[(key(id(1)), 120_000)]);
    let second = sheet(30, "2026-09-28", &[(key(id(1)), 119_000)]);
    let all = vec![o, first, second];
    let book = balances(&all);
    let map = by_id(&all);
    assert!(ZeroOpenings::rests(&key(id(1)), Some(id(2000)), &book, &map));
    assert!(!ZeroOpenings::rests(&key(id(1)), Some(id(3000)), &book, &map));
    assert!(!ZeroOpenings::rests(&key(id(1)), None, &book, &map));
    // The first anchor of a key has nothing before it; a count the key does not have is unknown.
    assert!(!ZeroOpenings::rests(&key(id(1)), Some(id(1000)), &book, &map));
    assert!(!ZeroOpenings::rests(&key(id(1)), Some(id(9999)), &book, &map));
    // A key never counted rests on nothing.
    assert!(!ZeroOpenings::rests(&key(id(2)), None, &book, &map));
    assert_eq!(frozen(&book, &all, &[]), set(&[id(2000)]));
}

#[test]
fn keptCountsAreNotFrozen() {
    let o = opening(10, "2026-09-20", &[(key(id(1)), 0), (key(id(2)), 0)]);
    let s = sheet(20, "2026-09-26", &[(key(id(1)), 120_000), (key(id(2)), 3_000)]);
    // An opening compared after «Позже» is not a sheet: it is never a candidate.
    let compared = count(30, "2026-09-27", ReconciliationKind::Opening, None, true, &[(key(id(1)), 121_000)]);
    let all = vec![o, s, compared];
    let book = balances(&all);
    assert_eq!(frozen(&book, &all, &[]), set(&[id(2000), id(2001)]));
    assert_eq!(frozen(&book, &all, &[id(2001)]), set(&[id(2000)]));
    assert!(frozen(&book, &all, &[id(2000), id(2001)]).is_empty());
}
