//! Port of CoreAccountingTests/MyExpensesRuleTests.swift: what counts as my spending.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::debt_rules::{DebtRules, NewDebtEntry};
use core_accounting::my_expenses_rule::MyExpensesRule;
use core_accounting::operation_link::OperationLink;
use core_accounting::refund_index::RefundIndex;
use core_accounting::row_totals::RowTotals;
use core_kit::model::{
    Debt, DebtEntryKind, ForWhom, Quality, QualitySource, ReimbursementStatus, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, Uuid};

fn no_debts() -> HashMap<Uuid, Debt> {
    HashMap::new()
}

fn debts_of(debt: &Debt) -> HashMap<Uuid, Debt> {
    HashMap::from([(debt.id, debt.clone())])
}

fn total(entries: &[TransactionEntry]) -> AmountE4 {
    MyExpensesRule::total(entries, &no_debts())
}

fn by_category(entries: &[TransactionEntry]) -> core_accounting::my_expenses_rule::CategoryTotals {
    MyExpensesRule::by_category(entries, &no_debts())
}

fn owed(entries: &[TransactionEntry]) -> Vec<core_accounting::my_expenses_rule::OwedPart> {
    MyExpensesRule::owed_to_me(entries, &[])
}

fn kind_entry(
    number: u64,
    kind: TransactionKind,
    on: &'static str,
    parts: Vec<core_kit::model::TransactionPart>,
) -> TransactionEntry {
    entry_with(id(number), EntrySpec { kind, on, ..Default::default() }, parts)
}

fn on_entry(number: u64, on: &'static str, parts: Vec<core_kit::model::TransactionPart>) -> TransactionEntry {
    kind_entry(number, TransactionKind::Expense, on, parts)
}

fn owed_part(
    number: u64,
    category: Uuid,
    amount: i64,
    status: Option<ReimbursementStatus>,
) -> core_kit::model::TransactionPart {
    part_with(
        id(number),
        money(amount),
        PartSpec { category: Some(category), reimbursable: true, status, debtor: Some(id(50)), ..Default::default() },
    )
}

#[test]
fn reconciliationLinksNeverContributeToSpending() {
    for per_balance in [false, true] {
        let c = StartingCategories::new();
        let mut adjustment = entry(id(1), vec![part(id(11), money(9000), Some(c.groceries))]);
        let link = if per_balance {
            OperationLink::ReconciledBalance { reconciliation: Uuid::new_v4(), balance: Uuid::new_v4() }
        } else {
            OperationLink::Reconciliation(Uuid::new_v4())
        };
        adjustment.transaction.external_id = Some(link.external_id());
        let entries = [adjustment.clone()];
        assert_eq!(total(&entries), AmountE4::ZERO, "perBalance {per_balance}");
        assert!(!MyExpensesRule::is_my_spending(&adjustment.parts[0], &adjustment.transaction, None, None));
        assert_eq!(by_category(&entries).total(), AmountE4::ZERO);
        assert_eq!(RowTotals::from_entries(&entries, &no_debts(), &RefundIndex::default()).my_expenses, AmountE4::ZERO);
    }
}

#[test]
fn partsAddUpToTheTotal() {
    let c = StartingCategories::new();
    let dinner =
        entry(id(1), vec![part(id(11), money(600), Some(c.groceries)), part(id(12), money(400), Some(c.groceries))]);
    assert_eq!(dinner.transaction.amount_e4, money(1000));
    assert!(dinner.is_balanced());
    assert!(dinner.parts_balance().is_zero());
    assert!(dinner.is_split());
}

#[test]
fn aRefundOfAnAdjustmentDoesNotCreateNegativeSpending() {
    let c = StartingCategories::new();
    let mut adjustment = entry(id(1), vec![part(id(11), money(9000), Some(c.groceries))]);
    adjustment.transaction.external_id = Some(OperationLink::Reconciliation(Uuid::new_v4()).external_id());
    let mut refund =
        kind_entry(2, TransactionKind::Refund, "2026-03-10", vec![part(id(21), money(9000), Some(c.groceries))]);
    refund.parts[0].refund_of_part_id = Some(adjustment.parts[0].id);
    let entries = [adjustment.clone(), refund];
    let refunds = RefundIndex::new(entries.iter(), &no_debts());
    assert_eq!(refunds.moved_contribution(adjustment.parts[0].id), AmountE4::ZERO);
    assert_eq!(RowTotals::from_entries(&entries, &no_debts(), &refunds).my_expenses, AmountE4::ZERO);
}

