//! Port of CoreAccountingTests/AccountMergeTests.swift: merging one account into another.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::*;
use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::accounts::account_merge::AccountMerge;
use core_accounting::banks::bank_merge::VisibilityEffect;
use core_kit::model::{
    AccountMergePlan, BalanceKey, PaymentMethod, ReconciledBalance, Reconciliation, ReconciliationKind,
    ReconciliationOrigin, Transaction, TransactionEntry, TransactionKind, TransactionPart, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Uuid};

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}
fn rub() -> CurrencyCode {
    CurrencyCode::rub()
}
fn usd() -> CurrencyCode {
    CurrencyCode::usd()
}
fn source() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Old card".into(),
        currency: Some(rub()),
        is_default: true,
        other_currencies: vec![usd()],
        ..Default::default()
    }
}
fn target() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "New card".into(),
        currency: Some(rub()),
        other_currencies: vec![kzt()],
        ..Default::default()
    }
}
fn key(account: Uuid, currency: CurrencyCode) -> BalanceKey {
    BalanceKey::new(account, currency)
}
fn spend(number: u64, amount: i64, currency: CurrencyCode, account: Uuid, when: Instant) -> TransactionEntry {
    TransactionEntry {
        transaction: Transaction {
            id: id(number),
            payment_method_id: Some(account),
            ..Transaction::new(TransactionKind::Expense, when, currency, money(amount))
        },
        parts: vec![TransactionPart::new(id(number), money(amount))],
    }
}
fn march5() -> Instant {
    moment("2026-03-05")
}

fn simple_balances(
    entries: &[TransactionEntry],
    transfers: &[Transfer],
    counted: &[(BalanceKey, i64)],
) -> AccountBalances {
    let reconciliation = Reconciliation {
        id: id(90),
        date: day("2026-03-01"),
        reconciled_at: Some(moment("2026-03-01")),
        actual_total_rub_e4: AmountE4::ZERO,
        kind: ReconciliationKind::Opening,
        ..Default::default()
    };
    let counts: Vec<ReconciledBalance> = counted
        .iter()
        .map(|(k, a)| ReconciledBalance {
            reconciliation_id: id(90),
            account_id: k.account_id,
            currency: k.currency.clone(),
            actual_e4: money(*a),
            ..Default::default()
        })
        .collect();
    AccountBalances::build(
        entries,
        transfers,
        &[],
        &HashMap::new(),
        &[reconciliation],
        &counts,
        &[source(), target()],
        &StartingCategories::new().tree,
        moment("2026-03-31"),
        &CalendarContext::utc(),
    )
}

#[test]
fn aMergeOfAccountsOfDifferentVisibilityIsNamedAndKeepsTheTargetsVisibility() {
    let hidden = PaymentMethod { hidden: true, ..source() };
    let shown = PaymentMethod { hidden: false, ..target() };
    assert_eq!(AccountMerge::visibility_effect(&hidden, &shown), VisibilityEffect::SourceBecomesVisible);
    assert_eq!(AccountMerge::visibility_effect(&shown, &hidden), VisibilityEffect::SourceBecomesHidden);
    assert_eq!(AccountMerge::visibility_effect(&shown, &shown), VisibilityEffect::None);
    assert_eq!(AccountMerge::visibility_effect(&hidden, &hidden), VisibilityEffect::None);
    let (plan, _) = AccountMerge::plan(&hidden, &shown, &[], &simple_balances(&[], &[], &[]), moment("2026-03-10"));
    assert!(!plan.target.hidden);
}

#[test]
fn theTargetTakesTheCurrenciesAndTheMainFlagOfBoth() {
    let (plan, _) =
        AccountMerge::plan(&source(), &target(), &[], &simple_balances(&[], &[], &[]), moment("2026-03-20"));
    assert_eq!(plan.target.currencies(), vec![rub(), kzt(), usd()]);
    assert!(plan.target.is_default);
    assert_eq!(plan.source_id, id(1));
}

