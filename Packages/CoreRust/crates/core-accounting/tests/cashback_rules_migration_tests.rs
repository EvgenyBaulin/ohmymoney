//! Port of CoreAccountingTests/CashbackRulesMigrationTests.swift: the update of the cashback rules
//! to the account.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::*;
use core_accounting::cards::cashback_rules::{CashbackRulesMigration, CashbackRulesMigrationPlan};
use core_kit::Uuid;
use core_kit::model::{CashbackPercent, CashbackRule, PaymentCard};

fn account() -> Uuid {
    id(1)
}
fn other() -> Uuid {
    id(2)
}
fn cafes() -> Uuid {
    id(50)
}
fn health() -> Uuid {
    id(51)
}
fn loans() -> Uuid {
    id(52)
}
fn mortgage() -> Uuid {
    id(53)
}

fn card(number: u64, of: Uuid, archived: bool) -> PaymentCard {
    PaymentCard { id: id(number), account_id: of, name: format!("Card {number}"), archived, ..Default::default() }
}

fn rule_full(
    number: u64,
    holder: Option<Uuid>,
    of: Option<Uuid>,
    category: Option<Uuid>,
    percent: i64,
) -> CashbackRule {
    CashbackRule {
        id: id(number),
        account_id: of.unwrap_or(account()),
        card_id: holder,
        category_id: category,
        percent: CashbackPercent::from_e4(percent).unwrap(),
        ..Default::default()
    }
}

fn rule(number: u64, holder: Option<Uuid>, category: Option<Uuid>) -> CashbackRule {
    rule_full(number, holder, None, category, 50_000)
}

fn plan(rules: &[CashbackRule], cards: &[PaymentCard]) -> CashbackRulesMigrationPlan {
    CashbackRulesMigration::plan(rules, cards, &HashSet::from([loans(), mortgage()]))
}

fn set(ids: &[Uuid]) -> HashSet<Uuid> {
    ids.iter().copied().collect()
}

#[test]
fn theRulesOfTheOnlyCardGoUp() {
    let result =
        plan(&[rule(10, Some(id(21)), Some(cafes())), rule(11, Some(id(21)), None)], &[card(21, account(), false)]);
    assert_eq!(result.moved_up, vec![id(10), id(11)]);
    assert!(result.dropped.is_empty());
    assert!(!result.is_empty());
}

#[test]
fn cardsThatAgreeGiveOneCopy() {
    let result = plan(
        &[
            rule(10, Some(id(21)), Some(cafes())),
            rule(11, Some(id(21)), None),
            rule(20, Some(id(22)), None),
            rule(21, Some(id(22)), Some(cafes())),
        ],
        &[card(21, account(), false), card(22, account(), false)],
    );
    assert_eq!(result.moved_up, vec![id(10), id(11)]);
    assert_eq!(set(&result.dropped), set(&[id(20), id(21)]));
}

#[test]
fn cardsThatDifferKeepTheirs() {
    let cards = [card(21, account(), false), card(22, account(), false)];
    let result = plan(
        &[
            rule_full(10, Some(id(21)), None, Some(cafes()), 50_000),
            rule_full(20, Some(id(22)), None, Some(cafes()), 70_000),
        ],
        &cards,
    );
    assert!(result.is_empty());
    let more = plan(
        &[rule(10, Some(id(21)), Some(cafes())), rule(11, Some(id(21)), None), rule(20, Some(id(22)), None)],
        &cards,
    );
    assert!(more.is_empty());
}

#[test]
fn aCardWithoutRulesDoesNotStopTheRest() {
    let result =
        plan(&[rule(10, Some(id(21)), Some(cafes()))], &[card(21, account(), false), card(22, account(), false)]);
    assert!(result.moved_up == vec![id(10)] && result.dropped.is_empty());
}

#[test]
fn anAccountWithRulesOfItsOwnIsLeftAlone() {
    let result = plan(&[rule(10, None, Some(cafes())), rule(11, Some(id(21)), None)], &[card(21, account(), false)]);
    assert!(result.is_empty());
}

#[test]
fn anArchivedCardIsLeftAlone() {
    let result = plan(
        &[rule(10, Some(id(21)), Some(cafes())), rule(11, Some(id(23)), Some(health()))],
        &[card(21, account(), false), card(23, account(), true)],
    );
    assert!(result.moved_up == vec![id(10)] && result.dropped.is_empty());
    let only_archived = plan(&[rule(11, Some(id(23)), Some(health()))], &[card(23, account(), true)]);
    assert!(only_archived.is_empty());
}

#[test]
fn eachAccountIsItsOwnCase() {
    let result = plan(
        &[
            rule(10, Some(id(21)), Some(cafes())),
            rule_full(30, Some(id(31)), Some(other()), Some(cafes()), 20_000),
            rule_full(31, Some(id(32)), Some(other()), Some(cafes()), 30_000),
        ],
        &[card(21, account(), false), card(31, other(), false), card(32, other(), false)],
    );
    assert_eq!(result.moved_up, vec![id(10)]);
    assert!(result.dropped.is_empty());
}

#[test]
fn rulesOnLoansGo() {
    let result = plan(
        &[
            rule(10, Some(id(21)), Some(cafes())),
            rule_full(11, Some(id(21)), None, Some(loans()), 0),
            rule_full(12, Some(id(21)), None, Some(mortgage()), 0),
            rule(20, Some(id(22)), Some(cafes())),
            rule_full(21, Some(id(22)), None, Some(loans()), 0),
        ],
        &[card(21, account(), false), card(22, account(), false)],
    );
    assert_eq!(result.moved_up, vec![id(10)]);
    assert_eq!(set(&result.dropped), set(&[id(11), id(12), id(20), id(21)]));
    assert_eq!(result.dropped_on_loans, 3);
}

#[test]
fn anAccountsRuleOnLoansGoes() {
    let result = plan(&[rule_full(10, None, None, Some(loans()), 0)], &[]);
    assert!(result.dropped == vec![id(10)] && result.moved_up.is_empty() && result.dropped_on_loans == 1);
}

#[test]
fn nothingToDoIsEmpty() {
    assert!(plan(&[], &[card(21, account(), false)]).is_empty());
    assert!(plan(&[rule(10, None, Some(cafes()))], &[]).is_empty());
}
