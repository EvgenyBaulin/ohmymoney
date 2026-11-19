//! Port of CoreAccountingTests/CashbackRulesTests.swift: editing cashback rules.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::cashback::CashbackFixture;
use common::*;
use core_accounting::cards::cashback::CashbackHolder;
use core_accounting::cards::cashback_rules::{CashbackRuleIssue, CashbackRules};
use core_accounting::category_tree::CategoryTree;
use core_kit::model::{CashbackPercent, CashbackRule, Category, CategoryKind};
use core_kit::{MonthKey, Uuid};

fn rule_with(
    f: &CashbackFixture,
    number: u64,
    card: Option<Uuid>,
    category: Option<Uuid>,
    month: Option<MonthKey>,
    e4: i64,
) -> CashbackRule {
    CashbackRule {
        id: id(number),
        account_id: f.t_bank,
        card_id: Some(card.unwrap_or(f.black)),
        category_id: category,
        month,
        percent: CashbackPercent::from_e4(e4).unwrap(),
        ..Default::default()
    }
}

fn rule(f: &CashbackFixture, number: u64, category: Uuid, e4: i64) -> CashbackRule {
    rule_with(f, number, None, Some(category), None, e4)
}

fn none() -> HashSet<Uuid> {
    HashSet::new()
}

fn fixture_categories(f: &CashbackFixture, ids: &[Uuid]) -> Vec<Category> {
    ids.iter().filter_map(|i| f.tree.category(Some(*i)).cloned()).collect()
}

#[test]
fn rememberReusesTheIdOfTheSameKey() {
    let f = CashbackFixture::new();
    let kept = rule_with(&f, 1, None, Some(f.pharmacy), Some(f.september), 50_000);
    let typed = rule_with(&f, 2, None, Some(f.pharmacy), Some(f.september), 70_000);
    let written = CashbackRules::upserting(&typed, std::slice::from_ref(&kept));
    assert!(written.id == id(1) && written.percent.e4() == 70_000);
    let other = rule(&f, 3, f.pharmacy, 70_000);
    assert_eq!(CashbackRules::upserting(&other, &[kept]).id, id(3));
}

#[test]
fn aSwapOfTwoRowsSaves() {
    let f = CashbackFixture::new();
    let old = [rule(&f, 1, f.cafes, 50_000), rule(&f, 2, f.home, 30_000)];
    let swapped = [rule(&f, 1, f.home, 30_000), rule(&f, 2, f.cafes, 50_000)];
    let (upserts, deletions) = CashbackRules::diff(&old, &swapped);
    assert!(upserts.is_empty() && deletions.is_empty());
    let changed = [rule(&f, 1, f.home, 40_000), rule(&f, 2, f.cafes, 60_000)];
    let (upserts, deletions) = CashbackRules::diff(&old, &changed);
    assert!(deletions.is_empty());
    let seen: HashSet<(Uuid, Option<Uuid>, i64)> =
        upserts.iter().map(|r| (r.id, r.category_id, r.percent.e4())).collect();
    assert_eq!(seen, HashSet::from([(id(1), Some(f.cafes), 60000), (id(2), Some(f.home), 40000)]));
}

#[test]
fn removingAndReaddingAKeyReusesItsId() {
    let f = CashbackFixture::new();
    let old = [rule(&f, 1, f.cafes, 50_000)];
    let (upserts, deletions) = CashbackRules::diff(&old, &[rule(&f, 9, f.cafes, 70_000)]);
    assert!(deletions.is_empty());
    assert!(upserts.iter().map(|r| r.id).collect::<Vec<_>>() == vec![id(1)] && upserts[0].percent.e4() == 70_000);
}

#[test]
fn aRowMovedToANewCategoryGetsARowOfItsOwn() {
    let f = CashbackFixture::new();
    let old = [rule(&f, 1, f.cafes, 50_000)];
    let (upserts, deletions) = CashbackRules::diff(&old, &[rule(&f, 1, f.home, 50_000)]);
    assert_eq!(deletions, vec![id(1)]);
    assert_eq!(upserts.len(), 1);
    assert_eq!(upserts[0].category_id, Some(f.home));
    assert_eq!(upserts[0].percent.e4(), 50_000);
    assert!(upserts.iter().all(|r| !deletions.contains(&r.id)));
    let before = [rule(&f, 1, f.cafes, 50_000), rule(&f, 2, f.home, 30_000)];
    let (upserts, deletions) =
        CashbackRules::diff(&before, &[rule(&f, 1, f.home, 50_000), rule(&f, 2, f.cinema, 30_000)]);
    assert_eq!(deletions, vec![id(1)]);
    assert_eq!(upserts.iter().map(|r| r.id).collect::<HashSet<_>>().len(), upserts.len());
    assert!(upserts.iter().all(|r| !deletions.contains(&r.id)));
    assert_eq!(upserts.iter().find(|r| r.category_id == Some(f.home)).map(|r| r.id), Some(id(2)));
    let seen: HashSet<(Option<Uuid>, i64)> = upserts.iter().map(|r| (r.category_id, r.percent.e4())).collect();
    assert_eq!(seen, HashSet::from([(Some(f.home), 50000), (Some(f.cinema), 30000)]));
}

