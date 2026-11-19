//! Port of CoreAccountingTests/DebtReopeningTests.swift: the debt a deleted payment had closed.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::*;
use core_accounting::debt_rules::{DebtRules, NewDebtEntry};
use core_kit::model::{Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtType};
use core_kit::{AmountE4, Instant, Uuid};

/// Masha owed 1,000 ₽; 1,700 ₽ came back by the operation `back`: the line took 1,000 and the
/// debt closed.
fn masha() -> Debt {
    Debt {
        id: id(1),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Masha".into(),
        payments_are_expenses: false,
        closed: true,
        ..Default::default()
    }
}

fn back() -> Uuid {
    id(10)
}

fn lent(debt: &Debt, number: u64, amount: i64) -> DebtEntry {
    DebtRules::make_entry(NewDebtEntry {
        id: id(number),
        ..NewDebtEntry::new(debt.id, DebtEntryKind::Borrowed, AmountE4::whole(amount))
    })
}

fn payment(debt: &Debt, amount: i64, by: Uuid, number: u64) -> DebtEntry {
    DebtRules::make_entry(NewDebtEntry {
        id: id(number),
        transaction_id: Some(by),
        ..NewDebtEntry::new(debt.id, DebtEntryKind::Payment, AmountE4::whole(amount))
    })
}

fn set(ids: &[Uuid]) -> HashSet<Uuid> {
    ids.iter().copied().collect()
}

#[test]
fn theDebtAPaymentHadClosedIsOfferedBack() {
    let masha = masha();
    let journal = vec![lent(&masha, 101, 1_000), payment(&masha, 1_000, back(), 20)];
    let found = DebtRules::closed_by_deleting(&set(&[back()]), std::slice::from_ref(&masha), &journal);
    assert_eq!(found.iter().map(|d| d.id).collect::<Vec<_>>(), vec![masha.id]);
}

#[test]
fn anotherOperationLeavesItClosed() {
    let masha = masha();
    let journal = vec![lent(&masha, 101, 1_000), payment(&masha, 1_000, back(), 20)];
    assert!(DebtRules::closed_by_deleting(&set(&[id(99)]), &[masha], &journal).is_empty());
}

/// The remainder written off at the close and a payment of 400 before it: the debt is at zero;
/// without the payment 400 are owed again.
#[test]
fn aDebtClosedWithAWriteOffIsOwedAgainWithoutItsPayment() {
    let masha = masha();
    let write_off = DebtRules::make_entry(NewDebtEntry {
        id: id(30),
        ..NewDebtEntry::new(masha.id, DebtEntryKind::Adjustment, -AmountE4::whole(600))
    });
    let journal = vec![lent(&masha, 101, 1_000), payment(&masha, 400, back(), 20), write_off];
    assert!(DebtRules::balance(&journal).is_zero());
    let found = DebtRules::closed_by_deleting(&set(&[back()]), std::slice::from_ref(&masha), &journal);
    assert_eq!(found.iter().map(|d| d.id).collect::<Vec<_>>(), vec![masha.id]);
}

/// An open debt has nothing to open; a debt closed with money still owed on it was not closed by
/// that payment.
#[test]
fn onlyAClosedDebtThatWasAtZero() {
    let masha = masha();
    let open = Debt { closed: false, ..masha.clone() };
    let journal = vec![lent(&masha, 101, 1_000), payment(&masha, 1_000, back(), 20)];
    assert!(DebtRules::closed_by_deleting(&set(&[back()]), &[open], &journal).is_empty());

    let owing = vec![lent(&masha, 101, 1_000), payment(&masha, 400, back(), 21)];
    assert_eq!(DebtRules::balance(&owing), AmountE4::whole(600), "closed without a write-off");
    assert!(DebtRules::closed_by_deleting(&set(&[back()]), &[masha], &owing).is_empty());
}

#[test]
fn aDeletedDebtIsLeftAlone() {
    let masha = masha();
    let gone = Debt { deleted_at: Some(Instant::from_seconds(1_790_000_000)), ..masha.clone() };
    let journal = vec![lent(&masha, 101, 1_000), payment(&masha, 1_000, back(), 20)];
    assert!(DebtRules::closed_by_deleting(&set(&[back()]), &[gone], &journal).is_empty());
}

/// A debt I owe: the payments are mine, and the rule is the same.
#[test]
fn aDebtIOweWorksTheSame() {
    let loan = Debt {
        id: id(2),
        direction: DebtDirection::IOwe,
        type_: DebtType::Loan,
        name: "Loan".into(),
        closed: true,
        ..Default::default()
    };
    let journal = vec![lent(&loan, 201, 5_000), payment(&loan, 5_000, back(), 22)];
    let found = DebtRules::closed_by_deleting(&set(&[back()]), std::slice::from_ref(&loan), &journal);
    assert_eq!(found.iter().map(|d| d.id).collect::<Vec<_>>(), vec![loan.id]);
}

/// Several operations, several debts: each is named once, in the order of the debts given.
#[test]
fn eachDebtIsNamedOnce() {
    let masha = masha();
    let other = Debt {
        id: id(3),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Petya".into(),
        payments_are_expenses: false,
        closed: true,
        ..Default::default()
    };
    let second = id(11);
    let journal = vec![
        lent(&masha, 101, 1_000),
        payment(&masha, 500, back(), 20),
        payment(&masha, 500, second, 23),
        lent(&other, 301, 1_000),
        payment(&other, 1_000, second, 24),
    ];
    let found = DebtRules::closed_by_deleting(&set(&[back(), second]), &[other.clone(), masha.clone()], &journal);
    assert_eq!(found.iter().map(|d| d.id).collect::<Vec<_>>(), vec![other.id, masha.id]);
}