#[test]
fn aPlainExpenseIsMySpending() {
    let c = StartingCategories::new();
    let groceries = entry(id(1), vec![part(id(11), money(1000), Some(c.groceries))]);
    assert_eq!(total(&[groceries]), money(1000));
}

#[test]
fn aPartPaidForSomebodyElseIsNotMySpending() {
    let c = StartingCategories::new();
    let dinner = entry(id(1), vec![part(id(11), money(600), Some(c.groceries)), owed_part(12, c.groceries, 400, None)]);
    assert_eq!(total(std::slice::from_ref(&dinner)), money(600));
    assert_eq!(MyExpensesRule::total_owed_to_me(&[dinner], &[]), money(400));
}

#[test]
fn aReturnedPartIsNotMySpendingAndHasLeftTheOwedList() {
    let c = StartingCategories::new();
    let dinner = entry(id(1), vec![owed_part(11, c.groceries, 400, Some(ReimbursementStatus::Returned))]);
    assert_eq!(total(std::slice::from_ref(&dinner)), AmountE4::ZERO);
    assert!(owed(&[dinner]).is_empty());
}

#[test]
fn aWrittenOffPartBecomesMySpending() {
    let c = StartingCategories::new();
    let dinner = entry(id(1), vec![owed_part(11, c.groceries, 400, Some(ReimbursementStatus::WrittenOff))]);
    let entries = [dinner];
    assert_eq!(total(&entries), money(400));
    assert!(owed(&entries).is_empty());
    assert_eq!(by_category(&entries).get(c.groceries), money(400));
}

#[test]
fn forWhomNeverChangesTheTotal() {
    let c = StartingCategories::new();
    let mine = entry(id(1), vec![part(id(11), money(3000), Some(c.groceries))]);
    let present = entry(
        id(2),
        vec![part_with(
            id(21),
            money(3000),
            PartSpec { category: Some(c.groceries), for_whom: ForWhom::Friends, ..Default::default() },
        )],
    );
    assert_eq!(total(std::slice::from_ref(&mine)), total(std::slice::from_ref(&present)));
    let entries = [mine, present];
    let both = MyExpensesRule::by_for_whom(&entries, &no_debts());
    assert_eq!(both[&ForWhom::Me], money(3000));
    assert_eq!(both[&ForWhom::Friends], money(3000));
    assert_eq!(AmountE4::sum(both.values().copied()), total(&entries));
}

#[test]
fn aRefundReducesItsOwnCategory() {
    let c = StartingCategories::new();
    let phone = on_entry(1, "2026-03-01", vec![part(id(11), money(50000), Some(c.groceries))]);
    let back =
        kind_entry(2, TransactionKind::Refund, "2026-03-05", vec![part(id(21), money(20000), Some(c.groceries))]);
    let food = on_entry(3, "2026-03-06", vec![part(id(31), money(1000), Some(c.health))]);
    let entries = [phone, back, food];
    let totals = by_category(&entries);
    assert_eq!(totals.get(c.groceries), money(30000));
    assert_eq!(totals.get(c.health), money(1000));
    assert_eq!(total(&entries), money(31000));
}

/// Something bought for a friend and taken back to the shop: that money was never mine, so a
/// refund part marked «за другого» never takes anything off my spending — the month would go
/// below what I actually spent.
#[test]
fn aRefundOfAPartBoughtForSomebodyElseLeavesMySpendingAlone() {
    let c = StartingCategories::new();
    let mine = on_entry(1, "2026-03-01", vec![part(id(11), money(1000), Some(c.groceries))]);
    let back = kind_entry(2, TransactionKind::Refund, "2026-03-05", vec![owed_part(21, c.groceries, 400, None)]);
    assert_eq!(MyExpensesRule::contribution(&back.parts[0], &back.transaction, None, None), AmountE4::ZERO);
    let entries = [mine, back];
    assert_eq!(total(&entries), money(1000));
    assert_eq!(by_category(&entries).get(c.groceries), money(1000));
}

