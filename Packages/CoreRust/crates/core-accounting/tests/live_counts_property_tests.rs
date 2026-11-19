//! Port of CoreAccountingTests/LiveCountsPropertyTests.swift: live counts, random histories.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, HashMap};

use common::count_book::{Count, CountBook, live_counts_tree};
use common::dice::MoneyDice;
use common::*;
use core_accounting::accounts::live_counts::{OperationChange, ReconcileCategories};
use core_accounting::operation_link::OperationLink;
use core_kit::model::{
    BalanceKey, PaymentMethod, PaymentMethodKind, Transaction, TransactionEntry, TransactionKind, TransactionPart,
    Transfer,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant, Uuid};

fn reconcile() -> ReconcileCategories {
    ReconcileCategories { expense: id(900), income: id(901) }
}

fn accounts() -> Vec<PaymentMethod> {
    vec![
        PaymentMethod {
            id: id(1),
            name: "Card".into(),
            currency: Some(CurrencyCode::rub()),
            is_default: true,
            ..Default::default()
        },
        PaymentMethod {
            id: id(2),
            name: "Cash".into(),
            kind: PaymentMethodKind::Cash,
            currency: Some(CurrencyCode::rub()),
            other_currencies: vec![CurrencyCode::usd()],
            ..Default::default()
        },
    ]
}

fn at(day_index: i64, hour: i64) -> Instant {
    moment("2026-09-01").adding_seconds(day_index * 86_400 + hour * 3_600)
}

fn random_operation(dice: &mut MoneyDice, number: u64, keys: &[BalanceKey], day_index: i64) -> TransactionEntry {
    let key = dice.pick(keys);
    let kind = if dice.chance(30) { TransactionKind::Income } else { TransactionKind::Expense };
    let amount = dice.amount(5_000);
    let hour = dice.int(0, 23);
    TransactionEntry {
        transaction: Transaction {
            id: id(number),
            payment_method_id: Some(key.account_id),
            ..Transaction::new(kind, at(day_index, hour), key.currency.clone(), amount)
        },
        parts: vec![TransactionPart {
            id: id(number * 10 + 7),
            category_id: Some(if kind == TransactionKind::Expense { id(110) } else { id(119) }),
            ..TransactionPart::new(id(number), amount)
        }],
    }
}

fn plain_sum(book: &CountBook, key: &BalanceKey, after: Instant, through: Instant) -> AmountE4 {
    let mut sum = AmountE4::ZERO;
    for entry in book.entries.iter().filter(|e| e.transaction.external_id.is_none()) {
        let t = &entry.transaction;
        if t.payment_method_id != Some(key.account_id)
            || t.currency != key.currency
            || t.occurred_at <= after
            || t.occurred_at > through
        {
            continue;
        }
        sum += if t.kind == TransactionKind::Expense { -t.amount_e4 } else { t.amount_e4 };
    }
    for transfer in book.transfers.iter().filter(|t| t.occurred_at > after && t.occurred_at <= through) {
        if transfer.from() == *key {
            sum += -transfer.from_amount_e4;
        }
        if transfer.to() == *key {
            sum += transfer.to_amount_e4;
        }
    }
    sum
}

fn check(book: &CountBook, seed: u64) {
    let live = book.live_ids();
    let moments: HashMap<Uuid, Instant> =
        book.reconciliations.iter().filter_map(|r| r.reconciled_at.map(|a| (r.id, a))).collect();
    let mut by_key: BTreeMap<BalanceKey, Vec<_>> = BTreeMap::new();
    for b in &book.balances {
        by_key.entry(b.key()).or_default().push(b.clone());
    }
    for (key, counts) in &by_key {
        for index in 1..counts.len() {
            let count = &counts[index];
            if !live.contains(&count.id) {
                continue;
            }
            let previous = &counts[index - 1];
            let (Some(from), Some(to)) =
                (moments.get(&previous.reconciliation_id), moments.get(&count.reconciliation_id))
            else {
                continue;
            };
            let expected = previous.actual_e4 + plain_sum(book, key, *from, *to);
            assert_eq!(count.expected_e4, Some(expected), "seed {seed}: expected of a live count");
            assert_eq!(count.difference_e4, Some(count.actual_e4 - expected), "seed {seed}: difference");
            let operation = book.operation(count.id);
            match count.difference_e4 {
                Some(difference) if count.records_difference == Some(true) && !difference.is_zero() => {
                    let operation = operation.unwrap_or_else(|| panic!("seed {seed}: no operation"));
                    assert_eq!(operation.transaction.amount_e4, difference.magnitude(), "seed {seed}");
                    let kind =
                        if difference.is_negative() { TransactionKind::Expense } else { TransactionKind::Income };
                    assert_eq!(operation.transaction.kind, kind, "seed {seed}");
                    assert_eq!(count.transaction_id, Some(operation.id()), "seed {seed}");
                }
                _ => {
                    assert!(operation.is_none(), "seed {seed}: no operation at zero or in keep mode");
                    assert_eq!(count.transaction_id, None, "seed {seed}");
                }
            }
        }
    }
    let count_ids: std::collections::HashSet<Uuid> = book.balances.iter().map(|b| b.id).collect();
    for entry in &book.entries {
        if let Some(OperationLink::ReconciledBalance { balance, .. }) =
            OperationLink::from_external_id(entry.transaction.external_id.as_deref())
        {
            assert!(count_ids.contains(&balance), "seed {seed}: an operation without its count");
        }
    }
    let engine = book.engine();
    for (key, counts) in &by_key {
        let Some(latest) = counts.last() else { continue };
        let Some(from) = moments.get(&latest.reconciliation_id) else { continue };
        let after = plain_sum(book, key, *from, engine.now());
        assert_eq!(
            engine.get(key).and_then(|b| b.amount_e4()),
            Some(latest.actual_e4 + after),
            "seed {seed}: balance now"
        );
    }
}

