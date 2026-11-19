//! Port of CoreAccountingTests/ArchivedMoneyTests.swift: money left on an archived account.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::*;
use core_accounting::accounts::account_balances::{AccountBalances, AccountMovement, MovementSource, MovementTiming};
use core_accounting::accounts::account_rules::{AccountIssue, AccountRules};
use core_accounting::accounts::archived_money::{ArchivedLeftover, ArchivedMoney, SettlingWhen};
use core_kit::model::{
    BalanceKey, PaymentMethod, ReconciledBalance, Reconciliation, ReconciliationKind, Transaction, TransactionEntry,
    TransactionKind, TransactionPart, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Uuid};

fn sber() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "Sber".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        other_currencies: vec![CurrencyCode::usd()],
        ..Default::default()
    }
}
fn wallet() -> PaymentMethod {
    PaymentMethod { id: id(3), name: "Wallet".into(), currency: Some(CurrencyCode::rub()), ..Default::default() }
}
fn cash() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Cash".into(),
        currency: Some(CurrencyCode::rub()),
        archived: true,
        other_currencies: vec![CurrencyCode::usd()],
        ..Default::default()
    }
}
fn all() -> Vec<PaymentMethod> {
    vec![sber(), wallet(), cash()]
}
fn cash_rub() -> BalanceKey {
    BalanceKey::new(id(1), CurrencyCode::rub())
}
fn cash_usd() -> BalanceKey {
    BalanceKey::new(id(1), CurrencyCode::usd())
}
fn sber_rub() -> BalanceKey {
    BalanceKey::new(id(2), CurrencyCode::rub())
}
fn at(hour: i64) -> Instant {
    moment("2026-09-26").adding_seconds(hour * 3600)
}
fn sec(instant: Instant, seconds: i64) -> Instant {
    instant.adding_seconds(seconds)
}

fn purchase(number: u64, amount: i64, account: Uuid, when: Instant) -> TransactionEntry {
    TransactionEntry {
        transaction: Transaction {
            id: id(number),
            payment_method_id: Some(account),
            ..Transaction::new(TransactionKind::Expense, when, CurrencyCode::rub(), money(amount))
        },
        parts: vec![TransactionPart::new(id(number), money(amount))],
    }
}

fn cheaper(entry: &TransactionEntry, amount: i64) -> TransactionEntry {
    let mut new = entry.clone();
    new.transaction.amount_e4 = money(amount);
    new.parts[0].amount_e4 = money(amount);
    new
}

fn transfer(number: u64, when: Instant, from: Uuid, to: Uuid, amount: i64) -> Transfer {
    Transfer {
        id: id(number),
        occurred_at: when,
        from_account_id: from,
        from_currency: CurrencyCode::rub(),
        from_amount_e4: money(amount),
        to_account_id: to,
        to_currency: CurrencyCode::rub(),
        to_amount_e4: money(amount),
        ..Default::default()
    }
}

fn reconciliation(number: u64, when: Instant) -> Reconciliation {
    Reconciliation {
        id: id(number),
        date: day("2026-09-26"),
        reconciled_at: Some(when),
        actual_total_rub_e4: AmountE4::ZERO,
        kind: ReconciliationKind::Accounts,
        ..Default::default()
    }
}

fn counted_balance(number: u64, reconciliation: Uuid, key: &BalanceKey, amount: i64) -> ReconciledBalance {
    ReconciledBalance {
        id: id(number),
        reconciliation_id: reconciliation,
        account_id: key.account_id,
        currency: key.currency.clone(),
        actual_e4: money(amount),
        ..Default::default()
    }
}

fn build(
    entries: &[TransactionEntry],
    transfers: &[Transfer],
    reconciliations: &[Reconciliation],
    counts: &[ReconciledBalance],
    now: Instant,
) -> AccountBalances {
    let tree = StartingCategories::new().tree;
    AccountBalances::build(
        entries,
        transfers,
        &[],
        &HashMap::new(),
        reconciliations,
        counts,
        &all(),
        &tree,
        now,
        &CalendarContext::utc(),
    )
}