/// The status of a refund part changes nothing. Only an expense part is ever returned or written
/// off in the app — the «Owed to me» list and the write-off button know nothing else — so a
/// status on a refund part can only come from outside, and the rule does not lean on it.
#[test]
fn aReimbursableRefundPartNeverReducesMySpending() {
    for status in [ReimbursementStatus::Expected, ReimbursementStatus::Returned, ReimbursementStatus::WrittenOff] {
        let c = StartingCategories::new();
        let mine = on_entry(1, "2026-03-01", vec![part(id(11), money(1000), Some(c.groceries))]);
        let back =
            kind_entry(2, TransactionKind::Refund, "2026-03-05", vec![owed_part(21, c.groceries, 400, Some(status))]);
        assert_eq!(MyExpensesRule::contribution(&back.parts[0], &back.transaction, None, None), AmountE4::ZERO);
        assert_eq!(total(&[mine, back]), money(1000), "{status:?}");
    }
}

#[test]
fn aRefundOutOfAGoalTakesTheProgressBack() {
    let c = StartingCategories::new();
    let goal_id = id(70);
    let goal_part = |number: u64, amount: i64| {
        part_with(
            id(number),
            money(amount),
            PartSpec { category: Some(c.goals_trip), goal: Some(goal_id), ..Default::default() },
        )
    };
    let contribution = on_entry(1, "2026-03-01", vec![goal_part(11, 10000)]);
    let back = kind_entry(2, TransactionKind::Refund, "2026-03-20", vec![goal_part(21, 4000)]);
    let entries = [contribution, back];
    let progress = MyExpensesRule::goal_progress(&entries);
    assert_eq!(progress[&goal_id], money(6000));
    assert_eq!(total(&entries), money(6000));
}

#[test]
fn incomeAndReimbursementsAreNeverSpending() {
    let salary = kind_entry(1, TransactionKind::Income, "2026-03-10", vec![part(id(11), money(100_000), None)]);
    let paid_back = kind_entry(2, TransactionKind::Reimbursement, "2026-03-10", vec![part(id(21), money(400), None)]);
    assert_eq!(total(&[salary, paid_back]), AmountE4::ZERO);
}

fn debt_entry(number: u64, debt: &Debt, kind: TransactionKind, amount: i64, category: Uuid) -> TransactionEntry {
    entry_with(
        id(number),
        EntrySpec { kind, debt_id: Some(debt.id), ..Default::default() },
        vec![part(id(number * 10 + 1), money(amount), Some(category))],
    )
}

#[test]
fn aPaymentOnADebtIAlreadyHadIsAnExpense() {
    let c = StartingCategories::new();
    let debt = existing_debt(id(200), Some(c.loans_car));
    let payment = debt_entry(1, &debt, TransactionKind::Expense, 25000, c.loans_car);
    assert_eq!(MyExpensesRule::total(&[payment], &debts_of(&debt)), money(25000));
}

#[test]
fn aPaymentOnSomethingBoughtInInstalmentsIsNotAnExpense() {
    let c = StartingCategories::new();
    let debt = purchase_debt(id(200));
    let payment = debt_entry(1, &debt, TransactionKind::Expense, 25000, c.loans_car);
    assert_eq!(MyExpensesRule::total(&[payment], &debts_of(&debt)), AmountE4::ZERO);
}

#[test]
fn aPaymentWhoseDebtWasNotSuppliedIsLeftOut() {
    let c = StartingCategories::new();
    let debt = purchase_debt(id(200));
    let payment = debt_entry(1, &debt, TransactionKind::Expense, 25000, c.loans_car);
    assert_eq!(total(&[payment]), AmountE4::ZERO);
}

#[test]
fn aPurchaseOnCreditIsAnExpenseRightAway() {
    let c = StartingCategories::new();
    let debt = purchase_debt(id(200));
    let laptop = entry_with(
        id(1),
        EntrySpec { credit_debt_id: Some(debt.id), ..Default::default() },
        vec![part(id(11), money(120_000), Some(c.groceries))],
    );
    assert_eq!(MyExpensesRule::total(&[laptop], &debts_of(&debt)), money(120_000));
}

