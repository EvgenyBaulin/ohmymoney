//! Port of CoreAccountingTests/AccountMergePropertyTests.swift: merging accounts keeps the money.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::dice::MoneyDice;
use common::*;
use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::accounts::account_merge::AccountMerge;
use core_kit::model::{
    AccountMergePlan, BalanceKey, PaymentMethod, ReconciledBalance, Reconciliation, ReconciliationKind,
    ReconciliationOrigin, Transaction, TransactionEntry, TransactionKind, TransactionPart, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Uuid};

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}
fn source() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Source".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        other_currencies: vec![CurrencyCode::usd()],
        ..Default::default()
    }
}
fn target() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "Target".into(),
        currency: Some(CurrencyCode::rub()),
        other_currencies: vec![kzt()],
        ..Default::default()
    }
}
fn other() -> PaymentMethod {
    PaymentMethod { id: id(3), name: "Other".into(), currency: Some(CurrencyCode::rub()), ..Default::default() }
}
fn start() -> Instant {
    moment("2026-03-01")
}
fn merged_at() -> Instant {
    start().adding_seconds(40 * 86_400 + 3600)
}
fn now() -> Instant {
    start().adding_seconds(60 * 86_400)
}

#[derive(Clone, Default)]
struct History {
    entries: Vec<TransactionEntry>,
    transfers: Vec<Transfer>,
    reconciliations: Vec<Reconciliation>,
    counted: Vec<ReconciledBalance>,
}

fn pick_key(account: &PaymentMethod, dice: &mut MoneyDice) -> BalanceKey {
    BalanceKey::new(account.id, dice.pick(&account.currencies()))
}