fn balances(
    entries: &[TransactionEntry],
    transfers: &[Transfer],
    counted: &[(BalanceKey, i64)],
    now: Option<Instant>,
) -> AccountBalances {
    let count = reconciliation(90, at(6));
    let counts: Vec<ReconciledBalance> =
        counted.iter().enumerate().map(|(i, (k, a))| counted_balance(900 + i as u64, count.id, k, *a)).collect();
    build(entries, transfers, &[count], &counts, now.unwrap_or(at(12)))
}

fn default_counted() -> Vec<(BalanceKey, i64)> {
    vec![(cash_rub(), 5_000)]
}

fn movement(entry: &TransactionEntry) -> Vec<AccountMovement> {
    AccountBalances::movement(entry, Some(id(2)), &StartingCategories::new().tree).into_iter().collect()
}

fn amount(books: &AccountBalances, key: &BalanceKey) -> Option<AmountE4> {
    books.get(key).and_then(|b| b.amount_e4())
}

fn leftover(
    key: BalanceKey,
    amount: AmountE4,
    latest: Instant,
    settle_after: Option<Instant>,
    held_now: Option<AmountE4>,
) -> ArchivedLeftover {
    ArchivedLeftover { key, amount, latest, held_now, settle_after }
}

fn ids() -> impl FnMut() -> Uuid {
    || Uuid::new_v4()
}

#[test]
fn anEditLeavingMoneyAsksForACounterpart() {
    let old = purchase(10, 5_000, id(1), at(7));
    let new = cheaper(&old, 4_000);
    let books = balances(std::slice::from_ref(&old), &[], &default_counted(), None);
    assert_eq!(amount(&books, &cash_rub()), Some(AmountE4::ZERO));
    let check = ArchivedMoney::leftovers(&movement(&old), &movement(&new), &books, &all());
    assert!(check.unknown.is_empty());
    assert_eq!(check.leftovers, vec![leftover(cash_rub(), money(1_000), at(7), Some(at(7)), None)]);
}

#[test]
fn deletingATransferIntoAnArchivedAccountTakesItBelowZero() {
    let t = transfer(20, at(8), id(2), id(1), 1_000);
    let books = balances(&[], std::slice::from_ref(&t), &[(cash_rub(), 0), (sber_rub(), 10_000)], None);
    let check = ArchivedMoney::leftovers(&ArchivedMoney::movements(&t), &[], &books, &all());
    assert_eq!(check.leftovers.iter().map(|l| l.key.clone()).collect::<Vec<_>>(), vec![cash_rub()]);
    assert_eq!(check.leftovers.first().map(|l| l.amount), Some(money(-1_000)));
    let settling = ArchivedMoney::settling_transfer(&check.leftovers[0], id(2), None, at(12), Some("n"), id(30));
    assert!(settling.from_account_id == id(2) && settling.to_account_id == id(1));
    assert!(settling.from_amount_e4 == money(1_000) && settling.to_amount_e4 == money(1_000));
    assert_eq!(settling.occurred_at, sec(at(6), 1));
}

#[test]
fn aChangeInsideACountWindowLeavesNothing() {
    let old = purchase(10, 500, id(1), at(5));
    let new = cheaper(&old, 300);
    let books = balances(std::slice::from_ref(&old), &[], &default_counted(), None);
    let check = ArchivedMoney::leftovers(&movement(&old), &movement(&new), &books, &all());
    assert!(check.leftovers.is_empty());
    assert!(check.unknown.is_empty());
    let mut noted = old.clone();
    noted.transaction.note = Some("lunch".into());
    assert!(ArchivedMoney::leftovers(&movement(&old), &movement(&noted), &books, &all()).leftovers.is_empty());
}

#[test]
fn theSettlingTransferBringsTheKeyBackToZero() {
    let old = purchase(10, 5_000, id(1), at(7));
    let new = cheaper(&old, 4_000);
    let counted = [(cash_rub(), 5_000), (sber_rub(), 10_000)];
    let books = balances(std::slice::from_ref(&old), &[], &counted, None);
    let check = ArchivedMoney::leftovers(&movement(&old), &movement(&new), &books, &all());
    let settling = ArchivedMoney::settling_transfer(&check.leftovers[0], id(2), None, at(12), None, id(30));
    let after = balances(&[new], &[settling], &counted, Some(at(13)));
    assert_eq!(amount(&after, &cash_rub()), Some(AmountE4::ZERO));
    assert_eq!(amount(&after, &sber_rub()), Some(money(11_000)));
}