#[test]
fn theDifferencesFollowTheBooks() {
    for seed in 1..=40u64 {
        let mut dice = MoneyDice::new(seed);
        let mut book = CountBook::new(accounts(), live_counts_tree(), reconcile());
        book.rates.insert(CurrencyCode::usd(), Decimal::from(90));
        let keys = [
            BalanceKey::new(id(1), CurrencyCode::rub()),
            BalanceKey::new(id(2), CurrencyCode::rub()),
            BalanceKey::new(id(2), CurrencyCode::usd()),
        ];
        let first: Vec<(BalanceKey, AmountE4)> = keys.iter().map(|k| (k.clone(), dice.amount(50_000))).collect();
        book.add_count(10, at(0, 9), &first);
        let mut next = 1_000u64;
        for _ in 0..3 {
            let day_index = dice.int(0, 29);
            book.entries.push(random_operation(&mut dice, next, &keys, day_index));
            next += 1;
        }
        for (number, day_index, hour) in [(11, 12, 10), (12, 24, 18)] {
            let records = dice.chance(70);
            let counts: Vec<(BalanceKey, AmountE4)> = keys.iter().map(|k| (k.clone(), dice.amount(60_000))).collect();
            book.add_count_with(number, at(day_index, hour), Count { records, ..Count::default() }, &counts);
        }
        check(&book, seed);
        for _ in 0..25 {
            match dice.below(5) {
                0 | 1 => {
                    let day_index = dice.int(0, 29);
                    book.entries.push(random_operation(&mut dice, next, &keys, day_index));
                    next += 1;
                }
                2 => {
                    let ordinary: Vec<usize> = (0..book.entries.len())
                        .filter(|i| book.entries[*i].transaction.external_id.is_none())
                        .collect();
                    if ordinary.is_empty() {
                        continue;
                    }
                    let index = dice.pick(&ordinary);
                    let (d, h) = (dice.int(0, 29), dice.int(0, 23));
                    book.entries[index].transaction.occurred_at = at(d, h);
                    let amount = dice.amount(5_000);
                    book.entries[index].transaction.amount_e4 = amount;
                    book.entries[index].parts[0].amount_e4 = amount;
                }
                3 => {
                    let ordinary: Vec<usize> = (0..book.entries.len())
                        .filter(|i| book.entries[*i].transaction.external_id.is_none())
                        .collect();
                    if ordinary.is_empty() {
                        continue;
                    }
                    let index = dice.pick(&ordinary);
                    book.entries.remove(index);
                }
                _ => {
                    let amount = dice.amount(3_000);
                    let (d, h) = (dice.int(0, 29), dice.int(0, 23));
                    book.transfers.push(Transfer {
                        id: id(next),
                        occurred_at: at(d, h),
                        from_account_id: keys[0].account_id,
                        from_currency: keys[0].currency.clone(),
                        from_amount_e4: amount,
                        to_account_id: keys[1].account_id,
                        to_currency: keys[1].currency.clone(),
                        to_amount_e4: amount,
                        ..Default::default()
                    });
                    next += 1;
                }
            }
            book.settle();
            check(&book, seed);
        }
    }
}

#[test]
fn aSecondSettleChangesNothing() {
    for seed in 1..=40u64 {
        let mut dice = MoneyDice::new(seed.wrapping_add(1_000));
        let mut book = CountBook::new(accounts(), live_counts_tree(), reconcile());
        let key = BalanceKey::new(id(1), CurrencyCode::rub());
        book.add_count(10, at(0, 9), &[(key.clone(), money(50_000))]);
        let second = dice.amount(60_000);
        book.add_count(11, at(15, 9), &[(key.clone(), second)]);
        for number in 0..10u64 {
            let day_index = dice.int(0, 29);
            book.entries.push(random_operation(&mut dice, 2_000 + number, std::slice::from_ref(&key), day_index));
        }
        book.settle();
        let settled = book.clone();
        let again = book.settle();
        assert_eq!(book.balances, settled.balances, "seed {seed}");
        assert_eq!(book.entries, settled.entries, "seed {seed}");
        assert!(again.iter().all(|r| !r.count_changed && r.operation == OperationChange::None), "seed {seed}");
    }
}