fn history(seed: u64) -> History {
    let groceries = StartingCategories::new().groceries;
    let mut dice = MoneyDice::new(seed);
    let mut history = History::default();
    let mut number = 1000u64;
    let accounts = [source(), target(), other()];
    let rounds = dice.int(20, 70);
    for _ in 0..rounds {
        number += 1;
        let at = start().adding_seconds(dice.below(60 * 1440) * 60);
        if dice.chance(30) {
            let from_account = dice.pick(&accounts);
            let from = pick_key(&from_account, &mut dice);
            let to_account = dice.pick(&accounts);
            let mut to = pick_key(&to_account, &mut dice);
            if to == from {
                to = BalanceKey::new(id(3), CurrencyCode::rub());
            }
            if to == from {
                continue;
            }
            let sent = dice.amount(20_000);
            let received = if from.currency == to.currency { sent } else { dice.amount(90_000) };
            history.transfers.push(Transfer {
                id: id(number),
                occurred_at: at,
                from_account_id: from.account_id,
                from_currency: from.currency.clone(),
                from_amount_e4: sent,
                to_account_id: to.account_id,
                to_currency: to.currency.clone(),
                to_amount_e4: received,
                ..Default::default()
            });
            continue;
        }
        let spot_account = dice.pick(&accounts);
        let spot = pick_key(&spot_account, &mut dice);
        let amount = dice.amount(9000);
        let kind = dice.pick(&[
            TransactionKind::Expense,
            TransactionKind::Expense,
            TransactionKind::Income,
            TransactionKind::Refund,
        ]);
        history.entries.push(TransactionEntry {
            transaction: Transaction {
                id: id(number),
                payment_method_id: Some(spot.account_id),
                created_at: at,
                updated_at: at,
                ..Transaction::new(kind, at, spot.currency.clone(), amount)
            },
            parts: vec![TransactionPart {
                id: id(number * 10),
                category_id: Some(groceries),
                ..TransactionPart::new(id(number), amount)
            }],
        });
    }
    let counts = dice.int(0, 3);
    for index in 0..counts as u64 {
        let at = start().adding_seconds(dice.below(39 * 1440) * 60);
        let reconciliation = Reconciliation {
            id: id(700 + index),
            date: CalendarContext::utc().day_of(at),
            reconciled_at: Some(at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Accounts,
            ..Default::default()
        };
        for account in &accounts {
            for currency in account.currencies() {
                if !dice.chance(60) {
                    continue;
                }
                let actual = dice.amount(200_000);
                history.counted.push(ReconciledBalance {
                    id: id(80_000 + history.counted.len() as u64),
                    reconciliation_id: reconciliation.id,
                    account_id: account.id,
                    currency,
                    actual_e4: actual,
                    ..Default::default()
                });
            }
        }
        history.reconciliations.push(reconciliation);
    }
    history.reconciliations.sort_by_key(|r| r.reconciled_at.unwrap_or(start()));
    let order: HashMap<Uuid, usize> = history.reconciliations.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    history.counted.sort_by_key(|c| order.get(&c.reconciliation_id).copied().unwrap_or(0));
    history
}

fn balances(history: &History, accounts: &[PaymentMethod]) -> AccountBalances {
    AccountBalances::build(
        &history.entries,
        &history.transfers,
        &[],
        &HashMap::new(),
        &history.reconciliations,
        &history.counted,
        accounts,
        &StartingCategories::new().tree,
        now(),
        &CalendarContext::utc(),
    )
}

fn merged(history: &History, plan: &AccountMergePlan) -> History {
    let mut after = history.clone();
    let gone: HashSet<Uuid> = plan.deleted_transfer_ids.iter().copied().collect();
    after.transfers = history
        .transfers
        .iter()
        .filter(|t| !gone.contains(&t.id))
        .map(|t| {
            let mut moved = t.clone();
            if moved.from_account_id == id(1) {
                moved.from_account_id = id(2);
            }
            if moved.to_account_id == id(1) {
                moved.to_account_id = id(2);
            }
            moved
        })
        .collect();
    for entry in after.entries.iter_mut() {
        if entry.transaction.payment_method_id == Some(id(1)) {
            entry.transaction.payment_method_id = Some(id(2));
        }
    }
    for (index, group) in plan.counts_by_moment().iter().enumerate() {
        let opening = Reconciliation {
            id: id(999 + index as u64),
            date: CalendarContext::utc().day_of(group.at),
            reconciled_at: Some(group.at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Opening,
            origin: Some(ReconciliationOrigin::Merge),
            ..Default::default()
        };
        for (row, (k, actual)) in group.counts.iter().enumerate() {
            after.counted.push(ReconciledBalance {
                id: id(990_000 + index as u64 * 100 + row as u64),
                reconciliation_id: opening.id,
                account_id: k.account_id,
                currency: k.currency.clone(),
                actual_e4: *actual,
                ..Default::default()
            });
        }
        after.reconciliations.push(opening);
    }
    let moments: HashMap<Uuid, Instant> =
        after.reconciliations.iter().map(|r| (r.id, r.reconciled_at.unwrap_or(start()))).collect();
    let written: HashMap<Uuid, usize> = after.reconciliations.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    let mut counted: Vec<(usize, ReconciledBalance)> = after.counted.iter().cloned().enumerate().collect();
    counted.sort_by(|(lo, l), (ro, r)| {
        moments[&l.reconciliation_id]
            .cmp(&moments[&r.reconciliation_id])
            .then(written[&l.reconciliation_id].cmp(&written[&r.reconciliation_id]))
            .then(lo.cmp(ro))
    });
    after.counted = counted.into_iter().map(|(_, c)| c).collect();
    after
}

#[test]
fn theMergedAccountHoldsWhatTheTwoHeld() {
    for seed in 1..=60u64 {
        let history = history(seed);
        let before = balances(&history, &[source(), target(), other()]);
        let (plan, needs) = AccountMerge::plan(&source(), &target(), &history.transfers, &before, merged_at());
        let archived = PaymentMethod { archived: true, is_default: false, ..source() };
        let after = balances(&merged(&history, &plan), &[archived, plan.target.clone(), other()]);
        let shown = AccountMerge::balances_after(&plan, id(1), &before);
        assert!(plan.target.is_default, "seed {seed}: the main flag passes to the target");
        assert_eq!(
            plan.target.currencies().into_iter().collect::<HashSet<_>>(),
            HashSet::from([CurrencyCode::rub(), CurrencyCode::usd(), kzt()]),
            "seed {seed}"
        );
        assert!(plan.counts_by_moment().iter().all(|g| g.at < merged_at()), "seed {seed}: no count of its own");
        let amount = |b: &AccountBalances, k: &BalanceKey| b.get(k).and_then(|x| x.amount_e4());
        for currency in plan.target.currencies() {
            let into = BalanceKey::new(id(2), currency.clone());
            let from = BalanceKey::new(id(1), currency.clone());
            let moved: Vec<BalanceKey> =
                [into.clone(), from.clone()].into_iter().filter(|k| before.has_history(k)).collect();
            let counted: Vec<BalanceKey> =
                [into.clone(), from.clone()].into_iter().filter(|k| before.latest_anchor(k).is_some()).collect();
            let asked = moved.len() == 2 && counted.len() == 1;
            assert_eq!(needs.contains(&into), asked, "seed {seed}, {currency}");
            if asked || counted.is_empty() {
                if counted.is_empty() {
                    assert_eq!(amount(&after, &into), None, "seed {seed}, {currency}: still uncounted");
                }
                continue;
            }
            let together = AmountE4::sum(moved.iter().filter_map(|k| before.balance(k, now())));
            assert_eq!(amount(&after, &into), Some(together), "seed {seed}, {currency}");
            assert_eq!(shown.get(&into), Some(&together), "seed {seed}, {currency}: the dialog shows it");
            let at_merge = AmountE4::sum(moved.iter().filter_map(|k| before.balance(k, merged_at())));
            assert_eq!(after.balance(&into, merged_at()), Some(at_merge), "seed {seed}, {currency}");
        }
        for key in &plan.source_zero {
            assert_eq!(amount(&after, key), Some(AmountE4::ZERO), "seed {seed}, {key:?}: the source holds nothing");
        }
        for currency in other().currencies() {
            let key = BalanceKey::new(id(3), currency);
            assert_eq!(amount(&after, &key), amount(&before, &key), "seed {seed}");
        }
        let deleted: HashSet<Uuid> = plan.deleted_transfer_ids.iter().copied().collect();
        for transfer in &history.transfers {
            let pair: HashSet<Uuid> = HashSet::from([transfer.from_account_id, transfer.to_account_id]);
            let between = pair == HashSet::from([id(1), id(2)]);
            assert_eq!(deleted.contains(&transfer.id), between && !transfer.is_exchange(), "seed {seed}");
        }
    }
}
