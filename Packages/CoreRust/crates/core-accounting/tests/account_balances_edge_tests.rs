//! Port of CoreAccountingTests/AccountBalancesEdgeTests.swift: the corners of the balances — two
//! counts of one key, counts that anchor nothing, an archived account, operations with no account
//! and no main account to take them, and the order the counts come in.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::*;
use core_accounting::accounts::account_balances::AccountBalances;
use core_kit::model::{
    BalanceKey, PaymentMethod, ReconciledBalance, Reconciliation, ReconciliationKind, Transaction, TransactionEntry,
    TransactionKind, TransactionPart,
};
use core_kit::{CalendarContext, CurrencyCode, Instant, Uuid};

type Count = (Reconciliation, ReconciledBalance);

fn card() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Card".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    }
}
fn old() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "Old".into(),
        currency: Some(CurrencyCode::usd()),
        archived: true,
        ..Default::default()
    }
}
fn card_rub() -> BalanceKey {
    BalanceKey::new(id(1), CurrencyCode::rub())
}

fn at(iso: &str, hour: i64) -> Instant {
    moment(iso).adding_seconds(hour * 3600)
}

fn spend(
    number: u64,
    amount: i64,
    when: Instant,
    account: Option<Uuid>,
    currency: CurrencyCode,
    deleted: bool,
) -> TransactionEntry {
    let c = StartingCategories::new();
    let transaction = Transaction {
        id: id(number),
        kind: TransactionKind::Expense,
        occurred_at: when,
        currency,
        amount_e4: money(amount),
        payment_method_id: account,
        created_at: when,
        updated_at: when,
        deleted_at: deleted.then_some(when),
        ..Transaction::new(TransactionKind::Expense, when, CurrencyCode::rub(), money(amount))
    };
    let part = TransactionPart {
        id: id(number * 10),
        transaction_id: id(number),
        category_id: Some(c.groceries),
        ..TransactionPart::new(id(number), money(amount))
    };
    TransactionEntry { transaction, parts: vec![part] }
}

fn spend_card(number: u64, amount: i64, when: Instant) -> TransactionEntry {
    spend(number, amount, when, Some(id(1)), CurrencyCode::rub(), false)
}

fn count(number: u64, when: Option<Instant>, kind: ReconciliationKind, amount: i64, key: Option<BalanceKey>) -> Count {
    let key = key.unwrap_or_else(card_rub);
    (
        Reconciliation {
            id: id(number),
            date: when.map(|w| CalendarContext::utc().day_of(w)).unwrap_or_else(|| day("2026-03-01")),
            reconciled_at: when,
            actual_total_rub_e4: money(amount),
            kind,
            ..Default::default()
        },
        ReconciledBalance {
            id: id(number + 1),
            reconciliation_id: id(number),
            account_id: key.account_id,
            currency: key.currency,
            actual_e4: money(amount),
            ..Default::default()
        },
    )
}

fn accounts_count(number: u64, when: Instant, amount: i64) -> Count {
    count(number, Some(when), ReconciliationKind::Accounts, amount, None)
}

fn balances(
    entries: &[TransactionEntry],
    counts: &[Count],
    accounts: Option<Vec<PaymentMethod>>,
    now: Instant,
) -> AccountBalances {
    let c = StartingCategories::new();
    AccountBalances::build(
        entries,
        &[],
        &[],
        &HashMap::new(),
        &counts.iter().map(|c| c.0.clone()).collect::<Vec<_>>(),
        &counts.iter().map(|c| c.1.clone()).collect::<Vec<_>>(),
        &accounts.unwrap_or_else(|| vec![card(), old()]),
        &c.tree,
        now,
        &CalendarContext::utc(),
    )
}

/// Counted 10 000 on the 1st at noon and 7 000 on the 10th at noon, with 500 spent before the
/// first, 1 000 between them and 300 after the second: the balance now is the second count less
/// what went after it, 6 700; on the 5th it was the first count less what went by then, 9 000;
/// before the first count nothing is known.
#[test]
fn theLatestCountAndWhatMovedAfterIt() {
    let entries = [
        spend_card(1, 500, at("2026-03-01", 9)),
        spend_card(2, 1000, at("2026-03-04", 9)),
        spend_card(3, 300, at("2026-03-12", 9)),
    ];
    let first = accounts_count(100, at("2026-03-01", 12), 10_000);
    let second = accounts_count(200, at("2026-03-10", 12), 7000);
    let result = balances(&entries, &[first, second], None, at("2026-03-20", 0));
    assert_eq!(result.get(&card_rub()).and_then(|b| b.amount_e4()), Some(money(6700)));
    assert_eq!(result.balance(&card_rub(), at("2026-03-05", 0)), Some(money(9000)));
    assert_eq!(result.balance(&card_rub(), at("2026-03-01", 11)), None);
    assert_eq!(result.latest_anchor(&card_rub()).map(|a| a.0.actual_e4), Some(money(7000)));
}