#[test]
fn theBalancesAreAddedUpAndTheSourceIsCountedAtZero() {
    let known = simple_balances(
        &[spend(3, 100, rub(), id(1), march5()), spend(4, 50, rub(), id(2), march5())],
        &[],
        &[(key(id(1), rub()), 1000), (key(id(2), rub()), 500), (key(id(1), usd()), 20)],
    );
    let (plan, needs) = AccountMerge::plan(&source(), &target(), &[], &known, moment("2026-03-20"));
    assert_eq!(plan.opening.get(&key(id(2), rub())), Some(&money(1500)));
    assert_eq!(plan.moments.get(&key(id(2), rub())), Some(&moment("2026-03-01")));
    assert_eq!(plan.opening.get(&key(id(2), usd())), Some(&money(20)));
    assert_eq!(plan.moments.get(&key(id(2), usd())), Some(&moment("2026-03-01")));
    assert_eq!(plan.opening.get(&key(id(2), kzt())), None);
    assert!(needs.is_empty());
    let mut zero = vec![key(id(1), rub()), key(id(1), usd())];
    zero.sort();
    assert_eq!(plan.source_zero, zero);
    let after = AccountMerge::balances_after(&plan, id(1), &known);
    assert_eq!(after.get(&key(id(2), rub())), Some(&money(1350)));
    assert_eq!(after.get(&key(id(2), usd())), Some(&money(20)));
}

#[test]
fn aBalanceNobodyKnowsIsAskedFor() {
    let partly = simple_balances(
        &[spend(3, 100, rub(), id(1), march5()), spend(4, 50, rub(), id(2), march5())],
        &[],
        &[(key(id(2), rub()), 500)],
    );
    let (plan, needs) = AccountMerge::plan(&source(), &target(), &[], &partly, moment("2026-03-20"));
    assert_eq!(needs, vec![key(id(2), rub())]);
    assert_eq!(plan.opening.get(&key(id(2), rub())), Some(&money(500)));
    assert_eq!(plan.moments.get(&key(id(2), rub())), Some(&moment("2026-03-01")));
}

#[test]
fn transfersBetweenTheTwoInOneCurrencyGoAndExchangesStay() {
    let t = |number: u64, to: Uuid, to_currency: CurrencyCode, to_amount: i64| Transfer {
        id: id(number),
        occurred_at: moment("2026-03-03"),
        from_account_id: id(1),
        from_currency: rub(),
        from_amount_e4: money(100),
        to_account_id: to,
        to_currency,
        to_amount_e4: money(to_amount),
        ..Default::default()
    };
    let transfers = [t(70, id(2), rub(), 100), t(71, id(2), kzt(), 550), t(72, id(3), rub(), 100)];
    let (plan, _) =
        AccountMerge::plan(&source(), &target(), &transfers, &simple_balances(&[], &[], &[]), moment("2026-03-20"));
    assert_eq!(plan.deleted_transfer_ids, vec![id(70)]);
}

fn sber() -> PaymentMethod {
    PaymentMethod { id: id(2), name: "Sber".into(), currency: Some(rub()), is_default: true, ..Default::default() }
}
fn cash() -> PaymentMethod {
    PaymentMethod { id: id(1), name: "Cash".into(), currency: Some(rub()), ..Default::default() }
}
fn sber_key() -> BalanceKey {
    key(id(2), rub())
}
fn cash_key() -> BalanceKey {
    key(id(1), rub())
}
fn at_on(hour: i64, iso: &str) -> Instant {
    moment(iso).adding_seconds(hour * 3600)
}
fn at(hour: i64) -> Instant {
    at_on(hour, "2026-09-26")
}

#[derive(Clone, Default)]
struct Book {
    entries: Vec<TransactionEntry>,
    transfers: Vec<Transfer>,
    reconciliations: Vec<Reconciliation>,
    counted: Vec<ReconciledBalance>,
}