#[test]
fn aRefundOfAPaymentThatWasNeverAnExpenseDoesNotReduceMySpending() {
    // The payment on something bought in instalments is not an expense, so the money coming back
    // for it must not be taken off my spending either.
    let c = StartingCategories::new();
    let debt = purchase_debt(id(200));
    let debts = debts_of(&debt);
    let groceries = entry(id(1), vec![part(id(11), money(30000), Some(c.groceries))]);
    let payment = debt_entry(2, &debt, TransactionKind::Expense, 25000, c.loans_car);
    let bounced = debt_entry(3, &debt, TransactionKind::Refund, 25000, c.loans_car);
    assert_eq!(MyExpensesRule::total(&[groceries.clone(), payment.clone()], &debts), money(30000));
    assert_eq!(MyExpensesRule::total(&[groceries, payment.clone(), bounced.clone()], &debts), money(30000));
    assert_eq!(MyExpensesRule::by_category(&[payment, bounced], &debts).get(c.loans_car), AmountE4::ZERO);
}

#[test]
fn aRefundOnADebtNobodySuppliedIsLeftOutJustLikeItsPayment() {
    // Without the debt the payment is left out, so its refund has to be left out too — otherwise
    // the pair turns into spending below zero.
    let c = StartingCategories::new();
    let debt = existing_debt(id(200), None);
    let payment = debt_entry(1, &debt, TransactionKind::Expense, 25000, c.loans_car);
    let bounced = debt_entry(2, &debt, TransactionKind::Refund, 25000, c.loans_car);
    assert_eq!(total(&[payment, bounced]), AmountE4::ZERO);
}

#[test]
fn aPurchaseOnCreditIsNotCountedAgainWhenItsPaymentsAreExpenses() {
    // The «payments are expenses» switch of the debt card decides which side counts. With it on,
    // the payments are the expense and the purchase must not be counted a second time (one
    // purchase is an expense exactly once).
    let c = StartingCategories::new();
    let debt = Debt { payments_are_expenses: true, ..purchase_debt(id(200)) };
    let purchase = entry_with(
        id(1),
        EntrySpec { on: "2026-01-10", credit_debt_id: Some(debt.id), ..Default::default() },
        vec![part(id(11), money(120_000), Some(c.groceries))],
    );
    let payment = |number: u64, on: &'static str| {
        entry_with(
            id(number),
            EntrySpec { on, debt_id: Some(debt.id), ..Default::default() },
            vec![part(id(number * 10 + 1), money(60000), Some(c.loans_car))],
        )
    };
    let entries = [purchase, payment(2, "2026-02-10"), payment(3, "2026-03-10")];
    assert_eq!(MyExpensesRule::total(&entries, &debts_of(&debt)), money(120_000));
    assert_eq!(MyExpensesRule::by_category(&entries, &debts_of(&debt)).get(c.groceries), AmountE4::ZERO);
}

#[test]
fn aPurchaseOnCreditStillCountsWhenTheDebtWasNotSupplied() {
    // The payments of an unknown debt are left out, so the purchase has to stay in: between the
    // two, the money is shown exactly once.
    let c = StartingCategories::new();
    let debt = purchase_debt(id(200));
    let laptop = entry_with(
        id(1),
        EntrySpec { credit_debt_id: Some(debt.id), ..Default::default() },
        vec![part(id(11), money(120_000), Some(c.groceries))],
    );
    assert_eq!(total(&[laptop]), money(120_000));
}

#[test]
fn debtBalancesStayOutOfTheTotals() {
    let debt = existing_debt(id(200), None);
    let journal = [DebtRules::make_entry(NewDebtEntry::new(debt.id, DebtEntryKind::Borrowed, money(500_000)))];
    assert_eq!(DebtRules::balance(journal.iter()), money(500_000));
    assert_eq!(MyExpensesRule::total(&[], &debts_of(&debt)), AmountE4::ZERO);
}

#[test]
fn deletedOperationsAreIgnored() {
    let c = StartingCategories::new();
    let gone = entry_with(
        id(1),
        EntrySpec { deleted: true, ..Default::default() },
        vec![part(id(11), money(1000), Some(c.groceries))],
    );
    assert_eq!(total(std::slice::from_ref(&gone)), AmountE4::ZERO);
    assert!(owed(&[gone]).is_empty());
}

#[test]
fn owedPartsAreListedOldestFirst() {
    let c = StartingCategories::new();
    let march = on_entry(1, "2026-03-10", vec![owed_part(11, c.groceries, 400, None)]);
    let february = on_entry(2, "2026-02-02", vec![owed_part(21, c.health, 250, None)]);
    let found = owed(&[march, february]);
    assert_eq!(found.iter().map(|o| o.part_id).collect::<Vec<_>>(), vec![id(21), id(11)]);
    assert_eq!(found[0].category_id, Some(c.health));
}