/// A count of one total, as counts were made before accounts, and a count with no moment anchor
/// nothing: the key stays unknown, however much moved.
#[test]
fn aTotalOrAMomentlessCountAnchorsNothing() {
    let entries = [spend_card(1, 500, at("2026-03-02", 9))];
    let total = count(100, Some(at("2026-03-01", 12)), ReconciliationKind::Total, 10_000, None);
    let momentless = count(200, None, ReconciliationKind::Accounts, 9000, None);
    let result = balances(&entries, &[total, momentless], None, at("2026-03-20", 0));
    let balance = result.get(&card_rub()).unwrap();
    assert_eq!(balance.amount_e4(), None);
    assert_eq!(balance.moved_since_anchor, money(-500));
    assert!(result.latest_anchor(&card_rub()).is_none());
}

/// An archived account has no key of its own — until something counted or moved on it: then its
/// key is there with its balance, so the money on it is never lost from sight.
#[test]
fn anArchivedAccountShowsOnlyWhatItHas() {
    let quiet = balances(&[], &[], None, at("2026-03-20", 0));
    assert_eq!(quiet.keys(), &[card_rub()]);
    let old_usd = BalanceKey::new(id(2), CurrencyCode::usd());
    let moved = balances(
        &[spend(1, 40, at("2026-03-02", 9), Some(id(2)), CurrencyCode::usd(), false)],
        &[count(100, Some(at("2026-03-01", 12)), ReconciliationKind::Accounts, 100, Some(old_usd.clone()))],
        None,
        at("2026-03-20", 0),
    );
    assert_eq!(moved.keys().iter().cloned().collect::<HashSet<_>>(), HashSet::from([card_rub(), old_usd.clone()]));
    assert_eq!(moved.get(&old_usd).and_then(|b| b.amount_e4()), Some(money(60)));
}

/// With no main account, operations naming no account have nowhere to go: they move nothing and
/// are counted — live ones only. Once a main account exists they move it and none is left.
#[test]
fn operationsWithNoAccountWaitForAMainOne() {
    let rub = CurrencyCode::rub;
    let entries = [
        spend(1, 100, at("2026-03-02", 9), None, rub(), false),
        spend(2, 200, at("2026-03-03", 9), None, rub(), false),
        spend(3, 400, at("2026-03-03", 10), None, rub(), true),
        spend_card(4, 800, at("2026-03-04", 9)),
    ];
    let counted = [accounts_count(100, at("2026-03-01", 12), 10_000)];
    let no_main = PaymentMethod { is_default: false, ..card() };
    let waiting = balances(&entries, &counted, Some(vec![no_main]), at("2026-03-20", 0));
    assert_eq!(waiting.unassigned_operations(), 2);
    assert_eq!(waiting.get(&card_rub()).and_then(|b| b.amount_e4()), Some(money(9200)));
    let taken = balances(&entries, &counted, Some(vec![card()]), at("2026-03-20", 0));
    assert_eq!(taken.unassigned_operations(), 0);
    assert_eq!(taken.get(&card_rub()).and_then(|b| b.amount_e4()), Some(money(8900)));
}

/// The latest count of a key is the last one in the order of the book, which the caller gives.
/// Handed in the other way round, the earlier count is taken for the latest — the balances trust
/// that order, they do not sort the counts themselves.
#[test]
fn theLatestCountIsTheLastInTheOrderGiven() {
    let entries = [spend_card(1, 1000, at("2026-03-04", 9))];
    let first = accounts_count(100, at("2026-03-01", 12), 10_000);
    let second = accounts_count(200, at("2026-03-10", 12), 7000);
    let in_order = balances(&entries, &[first.clone(), second.clone()], None, at("2026-03-20", 0));
    assert_eq!(in_order.get(&card_rub()).and_then(|b| b.amount_e4()), Some(money(7000)));
    let reversed = balances(&entries, &[second, first], None, at("2026-03-20", 0));
    assert_eq!(reversed.latest_anchor(&card_rub()).map(|a| a.0.actual_e4), Some(money(10_000)));
    assert_eq!(reversed.get(&card_rub()).and_then(|b| b.amount_e4()), Some(money(9000)));
}