#[test]
fn aFutureChangeDatesItsTransferAfterIt() {
    let future = purchase(10, 700, id(1), at(30));
    let lower = cheaper(&future, 500);
    let books = balances(std::slice::from_ref(&future), &[], &default_counted(), None);
    let check = ArchivedMoney::leftovers(&movement(&future), &movement(&lower), &books, &all());
    let settling = ArchivedMoney::settling_transfer(&check.leftovers[0], id(2), None, at(12), None, id(30));
    assert_eq!(settling.occurred_at, sec(at(30), 1));
}

struct AtZero {
    books: AccountBalances,
    first: TransactionEntry,
    second: TransactionEntry,
    settled: Transfer,
}

fn archived_at_zero(now: Instant) -> AtZero {
    let first = purchase(10, 5_000, id(1), at(7));
    let second = purchase(11, 1_000, id(1), at(8));
    let settled = transfer(21, at(8), id(2), id(1), 1_000);
    let books = balances(
        &[first.clone(), second.clone()],
        std::slice::from_ref(&settled),
        &[(cash_rub(), 5_000), (sber_rub(), 10_000)],
        Some(now),
    );
    AtZero { books, first, second, settled }
}

fn october() -> Instant {
    moment("2026-10-05")
}

#[test]
fn anEditInThePastSettlesASecondAfterTheLastMovement() {
    let z = archived_at_zero(october());
    assert_eq!(amount(&z.books, &cash_rub()), Some(AmountE4::ZERO));
    let lower = cheaper(&z.first, 4_000);
    let check = ArchivedMoney::leftovers(&movement(&z.first), &movement(&lower), &z.books, &all());
    assert_eq!(check.leftovers.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![money(1_000)]);
    assert_eq!(check.leftovers.iter().map(|l| l.settle_after).collect::<Vec<_>>(), vec![Some(at(8))]);
    let settling = ArchivedMoney::settling_transfer(&check.leftovers[0], id(2), None, z.books.now(), None, id(30));
    assert_eq!(settling.occurred_at, sec(at(8), 1));
    assert!(settling.from_account_id == id(1) && settling.to_account_id == id(2));
    assert_eq!(settling.created_at, z.books.now());
    let after = balances(
        &[lower, z.second.clone()],
        &[z.settled.clone(), settling],
        &[(cash_rub(), 5_000), (sber_rub(), 10_000)],
        Some(z.books.now()),
    );
    assert_eq!(after.balance(&cash_rub(), at(9)), Some(AmountE4::ZERO));
    assert_eq!(amount(&after, &cash_rub()), Some(AmountE4::ZERO));
    assert_eq!(amount(&after, &sber_rub()), Some(money(10_000)));
}

#[test]
fn anEditMovedLaterSettlesAfterItsNewMoment() {
    let z = archived_at_zero(october());
    let mut moved = cheaper(&z.first, 4_000);
    moved.transaction.occurred_at = at(10);
    let check = ArchivedMoney::leftovers(&movement(&z.first), &movement(&moved), &z.books, &all());
    assert_eq!(check.leftovers.iter().map(|l| l.settle_after).collect::<Vec<_>>(), vec![Some(at(10))]);
    let settling = ArchivedMoney::settling_transfer(&check.leftovers[0], id(2), None, z.books.now(), None, id(30));
    assert_eq!(settling.occurred_at, sec(at(10), 1));
}

#[test]
fn deletingTheLatestMovementSettlesAfterTheOneBefore() {
    let z = archived_at_zero(october());
    let mut removed = movement(&z.second);
    removed.extend(ArchivedMoney::movements(&z.settled));
    let both = ArchivedMoney::leftovers(&removed, &[], &z.books, &all());
    assert!(both.leftovers.is_empty(), "the purchase and its transfer cancel out");
    let alone = ArchivedMoney::leftovers(&movement(&z.second), &[], &z.books, &all());
    assert_eq!(alone.leftovers.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![money(1_000)]);
    assert_eq!(alone.leftovers.iter().map(|l| l.settle_after).collect::<Vec<_>>(), vec![Some(at(8))]);
    let lower = cheaper(&z.first, 4_000);
    let mut all_removed = movement(&z.first);
    all_removed.extend(movement(&z.second));
    all_removed.extend(ArchivedMoney::movements(&z.settled));
    let earlier = ArchivedMoney::leftovers(&all_removed, &movement(&lower), &z.books, &all());
    assert_eq!(earlier.leftovers.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![money(1_000)]);
    assert_eq!(earlier.leftovers.iter().map(|l| l.settle_after).collect::<Vec<_>>(), vec![Some(at(7))]);
    let settling = ArchivedMoney::settling_transfer(&earlier.leftovers[0], id(2), None, z.books.now(), None, id(30));
    assert_eq!(settling.occurred_at, sec(at(7), 1));
}

