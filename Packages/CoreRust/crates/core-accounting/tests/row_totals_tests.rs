//! Port of CoreAccountingTests/RowTotalsTests.swift: what a day or a selection comes to.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::refund_index::RefundIndex;
use core_accounting::row_totals::{RowTotals, RowTotalsGroup};
use core_kit::AmountE4;
use core_kit::model::{Debt, ReimbursementStatus, TransactionEntry, TransactionKind};

fn totals(entries: &[TransactionEntry]) -> RowTotals {
    RowTotals::from_entries(entries, &HashMap::new(), &RefundIndex::default())
}

fn with_debts(entries: &[TransactionEntry], debts: &HashMap<core_kit::Uuid, Debt>) -> RowTotals {
    RowTotals::from_entries(entries, debts, &RefundIndex::default())
}

fn owed(
    part_id: u64,
    amount: AmountE4,
    category: core_kit::Uuid,
    status: Option<ReimbursementStatus>,
) -> core_kit::model::TransactionPart {
    part_with(
        id(part_id),
        amount,
        PartSpec { category: Some(category), reimbursable: true, status, debtor: Some(id(50)), ..Default::default() },
    )
}

fn of_kind(number: u64, kind: TransactionKind, parts: Vec<core_kit::model::TransactionPart>) -> TransactionEntry {
    entry_with(id(number), EntrySpec { kind, ..Default::default() }, parts)
}

/// One day with a bit of everything: the four sums never borrow from one another.
#[test]
fn eachSumTakesOnlyWhatBelongsToIt() {
    let c = StartingCategories::new();
    let groceries = entry(id(1), vec![part(id(11), money(1000), Some(c.groceries))]);
    let dinner =
        entry(id(2), vec![part(id(21), money(200), Some(c.groceries)), owed(22, money(400), c.groceries, None)]);
    let given_up = entry(id(3), vec![owed(31, money(250), c.groceries, Some(ReimbursementStatus::WrittenOff))]);
    let refund = of_kind(4, TransactionKind::Refund, vec![part(id(41), money(100), Some(c.groceries))]);
    let salary = of_kind(5, TransactionKind::Income, vec![part(id(51), money(5000), Some(c.salary))]);
    let money_back = of_kind(6, TransactionKind::Reimbursement, vec![part(id(61), money(300), None)]);
    let deleted = entry_with(
        id(7),
        EntrySpec { deleted: true, ..Default::default() },
        vec![part(id(71), money(999), Some(c.groceries))],
    );

    let t = totals(&[groceries, dinner, given_up, refund, salary, money_back, deleted]);

    // 1000 + 200 + 250 written off − 100 refunded.
    assert_eq!(t.my_expenses, money(1350));
    assert_eq!(t.income, money(5000));
    // Only what still waits: the written-off part is my spending now.
    assert_eq!(t.for_others, money(400));
    // Money given back is neither income nor spending.
    assert_eq!(t.money_returned, money(300));
    assert_eq!(
        t.non_empty_groups(),
        vec![
            RowTotalsGroup::MyExpenses,
            RowTotalsGroup::Income,
            RowTotalsGroup::ForOthers,
            RowTotalsGroup::MoneyReturned
        ]
    );
    assert_eq!(t.get(RowTotalsGroup::Income), money(5000));
}

/// Two operations that were each accepted alone, on one day: the day's total used to trap on
/// every open of the day. Now it stops at the edge of what money holds.
#[test]
fn aDayOfHugeOperationsDoesNotTrap() {
    let c = StartingCategories::new();
    let huge = AmountE4::new(6_000_000_000_000_000_000);
    let first = entry(id(1), vec![part(id(11), huge, Some(c.groceries))]);
    let second = entry(id(2), vec![part(id(21), huge, Some(c.groceries))]);
    assert_eq!(totals(&[first, second]).my_expenses, AmountE4::new(i64::MAX));
}

/// The day's one signed figure, as the design's two days add up: today three purchases
/// (−250 − 1 840 − 560 = −2 650), yesterday a salary and two purchases
/// (120 000 − 299 − 1 120 = +118 581). Money paid for somebody else goes out, money given back
/// comes in.
#[test]
fn theNetOfADayIsWhatCameInLessWhatWentOut() {
    let c = StartingCategories::new();
    let spent = |n: u64, amount: i64| entry(id(n), vec![part(id(n * 10), money(amount), Some(c.groceries))]);
    let today = totals(&[spent(1, 250), spent(2, 1840), spent(3, 560)]);
    assert_eq!(today.net(), -money(2650));
    let salary = of_kind(4, TransactionKind::Income, vec![part(id(41), money(120_000), Some(c.salary))]);
    let yesterday = totals(&[salary, spent(5, 299), spent(6, 1120)]);
    assert_eq!(yesterday.net(), money(118_581));
    let for_anya = entry(id(7), vec![owed(71, money(400), c.groceries, None)]);
    let back = of_kind(8, TransactionKind::Reimbursement, vec![part(id(81), money(300), None)]);
    assert_eq!(totals(&[for_anya, back]).net(), -money(100));
    assert_eq!(RowTotals::ZERO.net(), AmountE4::ZERO);
}

#[test]
fn emptyGroupsAreNotShown() {
    let c = StartingCategories::new();
    let coffee = entry(id(1), vec![part(id(11), money(250), Some(c.groceries))]);
    assert_eq!(totals(&[coffee]).non_empty_groups(), vec![RowTotalsGroup::MyExpenses]);
    assert!(totals(&[]).is_empty());
    assert_eq!(totals(&[]), RowTotals::ZERO);
}

/// The day header follows the same debt rules as the month: a payment on something bought in
/// instalments is not spending, a payment on an old loan is.
#[test]
fn aPaymentOnADebtCountsOnlyWhenTheDebtSaysSo() {
    let c = StartingCategories::new();
    let instalments = purchase_debt(id(200));
    let loan = existing_debt(id(201), None);
    let debts = HashMap::from([(instalments.id, instalments.clone()), (loan.id, loan.clone())]);
    let laptop = entry_with(
        id(1),
        EntrySpec { debt_id: Some(instalments.id), ..Default::default() },
        vec![part(id(11), money(5000), Some(c.loans_car))],
    );
    let car = entry_with(
        id(2),
        EntrySpec { debt_id: Some(loan.id), ..Default::default() },
        vec![part(id(21), money(7000), Some(c.loans_car))],
    );

    assert!(with_debts(std::slice::from_ref(&laptop), &debts).is_empty());
    assert_eq!(with_debts(&[laptop, car], &debts).my_expenses, money(7000));
}

/// A refund of something bought for somebody else is neither my spending nor money I laid out for
/// them.
#[test]
fn aReimbursableRefundPartIsInNoSum() {
    let c = StartingCategories::new();
    let back = of_kind(1, TransactionKind::Refund, vec![owed(11, money(400), c.groceries, None)]);
    assert!(totals(&[back]).is_empty());
}

/// Every operation of a day selected at once comes to exactly the day's header.
#[test]
fn theWholeDayAddsUpFromItsOperations() {
    let c = StartingCategories::new();
    let one = entry(id(1), vec![part(id(11), m("12.34"), Some(c.groceries))]);
    let two = entry(id(2), vec![part(id(21), m("0.66"), Some(c.fuel))]);
    let day = totals(&[one.clone(), two.clone()]);
    let separately = totals(&[one]).my_expenses + totals(&[two]).my_expenses;
    assert_eq!(day.my_expenses, separately);
    assert_eq!(day.my_expenses, money(13));
}