/// A shortfall left of an owed part stays with the person and the event of the purchase, so the
/// owed part has to bring them along.
#[test]
fn anOwedPartKnowsWhomItWasForAndItsEvent() {
    let c = StartingCategories::new();
    let mut ticket = part_with(
        id(11),
        money(1500),
        PartSpec {
            category: Some(c.groceries),
            for_whom: ForWhom::Friends,
            reimbursable: true,
            debtor: Some(id(50)),
            ..Default::default()
        },
    );
    ticket.for_person_id = Some(id(51));
    ticket.event_id = Some(id(70));
    let found = owed(&[entry(id(1), vec![ticket])]);
    assert_eq!(found[0].for_person_id, Some(id(51)));
    assert_eq!(found[0].debtor_person_id, Some(id(50)));
    assert_eq!(found[0].event_id, Some(id(70)));
}

#[test]
fn categoryTotalsRollUpToTheParent() {
    let c = StartingCategories::new();
    let fuel = entry(id(1), vec![part(id(11), money(4000), Some(c.fuel))]);
    let fine = entry(id(2), vec![part(id(21), money(500), Some(c.fines))]);
    let loose = entry(id(3), vec![part(id(31), money(100), None)]);
    let totals = by_category(&[fuel, fine, loose]);
    assert_eq!(totals.uncategorized, money(100));
    let rolled = totals.rolled_up(&c.tree);
    assert_eq!(rolled.get(c.car), money(4500));
    assert_eq!(rolled.total(), money(4600));
}

fn rated(number: u64, category: Uuid, amount: i64, quality: Quality) -> core_kit::model::TransactionPart {
    part_with(
        id(number),
        money(amount),
        PartSpec { category: Some(category), quality: Some(quality), ..Default::default() },
    )
}

#[test]
fn qualityTotalsSplitTheSameMoney() {
    let c = StartingCategories::new();
    let entries = [
        entry(id(1), vec![rated(11, c.groceries, 1000, Quality::Neutral), rated(12, c.fines, 500, Quality::Bad)]),
        entry(id(2), vec![part(id(21), money(2000), Some(c.education))]),
    ];
    let totals =
        MyExpensesRule::by_quality(&entries, &no_debts(), &core_accounting::category_tree::CategoryTree::new(&[]));
    assert_eq!(totals[&Quality::Bad], money(500));
    assert_eq!(totals[&Quality::Neutral], money(3000));
    assert_eq!(AmountE4::sum(totals.values().copied()), total(&entries));
}

/// A part stored without a quality is counted the way the ledger counts it: by the resolver — a
/// goal is good, then my last rating of the same description, then the category, a subcategory
/// following its parent. Not as «neutral» whatever the category says.
#[test]
fn aPartWithoutAQualityIsResolvedAsTheLedgerResolvesIt() {
    let c = StartingCategories::new();
    let entries = [
        entry(id(1), vec![part(id(11), money(2000), Some(c.education))]),
        entry(id(2), vec![part(id(21), money(300), Some(c.pharmacy))]),
        entry(id(3), vec![part(id(31), money(700), Some(c.goals_trip))]),
        entry_with(
            id(4),
            EntrySpec { on: "2026-03-01", note: Some("Taxi".into()), ..Default::default() },
            vec![part_with(
                id(41),
                money(400),
                PartSpec {
                    category: Some(c.groceries),
                    quality: Some(Quality::Bad),
                    quality_source: Some(QualitySource::Manual),
                    ..Default::default()
                },
            )],
        ),
        entry_with(
            id(5),
            EntrySpec { note: Some("taxi".into()), ..Default::default() },
            vec![part(id(51), money(500), Some(c.groceries))],
        ),
        entry(id(6), vec![part(id(61), money(100), Some(c.groceries))]),
    ];
    let totals = MyExpensesRule::by_quality(&entries, &no_debts(), &c.tree);
    assert_eq!(totals[&Quality::Good], money(3000));
    assert_eq!(totals[&Quality::Bad], money(900));
    assert_eq!(totals[&Quality::Neutral], money(100));
    assert_eq!(AmountE4::sum(totals.values().copied()), total(&entries));
}