fn count(book: &mut Book, number: u64, when: Instant, rows: &[(BalanceKey, i64)]) {
    let reconciliation = Reconciliation {
        id: id(number),
        date: CalendarContext::utc().day_of(when),
        reconciled_at: Some(when),
        actual_total_rub_e4: AmountE4::ZERO,
        kind: ReconciliationKind::Accounts,
        ..Default::default()
    };
    for (index, (k, a)) in rows.iter().enumerate() {
        book.counted.push(ReconciledBalance {
            id: id(number * 100 + index as u64),
            reconciliation_id: reconciliation.id,
            account_id: k.account_id,
            currency: k.currency.clone(),
            actual_e4: money(*a),
            ..Default::default()
        });
    }
    book.reconciliations.push(reconciliation);
}

fn build(book: &Book, accounts: &[PaymentMethod], now: Instant) -> AccountBalances {
    let order: HashMap<Uuid, usize> = book.reconciliations.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    let moments: HashMap<Uuid, Instant> = book
        .reconciliations
        .iter()
        .map(|r| (r.id, r.reconciled_at.unwrap_or(Instant::from_seconds(-62_135_769_600))))
        .collect();
    let mut counted: Vec<(usize, ReconciledBalance)> = book.counted.iter().cloned().enumerate().collect();
    counted.sort_by(|(lo, l), (ro, r)| {
        moments[&l.reconciliation_id]
            .cmp(&moments[&r.reconciliation_id])
            .then(order[&l.reconciliation_id].cmp(&order[&r.reconciliation_id]))
            .then(lo.cmp(ro))
    });
    let counted: Vec<ReconciledBalance> = counted.into_iter().map(|(_, c)| c).collect();
    AccountBalances::build(
        &book.entries,
        &book.transfers,
        &[],
        &HashMap::new(),
        &book.reconciliations,
        &counted,
        accounts,
        &StartingCategories::new().tree,
        now,
        &CalendarContext::utc(),
    )
}