#[test]
fn aKeyGoneIsDeletedAndANewKeyIsAdded() {
    let f = CashbackFixture::new();
    let old = [rule(&f, 1, f.cafes, 50_000), rule(&f, 2, f.home, 10_000)];
    let (upserts, deletions) =
        CashbackRules::diff(&old, &[rule(&f, 1, f.cafes, 50_000), rule_with(&f, 3, None, None, None, 10_000)]);
    assert_eq!(deletions, vec![id(2)]);
    assert_eq!(upserts.iter().map(|r| r.id).collect::<Vec<_>>(), vec![id(3)]);
}

#[test]
fn diffRefusesDuplicates() {
    let f = CashbackFixture::new();
    let twice = [rule(&f, 1, f.cafes, 50_000), rule(&f, 2, f.cafes, 70_000)];
    assert_eq!(CashbackRules::issues(&twice, &f.tree, &none()), vec![CashbackRuleIssue::Duplicate(twice[0].key())]);
}

#[test]
fn diffRefusesIncomeAndGoalCategories() {
    let f = CashbackFixture::new();
    let reconcile = id(250);
    let mut categories = vec![category(reconcile, None, CategoryKind::Expense, "Count", None, None)];
    categories.extend(fixture_categories(&f, &[f.salary, f.goal_trip, f.loans, f.goals]));
    let tree = CategoryTree::new(&categories);
    let rules = [
        rule(&f, 1, f.salary, 10_000),
        rule(&f, 2, f.goal_trip, 10_000),
        rule(&f, 3, reconcile, 10_000),
        rule(&f, 4, f.loans, 0),
    ];
    assert_eq!(
        CashbackRules::issues(&rules, &tree, &HashSet::from([reconcile])),
        vec![
            CashbackRuleIssue::CategoryNotExpense(f.salary),
            CashbackRuleIssue::CategoryIsGoal(f.goal_trip),
            CashbackRuleIssue::CategoryIsReconciliation(reconcile),
            CashbackRuleIssue::CategoryIsLoan(f.loans),
        ]
    );
}

#[test]
fn anAccountRuleWithCardsIsFine() {
    let f = CashbackFixture::new();
    let own =
        CashbackRule { account_id: f.t_bank, percent: CashbackPercent::from_e4(10_000).unwrap(), ..Default::default() };
    assert!(CashbackRules::issues(&[own], &f.tree, &none()).is_empty());
    let cash =
        CashbackRule { account_id: f.cash, percent: CashbackPercent::from_e4(10_000).unwrap(), ..Default::default() };
    assert!(CashbackRules::issues(&[cash], &f.tree, &none()).is_empty());
}

#[test]
fn aRuleOnLoansIsRefused() {
    let f = CashbackFixture::new();
    let sub = id(260);
    let mut categories = vec![category(sub, Some(f.loans), CategoryKind::Expense, "Mortgage", None, None)];
    categories.extend(fixture_categories(&f, &[f.loans]));
    let tree = CategoryTree::new(&categories);
    let rules = [rule(&f, 1, f.loans, 0), rule(&f, 2, sub, 10_000)];
    assert_eq!(
        CashbackRules::issues(&rules, &tree, &none()),
        vec![CashbackRuleIssue::CategoryIsLoan(f.loans), CashbackRuleIssue::CategoryIsLoan(sub)]
    );
}

#[test]
fn copyLastMonthSkipsExistingKeys() {
    let f = CashbackFixture::new();
    let august = MonthKey::new(2026, 8);
    let rules = [
        rule_with(&f, 1, None, Some(f.cafes), Some(august), 100_000),
        rule_with(&f, 2, None, Some(f.home), Some(august), 30_000),
        rule_with(&f, 3, None, Some(f.home), Some(f.september), 50_000),
        rule_with(&f, 4, Some(f.virtual_card), Some(f.cinema), Some(august), 30_000),
    ];
    let copies = CashbackRules::copied(august, f.september, CashbackHolder::Card(f.black), &rules);
    assert_eq!(copies.len(), 1);
    assert!(copies[0].category_id == Some(f.cafes) && copies[0].month == Some(f.september));
    assert!(copies[0].percent.e4() == 100_000 && copies[0].id != id(1));
}

#[test]
fn theCategoriesARuleMayName() {
    let f = CashbackFixture::new();
    let reconcile = id(250);
    let mut categories =
        vec![Category { sort: 9, ..category(reconcile, None, CategoryKind::Expense, "Count", None, None) }];
    categories.extend(fixture_categories(&f, &[f.cafes, f.coffee, f.loans, f.goals, f.goal_trip, f.salary]));
    let tree = CategoryTree::new(&categories);
    let choices = CashbackRules::category_choices(&tree, &categories, &HashSet::from([reconcile]));
    assert_eq!(choices.iter().map(|c| c.id).collect::<Vec<_>>(), vec![f.cafes, f.coffee]);
}
