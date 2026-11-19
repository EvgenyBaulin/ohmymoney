//! Port of CoreAccountingTests/CardMergeTests.swift: «Объединить с…» of a card: only into another
//! live card of the same account; the merged card's rules go to the kept card except where the
//! kept card already has a rule of the same month and category; the kept card takes the merged
//! card's names as other names.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::*;
use core_accounting::cards::card_merge::{CardMerge, CardMergeIssue};
use core_kit::model::{CashbackPercent, CashbackRule, PaymentCard, PaymentMethod, PaymentMethodKind};
use core_kit::{MonthKey, Uuid};

fn t_bank() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "T-Bank".into(),
        kind: PaymentMethodKind::Card,
        aliases: vec!["tinkoff".into()],
        ..Default::default()
    }
}
fn sber() -> PaymentMethod {
    PaymentMethod { id: id(2), name: "Sber".into(), kind: PaymentMethodKind::Card, ..Default::default() }
}
fn card(number: u64, account: u64, name: &str, aliases: &[&str], archived: bool) -> PaymentCard {
    PaymentCard {
        id: id(number),
        account_id: id(account),
        name: name.into(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        archived,
        ..Default::default()
    }
}
fn black() -> PaymentCard {
    card(11, 1, "Black", &["чёрная"], false)
}
fn virtual_card() -> PaymentCard {
    card(12, 1, "Virtual", &["virt"], false)
}
fn platinum() -> PaymentCard {
    card(13, 1, "Platinum", &[], false)
}
fn old() -> PaymentCard {
    card(14, 1, "Old", &[], true)
}
fn sber_card() -> PaymentCard {
    card(21, 2, "Sber", &[], false)
}
fn cafe() -> Uuid {
    id(31)
}
fn taxi() -> Uuid {
    id(32)
}
fn september() -> MonthKey {
    MonthKey { year: 2026, month: 9 }
}
fn accounts() -> Vec<PaymentMethod> {
    vec![t_bank(), sber()]
}
fn cards() -> Vec<PaymentCard> {
    vec![black(), virtual_card(), platinum(), old(), sber_card()]
}
fn percent(whole: i64) -> CashbackPercent {
    CashbackPercent::from_e4(whole * 10_000).unwrap()
}
fn rule(number: u64, card: Option<Uuid>, category: Option<Uuid>, month: Option<MonthKey>, whole: i64) -> CashbackRule {
    CashbackRule {
        id: id(100 + number),
        account_id: id(1),
        card_id: card,
        category_id: category,
        month,
        percent: percent(whole),
        ..Default::default()
    }
}

#[test]
fn aCardMergesOnlyIntoAnotherLiveCardOfItsAccount() {
    let targets = CardMerge::targets(&virtual_card(), &cards());
    assert_eq!(
        targets.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![black().id, platinum().id],
        "live cards of its account, in order"
    );
    assert!(CardMerge::offered(&virtual_card(), &cards()));
    assert!(!CardMerge::offered(&sber_card(), &cards()), "Sber has no other live card");
    assert!(!CardMerge::offered(&old(), &cards()), "an archived card is not merged");

    let issue = |source: Uuid, kept: Uuid| CardMerge::plan(source, kept, &cards(), &[], &accounts()).err();
    assert_eq!(issue(virtual_card().id, virtual_card().id), Some(CardMergeIssue::SameCard));
    assert_eq!(issue(virtual_card().id, sber_card().id), Some(CardMergeIssue::OtherAccount));
    assert_eq!(issue(virtual_card().id, old().id), Some(CardMergeIssue::Archived));
    assert_eq!(issue(old().id, black().id), Some(CardMergeIssue::Archived));
    assert_eq!(issue(id(99), black().id), Some(CardMergeIssue::NotFound));
    assert_eq!(issue(virtual_card().id, id(99)), Some(CardMergeIssue::NotFound));
    assert_eq!(issue(virtual_card().id, black().id), None);
}

/// A rule of the merged card whose month and category the kept card already has gives way to the
/// kept card's; every other rule moves to the kept card under its own id; the account's rules and
/// the rules of other cards are not touched.
#[test]
fn theKeptCardsRuleWinsAKeyBothHave() {
    let virt = Some(virtual_card().id);
    let blk = Some(black().id);
    let rules = vec![
        rule(1, virt, Some(cafe()), None, 10), // kept has cafe always → dropped
        rule(2, virt, Some(cafe()), Some(september()), 15), // kept lacks → moves
        rule(3, virt, None, None, 2),          // everything else, kept lacks → moves
        rule(4, virt, Some(taxi()), None, 5),  // kept has taxi in September only → moves
        rule(5, blk, Some(cafe()), None, 7),
        rule(6, blk, Some(taxi()), Some(september()), 4),
        rule(7, None, Some(cafe()), None, 3), // the account's own
        rule(8, Some(platinum().id), Some(cafe()), None, 1),
    ];
    let plan = CardMerge::plan(virtual_card().id, black().id, &cards(), &rules, &accounts()).unwrap();
    assert_eq!(plan.merged, virtual_card());
    assert_eq!(plan.dropped_rules.iter().map(|r| r.id).collect::<Vec<_>>(), vec![id(101)]);
    assert_eq!(plan.moved_rules.iter().map(|r| r.id).collect::<Vec<_>>(), vec![id(102), id(103), id(104)]);
    assert!(plan.moved_rules.iter().all(|r| r.card_id == Some(black().id) && r.account_id == t_bank().id));
    assert_eq!(
        plan.moved_rules.iter().map(|r| r.percent).collect::<Vec<_>>(),
        vec![percent(15), percent(2), percent(5)]
    );
    assert_eq!(plan.moved_rules.iter().map(|r| r.month).collect::<Vec<_>>(), vec![Some(september()), None, None]);

    // After the merge no two rules of one holder share a key, and the kept card holds the union.
    let mut after: Vec<CashbackRule> = rules.iter().filter(|r| r.card_id != virt).cloned().collect();
    after.extend(plan.moved_rules.iter().cloned());
    assert_eq!(after.iter().map(|r| r.key()).collect::<HashSet<_>>().len(), after.len());
    assert_eq!(after.iter().filter(|r| r.card_id == blk).count(), 5);
    assert!(after.iter().any(|r| r.id == id(105) && r.percent == percent(7)), "the kept one wins");
}

/// The kept card is known by the merged card's name and other names too — but not by a spelling it
/// already answers to, nor by its account's own names, which the entry line reads as the account.
#[test]
fn theKeptCardTakesTheMergedCardsNames() {
    let merged = card(15, 1, "Virtual", &["virt", " BLACK ", "Чёрная", "", "Tinkoff"], false);
    let plan = CardMerge::plan(merged.id, black().id, &[black(), merged.clone()], &[], &accounts()).unwrap();
    assert!(plan.kept.id == black().id && plan.kept.name == "Black");
    assert_eq!(plan.kept.aliases, vec!["чёрная".to_string(), "Virtual".to_string(), "virt".to_string()]);
    assert!(plan.kept.sort == black().sort && !plan.kept.archived);

    let named = card(16, 1, "t-bank", &[], false);
    let account = CardMerge::plan(named.id, black().id, &[black(), named.clone()], &[], &accounts()).unwrap();
    assert_eq!(account.kept.aliases, vec!["чёрная".to_string()], "the card called like its account adds no name");
}