fn merged(book: &Book, plan: &AccountMergePlan) -> Book {
    let mut after = book.clone();
    let gone: HashSet<Uuid> = plan.deleted_transfer_ids.iter().copied().collect();
    after.transfers = book
        .transfers
        .iter()
        .filter(|t| !gone.contains(&t.id))
        .map(|t| {
            let mut moved = t.clone();
            if moved.from_account_id == plan.source_id {
                moved.from_account_id = plan.target.id;
            }
            if moved.to_account_id == plan.source_id {
                moved.to_account_id = plan.target.id;
            }
            moved
        })
        .collect();
    for entry in after.entries.iter_mut() {
        if entry.transaction.payment_method_id == Some(plan.source_id) {
            entry.transaction.payment_method_id = Some(plan.target.id);
        }
    }
    for (index, group) in plan.counts_by_moment().iter().enumerate() {
        let reconciliation = Reconciliation {
            id: id(9_000 + index as u64),
            date: CalendarContext::utc().day_of(group.at),
            reconciled_at: Some(group.at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Opening,
            origin: Some(ReconciliationOrigin::Merge),
            ..Default::default()
        };
        for (row, (k, actual)) in group.counts.iter().enumerate() {
            after.counted.push(ReconciledBalance {
                id: id(900_000 + index as u64 * 100 + row as u64),
                reconciliation_id: reconciliation.id,
                account_id: k.account_id,
                currency: k.currency.clone(),
                actual_e4: *actual,
                ..Default::default()
            });
        }
        after.reconciliations.push(reconciliation);
    }
    after
}

fn merged_accounts(plan: &AccountMergePlan) -> Vec<PaymentMethod> {
    vec![plan.target.clone(), PaymentMethod { archived: true, ..cash() }]
}

fn amount(books: &AccountBalances, k: &BalanceKey) -> Option<AmountE4> {
    books.get(k).and_then(|b| b.amount_e4())
}

fn latest_at(books: &AccountBalances, k: &BalanceKey) -> Option<Instant> {
    books.latest_anchor(k).map(|(_, a)| a)
}

#[test]
fn aMergeAnchorsAtTheKeptAccountsLatestCount() {
    let mut book = Book::default();
    count(&mut book, 10, at(6), &[(sber_key(), 100_000), (cash_key(), 5_000)]);
    let before = build(&book, &[sber(), cash()], at(12));
    let (plan, needs) = AccountMerge::plan(&cash(), &sber(), &[], &before, at(12));
    assert!(needs.is_empty());
    assert_eq!(plan.opening.get(&sber_key()), Some(&money(105_000)));
    assert_eq!(plan.moments.get(&sber_key()), Some(&at(6)));
    let mut after = merged(&book, &plan);
    after.entries.push(spend(20, 300, rub(), id(2), at(9)));
    let balances = build(&after, &merged_accounts(&plan), at(13));
    assert_eq!(amount(&balances, &sber_key()), Some(money(104_700)));
    assert_eq!(latest_at(&balances, &sber_key()), Some(at(6)));
}

fn different_moments() -> Book {
    let mut book = Book::default();
    count(&mut book, 10, at(6), &[(sber_key(), 100_000)]);
    count(&mut book, 11, at(10), &[(cash_key(), 5_000)]);
    book.entries = vec![
        spend(20, 300, rub(), id(2), at(8)),
        spend(21, 700, rub(), id(2), at(11)),
        spend(22, 200, rub(), id(1), at(9)),
    ];
    book
}

#[test]
fn countsOfDifferentMomentsAddUpAtTheTargetsCount() {
    let book = different_moments();
    let before = build(&book, &[sber(), cash()], at(12));
    let (plan, _) = AccountMerge::plan(&cash(), &sber(), &[], &before, at(12));
    assert_eq!(plan.opening.get(&sber_key()), Some(&money(105_200)));
    assert_eq!(plan.moments.get(&sber_key()), Some(&at(6)));
    let book = merged(&book, &plan);
    let balances = build(&book, &merged_accounts(&plan), at(12));
    assert_eq!(amount(&balances, &sber_key()), Some(money(104_000)));
    assert_eq!(AccountMerge::balances_after(&plan, id(1), &before).get(&sber_key()), Some(&money(104_000)));
}

#[test]
fn aBackdatedOperationOfTheTargetBetweenTheTwoCountsMovesMoney() {
    let book = different_moments();
    let before = build(&book, &[sber(), cash()], at(12));
    let (plan, _) = AccountMerge::plan(&cash(), &sber(), &[], &before, at(12));
    let mut book = merged(&book, &plan);
    book.entries.push(spend(30, 300, rub(), id(2), at(8)));
    let balances = build(&book, &merged_accounts(&plan), at(13));
    assert_eq!(amount(&balances, &sber_key()), Some(money(103_700)));
}

#[test]
fn aMergeWithAnEmptyBalanceLeavesTheTargetsDifferencesAlone() {
    let mut book = Book::default();
    count(&mut book, 10, at_on(12, "2026-09-01"), &[(sber_key(), 50_000)]);
    count(&mut book, 11, at_on(12, "2026-09-20"), &[(sber_key(), 45_000)]);
    book.entries = vec![
        spend(20, 3_000, rub(), id(1), at_on(12, "2026-09-10")),
        spend(21, 1_000, rub(), id(2), at_on(12, "2026-09-22")),
    ];
    let before = build(&book, &[sber(), cash()], at_on(12, "2026-09-26"));
    let (plan, needs) = AccountMerge::plan(&cash(), &sber(), &[], &before, at_on(12, "2026-09-26"));
    assert_eq!(needs, vec![sber_key()]);
    assert_eq!(plan.opening.get(&sber_key()), Some(&money(45_000)));
    assert_eq!(plan.moments.get(&sber_key()), Some(&at_on(12, "2026-09-20")));
    assert!(plan.source_zero.is_empty());
    let book = merged(&book, &plan);
    let balances = build(&book, &merged_accounts(&plan), at_on(12, "2026-09-26"));
    assert_eq!(amount(&balances, &sber_key()), Some(money(44_000)));
    let anchors = balances.anchors(&sber_key());
    assert_eq!(anchors.len(), 3);
    assert_eq!(anchors.last().map(|a| a.1), Some(at_on(12, "2026-09-20")));
}

#[test]
fn aMergeIsNoCountForDueDates() {
    let mut book = Book::default();
    count(&mut book, 10, at_on(12, "2026-09-01"), &[(sber_key(), 100_000), (cash_key(), 5_000)]);
    let before = build(&book, &[sber(), cash()], at_on(12, "2026-09-16"));
    let (plan, _) = AccountMerge::plan(&cash(), &sber(), &[], &before, at_on(12, "2026-09-16"));
    let book = merged(&book, &plan);
    let balances = build(&book, &merged_accounts(&plan), at_on(12, "2026-09-16"));
    assert_eq!(latest_at(&balances, &sber_key()), Some(at_on(12, "2026-09-01")));
    assert_eq!(amount(&balances, &sber_key()), Some(money(105_000)));
    assert!(plan.counts_by_moment().iter().all(|g| g.at < at_on(12, "2026-09-10")));
}

#[test]
fn twoUncountedAccountsStayUncounted() {
    let book = Book {
        entries: vec![spend(20, 300, rub(), id(2), at(8)), spend(21, 200, rub(), id(1), at(9))],
        ..Book::default()
    };
    let before = build(&book, &[sber(), cash()], at(12));
    let (plan, needs) = AccountMerge::plan(&cash(), &sber(), &[], &before, at(12));
    assert!(needs.is_empty());
    assert!(plan.opening.is_empty());
    assert!(plan.source_zero.is_empty());
    assert!(plan.counts_by_moment().is_empty());
    assert_eq!(AccountMerge::balances_after(&plan, id(1), &before).get(&sber_key()), None);
}

#[test]
fn theSourceIsZeroedRightAfterItsLatestCount() {
    let book = different_moments();
    let before = build(&book, &[sber(), cash()], at(12));
    let (plan, _) = AccountMerge::plan(&cash(), &sber(), &[], &before, at(12));
    assert_eq!(plan.source_zero, vec![cash_key()]);
    assert_eq!(plan.moments.get(&cash_key()), Some(&at(10)));
    let book = merged(&book, &plan);
    let balances = build(&book, &merged_accounts(&plan), at(12));
    assert_eq!(amount(&balances, &cash_key()), Some(AmountE4::ZERO));
    assert_eq!(latest_at(&balances, &cash_key()), Some(at(10)));
    assert_eq!(plan.counts_by_moment().iter().map(|g| g.at).collect::<Vec<_>>(), vec![at(6), at(10)]);
}

#[test]
fn anUncountedTargetTakesTheSourcesCount() {
    let mut book = Book::default();
    count(&mut book, 10, at(6), &[(cash_key(), 5_000)]);
    book.entries = vec![spend(20, 200, rub(), id(1), at(9))];
    let before = build(&book, &[sber(), cash()], at(12));
    let (plan, needs) = AccountMerge::plan(&cash(), &sber(), &[], &before, at(12));
    assert!(needs.is_empty());
    assert_eq!(plan.opening.get(&sber_key()), Some(&money(5_000)));
    assert_eq!(plan.moments.get(&sber_key()), Some(&at(6)));
    let book = merged(&book, &plan);
    let balances = build(&book, &merged_accounts(&plan), at(12));
    assert_eq!(amount(&balances, &sber_key()), Some(money(4_800)));
}

#[test]
fn aTypedBalanceIsCountedAtTheMerge() {
    let mut book = Book::default();
    count(&mut book, 10, at(6), &[(sber_key(), 100_000)]);
    book.entries = vec![spend(21, 200, rub(), id(1), at(9))];
    let before = build(&book, &[sber(), cash()], at(12));
    let (mut plan, needs) = AccountMerge::plan(&cash(), &sber(), &[], &before, at(12));
    assert_eq!(needs, vec![sber_key()]);
    plan.count(sber_key(), money(99_000));
    assert_eq!(plan.opening.get(&sber_key()), Some(&money(99_000)));
    assert_eq!(plan.moments.get(&sber_key()), None);
    assert_eq!(plan.counts_by_moment().iter().map(|g| g.at).collect::<Vec<_>>(), vec![at(12)]);
}
