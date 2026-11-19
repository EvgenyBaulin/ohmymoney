//! Port of CoreAccountingTests/CashbackRuleBookTests.swift: the order cashback rules are chosen in.
#![allow(non_snake_case)]

mod common;

use common::cashback::CashbackFixture;
use common::*;
use core_accounting::cards::cashback::{CashbackHolder, CashbackRuleBook};
use core_kit::model::CashbackPercent;
use core_kit::{MonthKey, Uuid};

fn rule(f: &CashbackFixture, holder: CashbackHolder, category: Option<Uuid>, month: MonthKey) -> Option<Uuid> {
    f.book.rule(holder, category, month, None).map(|r| r.id)
}

#[test]
fn monthCategoryBeatsAlwaysSubcategory() {
    let f = CashbackFixture::new();
    assert_eq!(rule(&f, CashbackHolder::Card(f.black), Some(f.coffee), f.september), Some(id(303)));
    assert_eq!(rule(&f, CashbackHolder::Card(f.black), Some(f.supermarkets), f.september), Some(id(304)));
}

#[test]
fn alwaysSubcategoryInOtherMonth() {
    let f = CashbackFixture::new();
    assert_eq!(rule(&f, CashbackHolder::Card(f.black), Some(f.coffee), f.october), Some(id(302)));
    assert_eq!(rule(&f, CashbackHolder::Card(f.black), Some(f.cafes), f.october), Some(id(301)));
}

#[test]
fn namedAlwaysBeatsMonthEverythingElse() {
    let f = CashbackFixture::new();
    assert_eq!(rule(&f, CashbackHolder::Card(f.virtual_card), Some(f.pharmacy), f.september), Some(id(311)));
}

#[test]
fn monthEverythingElseBeatsAlwaysEverythingElse() {
    let f = CashbackFixture::new();
    assert_eq!(rule(&f, CashbackHolder::Card(f.virtual_card), Some(f.cinema), f.september), Some(id(312)));
    assert_eq!(rule(&f, CashbackHolder::Card(f.virtual_card), Some(f.cinema), f.october), Some(id(313)));
}

#[test]
fn zeroPercentRuleExcludes() {
    let f = CashbackFixture::new();
    let found = f.book.rule(CashbackHolder::Card(f.black), Some(f.loans), f.september, None).unwrap();
    assert!(found.id == id(305) && found.percent == CashbackPercent::ZERO);
}

#[test]
fn uncategorizedTakesEverythingElse() {
    let f = CashbackFixture::new();
    assert_eq!(rule(&f, CashbackHolder::Card(f.virtual_card), None, f.september), Some(id(312)));
    assert_eq!(rule(&f, CashbackHolder::Card(f.black), None, f.september), Some(id(306)));
    assert_eq!(rule(&f, CashbackHolder::Card(f.black), Some(f.pharmacy), f.september), Some(id(306)));
}

#[test]
fn otherMonthRulesDoNotApply() {
    let f = CashbackFixture::new();
    assert_eq!(rule(&f, CashbackHolder::Card(f.black), Some(f.supermarkets), f.october), Some(id(306)));
    assert_eq!(rule(&f, CashbackHolder::Card(f.kaspi_card), Some(f.cafes), f.september), Some(id(331)));
    assert_eq!(rule(&f, CashbackHolder::Account(f.cash), Some(f.cafes), f.september), None);
    assert_eq!(rule(&f, CashbackHolder::Account(f.t_bank), Some(f.cafes), f.september), None);
}

#[test]
fn theRulesOfAHolderAreItsOwn() {
    let f = CashbackFixture::new();
    let ids: Vec<Uuid> = f.book.rules(CashbackHolder::Card(f.virtual_card)).iter().map(|r| r.id).collect();
    assert_eq!(ids, vec![id(311), id(312), id(313)]);
    assert!(f.book.rules(CashbackHolder::Account(f.cash)).is_empty());
    assert!(!f.book.is_empty());
    assert!(CashbackRuleBook::new(&[], f.tree.clone(), &[], &[], &[]).is_empty());
}