#[test]
fn aMovementTakenAwayOnceLeavesItsTwin() {
    let late = purchase(12, 300, id(1), at(9));
    let books = balances(&[late.clone(), late.clone()], &[], &[(cash_rub(), 600)], Some(at(20)));
    assert_eq!(books.latest_movement(&cash_rub(), &movement(&late)), Some(at(9)));
    let mut twice = movement(&late);
    twice.extend(movement(&late));
    assert_eq!(books.latest_movement(&cash_rub(), &twice), None);
    assert_eq!(books.latest_movement(&cash_rub(), &[]), Some(at(9)));
}

#[test]
fn withNothingAfterTheCountTheTransferFollowsTheCount() {
    let z = archived_at_zero(october());
    let mut removed = movement(&z.first);
    removed.extend(movement(&z.second));
    removed.extend(ArchivedMoney::movements(&z.settled));
    let check = ArchivedMoney::leftovers(&removed, &[], &z.books, &all());
    assert_eq!(check.leftovers.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![money(5_000)]);
    assert_eq!(check.leftovers.iter().map(|l| l.settle_after).collect::<Vec<_>>(), vec![Some(at(6))]);
}

#[test]
fn aLaterCountOfTheCounterpartDatesTheTransferAfterIt() {
    let first = purchase(10, 5_000, id(1), at(7));
    let second = purchase(11, 1_000, id(1), at(8));
    let settled = transfer(21, at(8), id(2), id(1), 1_000);
    let early = reconciliation(90, at(6));
    let late = reconciliation(91, at(10));
    let counts = vec![
        counted_balance(900, early.id, &cash_rub(), 5_000),
        counted_balance(901, early.id, &sber_rub(), 10_000),
        counted_balance(902, late.id, &sber_rub(), 9_000),
    ];
    let books = build(
        &[first.clone(), second.clone()],
        std::slice::from_ref(&settled),
        &[early.clone(), late.clone()],
        &counts,
        october(),
    );
    let lower = cheaper(&first, 4_000);
    let check = ArchivedMoney::leftovers(&movement(&first), &movement(&lower), &books, &all());
    assert_eq!(check.leftovers.iter().map(|l| l.settle_after).collect::<Vec<_>>(), vec![Some(at(8))]);
    let left = &check.leftovers[0];
    let counted = ArchivedMoney::counterpart_count(id(2), &left.key, &books);
    assert_eq!(counted, Some(at(10)));
    let to_sber = ArchivedMoney::settling_transfer(left, id(2), counted, books.now(), None, id(30));
    assert_eq!(to_sber.occurred_at, sec(at(10), 1));
    assert_eq!(
        ArchivedMoney::settling_transfers(left, id(2), counted, books.now(), None, &mut ids())
            .iter()
            .map(|t| t.occurred_at)
            .collect::<Vec<_>>(),
        vec![sec(at(10), 1)]
    );
    let after = build(&[lower, second], &[settled, to_sber], &[early, late], &counts, october());
    assert_eq!(after.expected(id(902)), books.expected(id(902)));
    assert_eq!(amount(&after, &cash_rub()), Some(AmountE4::ZERO));
    let wallet_count = ArchivedMoney::counterpart_count(id(3), &left.key, &books);
    assert_eq!(wallet_count, None);
    let to_wallet = ArchivedMoney::settling_transfer(left, id(3), wallet_count, books.now(), None, id(31));
    assert_eq!(to_wallet.occurred_at, sec(at(8), 1));
}

