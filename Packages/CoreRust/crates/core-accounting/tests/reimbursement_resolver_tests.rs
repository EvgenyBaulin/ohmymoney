//! Port of CoreAccountingTests/ReimbursementResolverTests.swift: getting the money back from a
//! person.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::*;
use core_accounting::my_expenses_rule::{MyExpensesRule, OwedPart};
use core_accounting::reimbursement_resolver::{
    ReimbursementAllocation, ReimbursementError, ReimbursementOutcome, ReimbursementResolver,
};
use core_kit::model::{ReimbursementStatus, SystemRole, TransactionEntry};
use core_kit::{AmountE4, CurrencyCode, Uuid};

fn debtor() -> Uuid {
    id(50)
}

fn owed_entry(transaction: u64, on: &'static str, part_id: u64, amount: i64, category: Uuid) -> TransactionEntry {
    entry_with(
        id(transaction),
        EntrySpec { on, ..Default::default() },
        vec![part_with(
            id(part_id),
            money(amount),
            PartSpec { category: Some(category), reimbursable: true, debtor: Some(debtor()), ..Default::default() },
        )],
    )
}

fn march() -> TransactionEntry {
    owed_entry(1, "2026-03-10", 11, 400, StartingCategories::new().groceries)
}

fn owed_parts() -> Vec<OwedPart> {
    let february = owed_entry(2, "2026-02-02", 21, 250, StartingCategories::new().health);
    MyExpensesRule::owed_to_me(&[march(), february], &[])
}

fn resolve(
    amount: AmountE4,
    parts: &[OwedPart],
    allocation: Option<&[ReimbursementAllocation]>,
) -> Result<ReimbursementOutcome, ReimbursementError> {
    ReimbursementResolver::resolve(id(9), amount, parts, allocation, None, &mut Uuid::new_v4)
}

fn share(part: u64, amount: i64) -> ReimbursementAllocation {
    ReimbursementAllocation { part_id: id(part), amount_e4: money(amount) }
}

#[test]
fn theMoneyIsSpreadOldestFirst() {
    let allocations = ReimbursementResolver::allocate(money(300), &owed_parts());
    assert_eq!(allocations.iter().map(|a| a.part_id).collect::<Vec<_>>(), vec![id(21), id(11)]);
    assert_eq!(allocations.iter().map(|a| a.amount_e4).collect::<Vec<_>>(), vec![money(250), money(50)]);
}

#[test]
fn aReimbursementClosesTheSelectedParts() {
    let mut next = 900u64;
    let outcome = ReimbursementResolver::resolve(id(9), money(650), &owed_parts(), None, None, &mut || {
        next += 1;
        id(next)
    })
    .unwrap();
    assert_eq!(outcome.closed_part_ids, vec![id(21), id(11)]);
    assert_eq!(outcome.links.len(), 2);
    assert_eq!(outcome.links.iter().map(|l| l.part_id).collect::<Vec<_>>(), vec![id(21), id(11)]);
    assert!(outcome.links.iter().all(|l| l.reimbursement_tx_id == id(9)));
    assert_eq!(outcome.links.iter().map(|l| l.id).collect::<Vec<_>>(), vec![id(901), id(902)]);
    assert_eq!(outcome.allocated_e4(), money(650));
    assert!(outcome.surplus.is_none());
    assert!(outcome.shortfalls.is_empty());
    assert_eq!(outcome.received_e4(), money(650));
}

#[test]
fn moreMoneyThanIPaidIsIncomeInSurcharges() {
    let outcome = resolve(money(700), &owed_parts(), None).unwrap();
    let surplus = outcome.surplus.clone().unwrap();
    assert_eq!(surplus.amount_e4, money(50));
    assert_eq!(surplus.system_role(), SystemRole::Surcharges);
    assert_eq!(outcome.allocated_e4(), money(650));
    assert!(outcome.shortfalls.is_empty());
    assert_eq!(outcome.received_e4(), money(700));
}

#[test]
fn lessMoneyThanIPaidBecomesMyExpenseInTheCategoryOfThePart() {
    let outcome = resolve(money(600), &owed_parts(), None).unwrap();
    assert_eq!(outcome.closed_part_ids.len(), 2);
    assert!(outcome.surplus.is_none());
    assert_eq!(outcome.shortfalls.len(), 1);
    let shortfall = &outcome.shortfalls[0];
    assert_eq!(shortfall.part_id, id(11));
    assert_eq!(shortfall.category_id, Some(StartingCategories::new().groceries));
    assert_eq!(shortfall.amount_e4, money(50));
    assert_eq!(outcome.shortfall_total_e4(), money(50));
}

#[test]
fn aPartThatGotNothingIsStillClosedAndFullyMissing() {
    let outcome = resolve(money(250), &owed_parts(), None).unwrap();
    assert_eq!(outcome.closed_part_ids, vec![id(21), id(11)]);
    assert_eq!(outcome.links.iter().map(|l| l.amount_e4).collect::<Vec<_>>(), vec![money(250), AmountE4::ZERO]);
    assert_eq!(outcome.shortfalls.iter().map(|s| s.amount_e4).collect::<Vec<_>>(), vec![money(400)]);
}

#[test]
fn theShortfallIsSpendingOfMineOnceItIsRecorded() {
    let outcome = resolve(money(600), &owed_parts(), None).unwrap();
    let shortfall = &outcome.shortfalls[0];
    let recorded = entry_with(
        id(8),
        EntrySpec { on: "2026-03-20", ..Default::default() },
        vec![part(id(81), shortfall.amount_e4, shortfall.category_id)],
    );
    let debts = HashMap::new();
    assert_eq!(MyExpensesRule::total(std::slice::from_ref(&recorded), &debts), money(50));
    assert_eq!(
        MyExpensesRule::by_category(&[recorded], &debts).by_category.get(&StartingCategories::new().groceries),
        Some(&money(50))
    );
}

