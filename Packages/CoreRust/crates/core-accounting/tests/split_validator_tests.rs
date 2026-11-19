//! Port of CoreAccountingTests/SplitValidatorTests.swift: splitting one operation into parts.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::category_tree::CategoryTree;
use core_accounting::split_validator::{SplitProblem, SplitValidator};
use core_kit::AmountE4;
use core_kit::model::{PartDraft, TransactionDraft};

fn draft(parts: Vec<PartDraft>, amount: AmountE4) -> TransactionDraft {
    TransactionDraft { amount, parts, ..Default::default() }
}

#[test]
fn aBalancedSplitCanBeSaved() {
    let c = StartingCategories::new();
    let split = draft(
        vec![draft_part(id(11), money(600), Some(c.groceries)), draft_part(id(12), money(400), Some(c.groceries))],
        money(1000),
    );
    let validation = SplitValidator::validate(&split, &c.tree);
    assert!(validation.is_balanced());
    assert!(validation.can_save());
    assert!(validation.unallocated.is_zero());
}

#[test]
fn theRemainderIsVisibleAndBlocksSaving() {
    let c = StartingCategories::new();
    let split = draft(vec![draft_part(id(11), money(600), Some(c.groceries))], money(1000));
    let validation = SplitValidator::validate(&split, &c.tree);
    assert_eq!(validation.unallocated, money(400));
    assert!(!validation.is_balanced());
    assert!(!validation.can_save());
    assert!(validation.problems.contains(&SplitProblem::Unbalanced));
}

#[test]
fn partsThatClaimMoreThanTheTotalShowANegativeRemainder() {
    let c = StartingCategories::new();
    let split = draft(
        vec![draft_part(id(11), money(600), Some(c.groceries)), draft_part(id(12), money(600), Some(c.groceries))],
        money(1000),
    );
    let validation = SplitValidator::validate(&split, &c.tree);
    assert_eq!(validation.unallocated, money(-200));
    assert!(!validation.can_save());
}

#[test]
fn anOperationNeedsAtLeastOnePart() {
    let validation = SplitValidator::validate(&draft(vec![], money(1000)), &CategoryTree::new(&[]));
    assert!(validation.problems.contains(&SplitProblem::NoParts));
    assert!(!validation.can_save());
}

#[test]
fn equalSharesNeverLoseAUnit() {
    let shares = SplitValidator::equal_shares(m("1000.01"), 3);
    assert_eq!(shares.len(), 3);
    assert_eq!(AmountE4::sum(shares.iter().copied()), m("1000.01"));
    assert_eq!(shares[0] - shares[2], AmountE4::new(1));

    let ten = SplitValidator::equal_shares(money(10), 3);
    assert_eq!(AmountE4::sum(ten.iter().copied()), money(10));
    assert!(SplitValidator::equal_shares(money(10), 0).is_empty());
}

#[test]
fn splittingEquallyRewritesTheAmountsAndKeepsTheRest() {
    let c = StartingCategories::new();
    let split = draft(vec![draft_part(id(11), money(1000), Some(c.groceries))], m("100.03"));
    let even = SplitValidator::split_equally(&split, 3);
    assert_eq!(even.parts.len(), 3);
    assert!(even.is_balanced());
    assert_eq!(even.parts[0].category_id, Some(c.groceries));
    assert_eq!(AmountE4::sum(even.parts.iter().map(|p| p.amount)), m("100.03"));
    assert!(!SplitValidator::validate(&even, &c.tree).can_save());
}

#[test]
fn aPartPaidForSomebodyElseNeedsThePerson() {
    let c = StartingCategories::new();
    let part = |debtor| PartDraft {
        id: id(11),
        category_id: Some(c.groceries),
        amount: money(1000),
        reimbursable: true,
        debtor_person_id: debtor,
        ..Default::default()
    };
    let split = draft(vec![part(None)], money(1000));
    let validation = SplitValidator::validate(&split, &c.tree);
    assert!(validation.problems.contains(&SplitProblem::DebtorMissing(id(11))));

    let named = draft(vec![part(Some(id(50)))], money(1000));
    assert!(SplitValidator::validate(&named, &c.tree).can_save());
}

#[test]
fn aContributionToAGoalNeedsTheGoal() {
    let c = StartingCategories::new();
    let split = draft(vec![draft_part(id(11), money(1000), Some(c.goals_trip))], money(1000));
    let validation = SplitValidator::validate(&split, &c.tree);
    assert!(validation.problems.contains(&SplitProblem::GoalMissing(id(11))));

    let named = draft(
        vec![PartDraft { goal_id: Some(id(70)), ..draft_part(id(11), money(1000), Some(c.goals_trip)) }],
        money(1000),
    );
    assert!(SplitValidator::validate(&named, &c.tree).can_save());
}

#[test]
fn aGoalOutsideTheGoalsCategoryIsRefused() {
    let c = StartingCategories::new();
    let split = draft(
        vec![PartDraft { goal_id: Some(id(70)), ..draft_part(id(11), money(1000), Some(c.groceries)) }],
        money(1000),
    );
    let validation = SplitValidator::validate(&split, &c.tree);
    assert!(validation.problems.contains(&SplitProblem::GoalCategoryMismatch(id(11))));
}

#[test]
fn emptyAndUncategorizedPartsAreRefused() {
    let c = StartingCategories::new();
    let split = draft(
        vec![draft_part(id(11), AmountE4::ZERO, Some(c.groceries)), draft_part(id(12), money(1000), None)],
        money(1000),
    );
    let validation = SplitValidator::validate(&split, &c.tree);
    assert!(validation.problems.contains(&SplitProblem::EmptyPart(id(11))));
    assert!(validation.problems.contains(&SplitProblem::CategoryMissing(id(12))));
}

#[test]
fn checkThrowsTheFirstProblem() {
    let c = StartingCategories::new();
    let split = draft(vec![draft_part(id(11), money(600), Some(c.groceries))], money(1000));
    assert_eq!(SplitValidator::check(&split, &c.tree), Err(SplitProblem::Unbalanced));
    let good = draft(vec![draft_part(id(11), money(1000), Some(c.groceries))], money(1000));
    assert_eq!(SplitValidator::check(&good, &c.tree), Ok(()));
}

#[test]
fn theGoalRulesAreSkippedWithoutACategoryList() {
    let c = StartingCategories::new();
    let split = draft(vec![draft_part(id(11), money(1000), Some(c.goals_trip))], money(1000));
    assert!(SplitValidator::validate(&split, &CategoryTree::new(&[])).can_save());
}