#[test]
fn aMovementKnownByItsDayCountsAsTheEndOfIt() {
    let z = archived_at_zero(october());
    let line_day = day("2026-09-27");
    let line = AccountMovement {
        timing: MovementTiming::Day(line_day),
        ..AccountMovement::new(
            cash_rub(),
            CalendarContext::utc().start_of_day(line_day),
            money(700),
            MovementSource::Journal(id(40)),
        )
    };
    let check = ArchivedMoney::leftovers(&[], &[line], &z.books, &all());
    assert_eq!(check.leftovers.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![money(700)]);
    let next_day = CalendarContext::utc().start_of_day(day("2026-09-28"));
    assert_eq!(check.leftovers.iter().map(|l| l.settle_after).collect::<Vec<_>>(), vec![Some(sec(next_day, -1))]);
    let settling = ArchivedMoney::settling_transfer(&check.leftovers[0], id(3), None, z.books.now(), None, id(30));
    assert_eq!(settling.occurred_at, next_day);
}

#[test]
fn aMovementTypedAheadSettlesAfterIt() {
    let rent = purchase(13, 30_000, id(1), at(84));
    let back = transfer(22, at(84), id(2), id(1), 30_000);
    let counted = [(cash_rub(), 0), (sber_rub(), 50_000)];
    let books = balances(std::slice::from_ref(&rent), std::slice::from_ref(&back), &counted, Some(at(12)));
    let lower = cheaper(&rent, 25_000);
    let check = ArchivedMoney::leftovers(&movement(&rent), &movement(&lower), &books, &all());
    assert_eq!(check.leftovers.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![money(5_000)]);
    let settling = ArchivedMoney::settling_transfer(&check.leftovers[0], id(2), None, at(12), None, id(30));
    assert_eq!(settling.occurred_at, sec(at(84), 1));
    assert_eq!(
        ArchivedMoney::legs(std::slice::from_ref(&settling), id(1), at(12)).iter().map(|l| l.when).collect::<Vec<_>>(),
        vec![SettlingWhen::Later]
    );
    let after = balances(&[lower], &[back, settling], &counted, Some(at(96)));
    assert_eq!(amount(&after, &cash_rub()), Some(AmountE4::ZERO));
    assert_eq!(amount(&after, &sber_rub()), Some(money(25_000)));
}

#[test]
fn aLastMovementJustBeforeNowSettlesNow() {
    let now = at(12);
    let just_before = now.adding_millis(-400);
    let left = leftover(cash_rub(), money(100), just_before, Some(just_before), None);
    let settling = ArchivedMoney::settling_transfer(&left, id(2), None, now, None, id(30));
    assert_eq!(settling.occurred_at, now);
    assert_eq!(
        ArchivedMoney::legs(&[settling], id(1), now).iter().map(|l| l.when).collect::<Vec<_>>(),
        vec![SettlingWhen::Now]
    );
}

#[test]
fn aTransferInThePastIsAnEarlierLeg() {
    let z = archived_at_zero(october());
    let lower = cheaper(&z.first, 4_000);
    let check = ArchivedMoney::leftovers(&movement(&z.first), &movement(&lower), &z.books, &all());
    let transfers =
        ArchivedMoney::settling_transfers(&check.leftovers[0], id(2), None, z.books.now(), None, &mut ids());
    assert_eq!(transfers.iter().map(|t| t.occurred_at).collect::<Vec<_>>(), vec![sec(at(8), 1)]);
    let legs = ArchivedMoney::legs(&transfers, id(1), z.books.now());
    assert_eq!(legs.iter().map(|l| l.when).collect::<Vec<_>>(), vec![SettlingWhen::Earlier]);
    assert_eq!(legs.iter().map(|l| l.at).collect::<Vec<_>>(), vec![sec(at(8), 1)]);
}

fn live_cash() -> PaymentMethod {
    PaymentMethod { archived: false, ..cash() }
}

#[test]
fn archivingIsStillSettledNowAndLater() {
    let plain = balances(&[], &[], &[(cash_rub(), 1_000)], None);
    let check = ArchivedMoney::balances_to_move(&live_cash(), &plain);
    assert_eq!(check.leftovers.iter().map(|l| l.settle_after).collect::<Vec<_>>(), vec![None]);
    assert_eq!(
        ArchivedMoney::settling_transfers(&check.leftovers[0], id(2), None, at(12), None, &mut ids())
            .iter()
            .map(|t| t.occurred_at)
            .collect::<Vec<_>>(),
        vec![at(12)]
    );
    let z = archived_at_zero(at(12));
    assert!(ArchivedMoney::balances_to_move(&live_cash(), &z.books).leftovers.is_empty());
}

