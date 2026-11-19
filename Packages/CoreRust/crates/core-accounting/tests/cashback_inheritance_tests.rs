//! Port of CoreAccountingTests/CashbackInheritanceTests.swift: a card follows the cashback rules
//! of its account.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::cashback::{CashbackFixture, Op};
use common::*;
use core_accounting::cards::cashback::{CashbackHolder, CashbackRuleBook};
use core_kit::model::{CashbackPercent, CashbackRounding, CashbackRule, PaymentCard, Precision};
use core_kit::{MonthKey, Uuid};

fn rule(f: &CashbackFixture, holder: CashbackHolder, category: Uuid, month: MonthKey) -> Option<Uuid> {
    f.book.rule(holder, Some(category), month, None).map(|r| r.id)
}

fn ids(rules: Vec<CashbackRule>) -> Vec<Uuid> {
    rules.iter().map(|r| r.id).collect()
}

#[test]
fn aCardWithoutRulesFollowsItsAccount() {
    let f = CashbackFixture::new();
    let card = CashbackHolder::Card(f.alfa_card);
    assert_eq!(rule(&f, card, f.cafes, f.september), Some(id(341)));
    assert_eq!(rule(&f, card, f.coffee, f.september), Some(id(341)));
    assert_eq!(rule(&f, card, f.supermarkets, f.september), Some(id(342)));
    assert_eq!(rule(&f, card, f.cinema, f.september), Some(id(343)));
    assert_eq!(rule(&f, CashbackHolder::Account(f.alfa), f.cafes, f.october), Some(id(341)));
}

#[test]
fn aCardsOwnRuleBeatsTheAccountsOfTheSameKey() {
    let f = CashbackFixture::new();
    let card = CashbackHolder::Card(f.alfa_virtual);
    assert_eq!(rule(&f, card, f.cafes, f.september), Some(id(344)));
    assert_eq!(rule(&f, card, f.coffee, f.october), Some(id(344)));
}

#[test]
fn aCardsRuleDoesNotHideTheAccountsOthers() {
    let f = CashbackFixture::new();
    let card = CashbackHolder::Card(f.alfa_virtual);
    assert_eq!(rule(&f, card, f.supermarkets, f.september), Some(id(342)));
    assert_eq!(rule(&f, card, f.cinema, f.october), Some(id(343)));
}

#[test]
fn aNamedAccountRuleBeatsTheCardsEverythingElse() {
    let f = CashbackFixture::new();
    let only = [
        CashbackRule {
            id: id(1),
            account_id: f.alfa,
            category_id: Some(f.cafes),
            percent: CashbackPercent::from_e4(50_000).unwrap(),
            ..Default::default()
        },
        CashbackRule {
            id: id(2),
            account_id: f.alfa,
            card_id: Some(f.alfa_card),
            percent: CashbackPercent::from_e4(10_000).unwrap(),
            ..Default::default()
        },
    ];
    let book = CashbackRuleBook::new(&only, f.tree.clone(), &f.cards, &[], &[]);
    let card = CashbackHolder::Card(f.alfa_card);
    assert_eq!(book.rule(card, Some(f.coffee), f.september, None).map(|r| r.id), Some(id(1)));
    assert_eq!(book.rule(card, Some(f.cinema), f.september, None).map(|r| r.id), Some(id(2)));
}

#[test]
fn aCardOfNoKnownAccountHasOnlyItsOwn() {
    let f = CashbackFixture::new();
    let book = CashbackRuleBook::new(&f.rules, f.tree.clone(), &[], &[], &[]);
    assert!(book.rule(CashbackHolder::Card(f.alfa_card), Some(f.cafes), f.september, None).is_none());
    assert_eq!(
        book.rule(CashbackHolder::Card(f.alfa_virtual), Some(f.cafes), f.september, None).map(|r| r.id),
        Some(id(344))
    );
}

#[test]
fn theEffectiveRulesOfACardAreItsOwnAndTheAccountsOthers() {
    let f = CashbackFixture::new();
    assert_eq!(ids(f.book.effective_rules(CashbackHolder::Card(f.alfa_virtual))), vec![id(344), id(342), id(343)]);
    assert_eq!(ids(f.book.effective_rules(CashbackHolder::Card(f.alfa_card))), vec![id(341), id(342), id(343)]);
    assert_eq!(ids(f.book.effective_rules(CashbackHolder::Account(f.alfa))), vec![id(341), id(342), id(343)]);
    assert_eq!(ids(f.book.rules(CashbackHolder::Card(f.alfa_virtual))), vec![id(344)]);
}

#[test]
fn theBookKnowsTheAccountsAboveTheCardsAndHowTheyRound() {
    let f = CashbackFixture::new();
    assert_eq!(f.book.account(CashbackHolder::Card(f.alfa_virtual)), Some(f.alfa));
    assert_eq!(f.book.account(CashbackHolder::Account(f.cash)), Some(f.cash));
    assert_eq!(f.book.rounding(Some(CashbackHolder::Card(f.alfa_card))), CashbackRounding::standard());
    assert_eq!(
        f.book.rounding(Some(CashbackHolder::Card(f.black))),
        CashbackRounding { precision: Precision::Cents, ..CashbackRounding::standard() }
    );
    assert_eq!(f.book.rounding(None), CashbackRounding::standard());
}

#[test]
fn aSecondCardDoesNotZeroThePast() {
    let f = CashbackFixture::new();
    let bread = f.operation("09-12", &[(Some(f.home), money(1000))], Some(f.sber), Op::default());
    let before = f.expected(&bread).unwrap();
    assert_eq!(before.money.amount, money(5));
    let another = PaymentCard { id: id(22), account_id: f.sber, name: "Sber Mir".into(), ..Default::default() };
    let mut cards = f.cards.clone();
    cards.push(another);
    let with_two_cards = CashbackRuleBook::new(&f.rules, f.tree.clone(), &cards, &f.accounts, &[]);
    let after = f.expected_with(&bread, &HashMap::new(), Some(&with_two_cards)).unwrap();
    assert_eq!(after.money.amount, before.money.amount);
    assert_eq!(after.holder, Some(CashbackHolder::Account(f.sber)));
    let mut archived = f.cards.clone();
    archived[2].archived = true;
    let without_card = CashbackRuleBook::new(&f.rules, f.tree.clone(), &archived, &f.accounts, &[]);
    assert_eq!(f.expected_with(&bread, &HashMap::new(), Some(&without_card)).unwrap().money.amount, money(5));
}