#[test]
fn theDistributionCanBeCorrectedByHand() {
    let by_hand = [share(11, 400), share(21, 100)];
    let outcome = resolve(money(500), &owed_parts(), Some(&by_hand)).unwrap();
    assert_eq!(outcome.allocations.iter().map(|a| a.part_id).collect::<Vec<_>>(), vec![id(21), id(11)]);
    assert_eq!(outcome.allocations.iter().map(|a| a.amount_e4).collect::<Vec<_>>(), vec![money(100), money(400)]);
    assert_eq!(outcome.shortfalls.iter().map(|s| s.part_id).collect::<Vec<_>>(), vec![id(21)]);
    assert_eq!(outcome.shortfalls.iter().map(|s| s.amount_e4).collect::<Vec<_>>(), vec![money(150)]);
    assert!(outcome.surplus.is_none());
}

#[test]
fn aHandMadeDistributionThatLeavesMoneyOverStillProducesASurplus() {
    let outcome = resolve(money(300), &owed_parts(), Some(&[share(21, 250)])).unwrap();
    assert_eq!(outcome.surplus_e4(), money(50));
    assert_eq!(outcome.shortfalls.iter().map(|s| s.part_id).collect::<Vec<_>>(), vec![id(11)]);
}

#[test]
fn aPartCannotBeGivenMoreThanIPaidForIt() {
    assert_eq!(
        resolve(money(650), &owed_parts(), Some(&[share(21, 300)])).err(),
        Some(ReimbursementError::AllocationExceedsPart(id(21)))
    );
}

#[test]
fn theDistributionCannotBeLargerThanTheMoneyReturned() {
    assert_eq!(
        resolve(money(500), &owed_parts(), Some(&[share(21, 250), share(11, 400)])).err(),
        Some(ReimbursementError::AllocationExceedsAmount)
    );
}

#[test]
fn theDistributionCannotNameAPartThatWasNotSelected() {
    assert_eq!(
        resolve(money(650), &owed_parts(), Some(&[share(77, 10)])).err(),
        Some(ReimbursementError::UnknownPart(id(77)))
    );
}

#[test]
fn negativeSharesAndAmountsAreRefused() {
    assert_eq!(
        resolve(money(650), &owed_parts(), Some(&[share(21, -10)])).err(),
        Some(ReimbursementError::NegativeAllocation(id(21)))
    );
    assert_eq!(resolve(money(-1), &owed_parts(), None).err(), Some(ReimbursementError::NegativeAmount));
}

#[test]
fn aReimbursementHasToCloseSomething() {
    assert_eq!(resolve(money(650), &[], None).err(), Some(ReimbursementError::NoPartsSelected));
}

#[test]
fn theSamePartCannotBeSelectedTwice() {
    let mut twice = owed_parts();
    twice.push(owed_parts()[0].clone());
    assert_eq!(resolve(money(650), &twice, None).err(), Some(ReimbursementError::DuplicatePart(id(21))));
}

#[test]
fn aClosedPartIsNoLongerMySpendingAndLeavesTheOwedList() {
    let outcome = resolve(money(650), &owed_parts(), None).unwrap();
    let closed: HashSet<Uuid> = outcome.closed_part_ids.iter().copied().collect();
    let mut march = march();
    for part in march.parts.iter_mut() {
        if closed.contains(&part.id) {
            part.reimbursement_status = Some(ReimbursementStatus::Returned);
        }
    }
    assert_eq!(MyExpensesRule::total(std::slice::from_ref(&march), &HashMap::new()), AmountE4::ZERO);
    assert!(MyExpensesRule::owed_to_me(&[march], &[]).is_empty());
}

fn dollar_part(provisional: bool) -> OwedPart {
    let mut dinner = owed_entry(3, "2026-03-12", 31, 50, StartingCategories::new().groceries);
    dinner.transaction.currency = CurrencyCode::usd();
    dinner.transaction.rate_provisional = provisional;
    dinner.transaction.amount_rub_e4 = money(4750);
    dinner.parts[0].amount_rub_e4 = money(4750);
    MyExpensesRule::owed_to_me(&[dinner], &[])[0].clone()
}

#[test]
fn anOwedPartRemembersItsCurrencyAndWhetherItsRateIsFinal() {
    let owed = dollar_part(true);
    assert_eq!(owed.currency, CurrencyCode::usd());
    assert_eq!(owed.amount_e4, money(50));
    assert_eq!(owed.amount_rub_e4, money(4750));
    assert!(owed.rate_provisional);
}

#[test]
fn aForeignPartIsClosedInRubles() {
    let rubles = dollar_part(false).in_rubles();
    assert_eq!(rubles.currency, CurrencyCode::rub());
    assert_eq!(rubles.amount_e4, money(4750));
    assert_eq!(rubles.amount_rub_e4, money(4750));
    let outcome = resolve(money(4750), &[rubles], None).unwrap();
    assert_eq!(outcome.links.iter().map(|l| l.amount_e4).collect::<Vec<_>>(), vec![money(4750)]);
    assert!(outcome.surplus.is_none());
    assert!(outcome.shortfalls.is_empty());
}

#[test]
fn aPartWhoseRateIsStillProvisionalCannotBeClosed() {
    let mut parts = owed_parts();
    parts.push(dollar_part(true).in_rubles());
    assert_eq!(resolve(money(4750), &parts, None).err(), Some(ReimbursementError::ProvisionalRate(id(31))));
}