#[test]
fn counterpartsHoldTheCurrency() {
    let accounts = [wallet(), cash(), sber()];
    let rub = ArchivedMoney::counterparts(&cash_rub(), &accounts);
    assert_eq!(rub.iter().map(|a| a.id).collect::<Vec<_>>(), vec![id(2), id(3)]);
    let usd = ArchivedMoney::counterparts(&cash_usd(), &accounts);
    assert_eq!(usd.iter().map(|a| a.id).collect::<Vec<_>>(), vec![id(2)]);
    let kzt = BalanceKey::new(id(1), CurrencyCode::new("KZT"));
    assert!(ArchivedMoney::counterparts(&kzt, &accounts).is_empty());
}

#[test]
fn archivingMovesEveryCountedCurrency() {
    let books = balances(&[], &[], &[(cash_rub(), 3_000), (cash_usd(), 50)], None);
    let result = ArchivedMoney::balances_to_move(&live_cash(), &books);
    assert!(result.unknown.is_empty());
    let mut sorted = vec![cash_rub(), cash_usd()];
    sorted.sort();
    assert_eq!(result.leftovers.iter().map(|l| l.key.clone()).collect::<Vec<_>>(), sorted);
    let amounts: HashSet<AmountE4> = result.leftovers.iter().map(|l| l.amount).collect();
    assert_eq!(amounts, HashSet::from([money(3_000), money(50)]));
    let credit = balances(&[], &[], &[(cash_rub(), -30_000)], None);
    let owed = ArchivedMoney::balances_to_move(&live_cash(), &credit);
    assert_eq!(owed.leftovers.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![money(-30_000)]);
    let settling = ArchivedMoney::settling_transfer(&owed.leftovers[0], id(2), None, at(12), None, id(31));
    assert!(settling.from_account_id == id(2) && settling.to_account_id == id(1));
    assert_eq!(settling.from_amount_e4, money(30_000));
}

#[test]
fn archivingCountsMoneyTypedAhead() {
    let live = live_cash();
    let rent = purchase(10, 30_000, id(1), at(84));
    let books = balances(std::slice::from_ref(&rent), &[], &[(cash_rub(), 12_000), (sber_rub(), 50_000)], None);
    assert_eq!(amount(&books, &cash_rub()), Some(money(12_000)), "the balance now leaves the rent out");
    let check = ArchivedMoney::balances_to_move(&live, &books);
    assert!(check.unknown.is_empty());
    assert_eq!(check.leftovers, vec![leftover(cash_rub(), money(-18_000), at(84), None, Some(money(12_000)))]);
    assert_eq!(check.leftovers[0].shown_amount(), money(12_000), "the question names the money now");
    let mut next = 30u64;
    let settling = ArchivedMoney::settling_transfers(&check.leftovers[0], id(2), None, at(12), None, &mut || {
        next += 1;
        id(next)
    });
    assert_eq!(settling.iter().map(|t| t.occurred_at).collect::<Vec<_>>(), vec![at(12), at(84)]);
    assert!(settling[0].from_account_id == id(1) && settling[0].to_account_id == id(2));
    assert_eq!(settling[0].from_amount_e4, money(12_000));
    assert!(settling[1].from_account_id == id(2) && settling[1].to_account_id == id(1));
    assert_eq!(settling[1].to_amount_e4, money(30_000));
    assert_eq!(settling.iter().map(|t| t.id).collect::<HashSet<_>>().len(), 2);
    let counted = [(cash_rub(), 12_000), (sber_rub(), 50_000)];
    let after = balances(std::slice::from_ref(&rent), &settling, &counted, Some(at(96)));
    assert_eq!(amount(&after, &cash_rub()), Some(AmountE4::ZERO));
    assert_eq!(amount(&after, &sber_rub()), Some(money(32_000)));
    let meanwhile = balances(std::slice::from_ref(&rent), &settling, &counted, Some(at(13)));
    assert_eq!(amount(&meanwhile, &cash_rub()), Some(AmountE4::ZERO), "no money sits on it before the rent either");
    assert_eq!(amount(&meanwhile, &sber_rub()), Some(money(62_000)));
    let archived = PaymentMethod { archived: true, ..live.clone() };
    let at_zero = balances(std::slice::from_ref(&rent), &[], &[(cash_rub(), 0)], None);
    assert_eq!(amount(&at_zero, &cash_rub()), Some(AmountE4::ZERO));
    let enabled = [CurrencyCode::rub(), CurrencyCode::usd()];
    let others = [sber(), wallet()];
    assert_eq!(
        AccountRules::validate(&archived, Some(&live), &at_zero, &enabled, &others, &[]),
        vec![AccountIssue::ArchivesWithMoney]
    );
    let owed = ArchivedMoney::balances_to_move(&live, &at_zero).leftovers;
    assert_eq!(owed.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![money(-30_000)]);
    let on_rent_day = ArchivedMoney::settling_transfers(&owed[0], id(2), None, at(12), None, &mut ids());
    assert_eq!(
        on_rent_day.iter().map(|t| t.occurred_at).collect::<Vec<_>>(),
        vec![at(84)],
        "nothing to move now: one leg, with the rent"
    );
    let paid_ahead = balances(std::slice::from_ref(&rent), &[], &[(cash_rub(), 30_000), (sber_rub(), 50_000)], None);
    assert_eq!(
        AccountRules::validate(&archived, Some(&live), &paid_ahead, &enabled, &others, &[]),
        vec![AccountIssue::ArchivesWithMoney],
        "30,000 now is money, though the rent takes it back to zero"
    );
    let both = ArchivedMoney::balances_to_move(&live, &paid_ahead).leftovers;
    assert_eq!(both.iter().map(|l| l.amount).collect::<Vec<_>>(), vec![AmountE4::ZERO]);
    assert_eq!(both.iter().map(|l| l.shown_amount()).collect::<Vec<_>>(), vec![money(30_000)]);
    let legs = ArchivedMoney::settling_transfers(&both[0], id(2), None, at(12), None, &mut ids());
    assert_eq!(legs.iter().map(|t| t.occurred_at).collect::<Vec<_>>(), vec![at(12), at(84)]);
    let paid_counted = [(cash_rub(), 30_000), (sber_rub(), 50_000)];
    let emptied = balances(std::slice::from_ref(&rent), &legs, &paid_counted, Some(at(13)));
    assert_eq!(amount(&emptied, &cash_rub()), Some(AmountE4::ZERO));
    assert_eq!(amount(&emptied, &sber_rub()), Some(money(80_000)));
    let paid = balances(std::slice::from_ref(&rent), &legs, &paid_counted, Some(at(96)));
    assert_eq!(amount(&paid, &cash_rub()), Some(AmountE4::ZERO));
    assert_eq!(amount(&paid, &sber_rub()), Some(money(50_000)));
    let plain = balances(&[], &[], &[(cash_rub(), 1_000)], None);
    let one = ArchivedMoney::balances_to_move(&live, &plain).leftovers;
    assert_eq!(
        ArchivedMoney::settling_transfers(&one[0], id(2), None, at(12), None, &mut ids())
            .iter()
            .map(|t| t.occurred_at)
            .collect::<Vec<_>>(),
        vec![at(12)]
    );
}

#[test]
fn aNeverCountedKeyIsUnknown() {
    let spend = purchase(10, 200, id(1), at(7));
    let books = balances(std::slice::from_ref(&spend), &[], &[], None);
    let check = ArchivedMoney::leftovers(&movement(&spend), &[], &books, &all());
    assert!(check.leftovers.is_empty());
    assert_eq!(check.unknown, vec![cash_rub()]);
    assert_eq!(ArchivedMoney::balances_to_move(&live_cash(), &books).unknown, vec![cash_rub()]);
}

#[test]
fn aLeftoverFromOnePointOneIsOffered() {
    let books = balances(&[], &[], &[(cash_rub(), 1_000)], None);
    let result = ArchivedMoney::balances_to_move(&cash(), &books);
    assert_eq!(result.leftovers, vec![leftover(cash_rub(), money(1_000), at(12), None, Some(money(1_000)))]);
}

#[test]
fn aLiveAccountLeavesNothing() {
    let old = purchase(10, 500, id(2), at(7));
    let books = balances(std::slice::from_ref(&old), &[], &default_counted(), None);
    let check = ArchivedMoney::leftovers(&movement(&old), &[], &books, &all());
    assert!(check.leftovers.is_empty() && check.unknown.is_empty());
}
