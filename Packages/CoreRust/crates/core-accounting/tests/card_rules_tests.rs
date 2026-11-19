//! Port of CoreAccountingTests/CardRulesTests.swift: the rules of the cards of an account — the
//! card a new account starts with, the names a card may take, how a picker's choice and a change
//! of account treat a card — and the main card of an account.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::cards::card_merge::CardMerge;
use core_accounting::cards::card_rules::{CardIssue, CardNameOwner, CardRules, FirstPurchasePayment};
use core_kit::Uuid;
use core_kit::model::{PaymentCard, PaymentMethod, PaymentMethodKind};

fn account(number: u64, name: &str, kind: PaymentMethodKind, aliases: &[&str]) -> PaymentMethod {
    PaymentMethod {
        id: id(number),
        name: name.into(),
        kind,
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        ..Default::default()
    }
}
fn t_bank() -> PaymentMethod {
    account(1, "T-Bank", PaymentMethodKind::Card, &[])
}
fn sber() -> PaymentMethod {
    account(2, "Sber", PaymentMethodKind::Card, &["sberbank"])
}
fn cash() -> PaymentMethod {
    account(3, "Cash", PaymentMethodKind::Cash, &[])
}
fn card(number: u64, account: u64, name: &str, aliases: &[&str]) -> PaymentCard {
    PaymentCard {
        id: id(number),
        account_id: id(account),
        name: name.into(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        ..Default::default()
    }
}
fn black() -> PaymentCard {
    card(11, 1, "Black", &[])
}
fn virtual_card() -> PaymentCard {
    card(12, 1, "Virtual", &["virt"])
}
fn sber_card() -> PaymentCard {
    card(21, 2, "Sber", &[])
}
fn accounts() -> Vec<PaymentMethod> {
    vec![t_bank(), sber(), cash()]
}
fn cards() -> Vec<PaymentCard> {
    vec![black(), virtual_card(), sber_card()]
}
fn validate(
    card: &PaymentCard,
    previous: Option<&PaymentCard>,
    cards: &[PaymentCard],
    accounts: &[PaymentMethod],
) -> Vec<CardIssue> {
    CardRules::validate(card, previous, cards, accounts)
}

#[test]
fn newCardAndAccountKindsGetACardNamedLikeThem() {
    let card = CardRules::starting_card(&t_bank(), None, Uuid::new_v4()).unwrap();
    assert!(card.account_id == t_bank().id && card.name == "T-Bank" && !card.archived);
    let deposit = account(4, " Deposit ", PaymentMethodKind::Account, &[]);
    assert_eq!(CardRules::starting_card(&deposit, None, Uuid::new_v4()).map(|c| c.name), Some("Deposit".to_string()));
    assert!(CardRules::starting_card(&cash(), None, Uuid::new_v4()).is_none());
    let wallet = PaymentMethod { name: "Wallet".into(), kind: PaymentMethodKind::Other, ..Default::default() };
    assert!(CardRules::starting_card(&wallet, None, Uuid::new_v4()).is_none());
    let blank = PaymentMethod { name: "  ".into(), kind: PaymentMethodKind::Card, ..Default::default() };
    assert!(CardRules::starting_card(&blank, None, Uuid::new_v4()).is_none());
}

#[test]
fn cardMayRepeatItsOwnAccountName() {
    let c = card(30, 2, "sber", &[]);
    assert!(validate(&c, None, &[], &accounts()).is_empty());
    let alias = card(30, 2, "Visa", &["Sberbank"]);
    assert!(validate(&alias, None, &[], &accounts()).is_empty());
}

#[test]
fn cardNameOfAnotherAccountIsRefused() {
    let c = card(30, 1, " cash ", &[]);
    assert_eq!(validate(&c, None, &cards(), &accounts()), vec![CardIssue::NameTaken(CardNameOwner::Account(id(3)))]);
    let alias = card(30, 1, "Gold", &["SBERBANK"]);
    assert_eq!(
        validate(&alias, None, &cards(), &accounts()),
        vec![CardIssue::OtherNameTaken("SBERBANK".into(), CardNameOwner::Account(id(2)))]
    );
}

#[test]
fn cardNameOfAnotherLiveCardIsRefused() {
    let same = card(30, 1, "black", &[]);
    assert_eq!(validate(&same, None, &cards(), &accounts()), vec![CardIssue::NameTaken(CardNameOwner::Card(id(11)))]);
    let elsewhere = card(30, 2, "VIRT", &[]);
    assert_eq!(
        validate(&elsewhere, None, &cards(), &accounts()),
        vec![CardIssue::NameTaken(CardNameOwner::Card(id(12)))]
    );
    // Saving a card over itself is no clash.
    assert!(validate(&black(), Some(&black()), &cards(), &accounts()).is_empty());
}

#[test]
fn archivedCardNameMayBeReused() {
    let old = PaymentCard { archived: true, ..black() };
    let c = card(30, 1, "Black", &[]);
    assert!(validate(&c, None, std::slice::from_ref(&old), &accounts()).is_empty());
    // Bringing the old card back is refused while the new one holds the name.
    let restored = PaymentCard { archived: false, ..old.clone() };
    assert_eq!(
        validate(&restored, Some(&old), &[old.clone(), c], &accounts()),
        vec![CardIssue::NameTaken(CardNameOwner::Card(id(30)))]
    );
}

#[test]
fn anEmptyNameAndAnArchivedAccountAreRefused() {
    let empty = card(30, 1, "  ", &[]);
    assert_eq!(validate(&empty, None, &[], &accounts()), vec![CardIssue::EmptyName]);
    let archived = PaymentMethod { archived: true, ..t_bank() };
    let c = card(30, 1, "Gold", &[]);
    assert_eq!(validate(&c, None, &[], &[archived]), vec![CardIssue::AccountArchived]);
}

#[test]
fn accountNameOfAnotherAccountsCardIsRefused() {
    assert_eq!(CardRules::card_taking("BLACK", Some(id(2)), &cards()).map(|c| c.id), Some(id(11)));
    assert_eq!(CardRules::card_taking("virt", Some(id(2)), &cards()).map(|c| c.id), Some(id(12)));
    // An account may carry the name of its own card, and an archived card holds no name.
    assert!(CardRules::card_taking("Black", Some(id(1)), &cards()).is_none());
    let archived = PaymentCard { archived: true, ..black() };
    assert!(CardRules::card_taking("Black", Some(id(2)), &[archived]).is_none());
}

#[test]
fn displayNameJoinsAccountAndCard() {
    assert_eq!(CardRules::display_name("T-Bank", Some("Black")), "T-Bank › Black");
    assert_eq!(CardRules::display_name("T-Bank", None), "T-Bank");
}

#[test]
fn displayNameOmitsCardNamedLikeItsAccount() {
    assert_eq!(CardRules::display_name("Сбер", Some(" сбер")), "Сбер");
    assert_eq!(CardRules::display_name("Ёлка", Some("Елка")), "Ёлка");
}

#[test]
fn resolvingACardPicksItsAccount() {
    assert_eq!(CardRules::resolve(Some(id(12)), &cards()), (Some(id(1)), Some(id(12))));
    assert_eq!(CardRules::resolve(Some(id(2)), &cards()), (Some(id(2)), None));
    assert_eq!(CardRules::resolve(None, &cards()), (None, None));
}

#[test]
fn orderedListsLiveCardsByTheirOrderThenName() {
    let archived = PaymentCard { archived: true, sort: 0, ..card(13, 1, "Old", &[]) };
    let first = PaymentCard { sort: 1, ..card(14, 1, "Zeta", &[]) };
    let ordered = CardRules::ordered(&[virtual_card(), archived, black(), first, sber_card()], id(1));
    assert_eq!(ordered.iter().map(|c| c.id).collect::<Vec<_>>(), vec![id(11), id(12), id(14)]);
}

#[test]
fn placeDefaultBringsTheCardOnlyForTheSameAccount() {
    let last = Some((Some(id(1)), Some(id(12))));
    assert_eq!(CardRules::card_for_new_operation(Some(id(1)), last, &cards()), Some(id(12)));
    assert_eq!(CardRules::card_for_new_operation(Some(id(2)), last, &cards()), None);
    let archived = PaymentCard { archived: true, ..virtual_card() };
    assert_eq!(CardRules::card_for_new_operation(Some(id(1)), last, &[black(), archived]), None);
    assert_eq!(CardRules::card_for_new_operation(Some(id(1)), None, &cards()), None);
}

#[test]
fn accountChangeDropsTheCard() {
    assert_eq!(CardRules::card_after_account_change(Some(id(11)), Some(id(2)), &cards()), None);
    assert_eq!(CardRules::card_after_account_change(Some(id(11)), Some(id(1)), &cards()), Some(id(11)));
    assert_eq!(CardRules::card_after_account_change(Some(id(11)), None, &cards()), None);
    assert_eq!(CardRules::card_after_account_change(None, Some(id(1)), &cards()), None);
}

/// «Основная · основная» was drawn when the alias of the main card was the word for it.
#[test]
fn theMainMarkIsNotRepeatedWhenAnAliasSaysTheSame() {
    let parts = |aliases: &[&str], main: bool| {
        let aliases: Vec<String> = aliases.iter().map(|a| a.to_string()).collect();
        CardRules::caption_parts(&aliases, main, "основная")
    };
    assert_eq!(parts(&["Основная"], true), vec!["Основная"]);
    assert_eq!(parts(&["ОСНОВНАЯ ", "папа"], true), vec!["ОСНОВНАЯ ", "папа"]);
    assert_eq!(parts(&["Зарплатная"], true), vec!["Зарплатная", "основная"]);
    assert_eq!(parts(&[], true), vec!["основная"]);
    assert_eq!(parts(&["Основная"], false), vec!["Основная"]);
}

// MARK: the main card of an account

fn main_account() -> PaymentMethod {
    PaymentMethod { id: id(1), name: "Сбер".into(), ..Default::default() }
}

fn main_cards() -> Vec<PaymentCard> {
    vec![
        card(11, 1, "Мир", &[]),
        card(12, 1, "Visa", &[]),
        PaymentCard { archived: true, ..card(13, 1, "Старая", &[]) },
        card(21, 2, "Чужая", &[]),
    ]
}

/// The main card while it is a live card of the account; else the one live card; else none.
#[test]
fn theDefaultCard() {
    let cards = main_cards();
    let with = |main: Uuid| PaymentMethod { main_card_id: Some(main), ..main_account() };
    assert_eq!(CardRules::default_card(&with(id(12)), &cards), Some(id(12)));
    assert_eq!(CardRules::default_card(&main_account(), &cards), None);
    assert_eq!(CardRules::default_card(&with(id(13)), &cards), None);
    assert_eq!(CardRules::default_card(&with(id(21)), &cards), None);
    let single: Vec<PaymentCard> = cards.iter().filter(|c| c.id != id(12)).cloned().collect();
    assert_eq!(CardRules::default_card(&main_account(), &single), Some(id(11)));
}

/// The order: the card the line named → «со счёта» → the card of the place → the main card.
#[test]
fn theOrderOfTheChoice() {
    let cards = main_cards();
    let main = PaymentMethod { main_card_id: Some(id(12)), ..main_account() };
    let pick = |named: Option<Uuid>, without: bool, place: Option<Uuid>| {
        CardRules::operation_card(named, without, place, &main, &cards, false, FirstPurchasePayment::STANDARD)
    };
    assert_eq!(pick(Some(id(11)), true, Some(id(12))), Some(id(11)));
    assert_eq!(pick(None, true, Some(id(11))), None);
    assert_eq!(pick(None, false, Some(id(11))), Some(id(11)));
    assert_eq!(pick(None, false, None), Some(id(12)));
}

/// «Карта или счёт» of the settings of the entry speaks only for the first purchase at a place the
/// history has never seen: «Счёт» makes it without a card. Every later purchase there takes the
/// card of the last one, and a purchase with no place keeps the main card.
#[test]
fn theFirstPurchaseAtANewPlaceFollowsTheSetting() {
    let cards = main_cards();
    let main = PaymentMethod { main_card_id: Some(id(12)), ..main_account() };
    let pick = |place: Option<Uuid>, first: bool, choice: FirstPurchasePayment| {
        CardRules::operation_card(None, false, place, &main, &cards, first, choice)
    };
    assert_eq!(pick(None, true, FirstPurchasePayment::Account), None);
    assert_eq!(pick(None, true, FirstPurchasePayment::Card), Some(id(12)));
    assert_eq!(pick(None, false, FirstPurchasePayment::Account), Some(id(12)));
    assert_eq!(pick(Some(id(11)), false, FirstPurchasePayment::Account), Some(id(11)));
    // A card the line named still wins.
    assert_eq!(
        CardRules::operation_card(Some(id(11)), false, None, &main, &cards, true, FirstPurchasePayment::Account),
        Some(id(11))
    );
    assert_eq!(FirstPurchasePayment::STANDARD, FirstPurchasePayment::Card);
    assert_eq!(FirstPurchasePayment::from_raw_value("account"), Some(FirstPurchasePayment::Account));
}

/// The main card into the archive: the account loses it in the same write; merged away: the kept
/// card is main.
#[test]
fn archivingAndMergingTheMainCard() {
    let cards = main_cards();
    let main = PaymentMethod { main_card_id: Some(id(11)), ..main_account() };
    assert_eq!(CardRules::account_after_archiving(&main, id(11)).map(|a| a.main_card_id), Some(None));
    assert!(CardRules::account_after_archiving(&main, id(12)).is_none());
    let plan = CardMerge::plan(id(11), id(12), &cards, &[], std::slice::from_ref(&main)).unwrap();
    assert_eq!(CardMerge::account(&main, &plan).map(|a| a.main_card_id), Some(Some(id(12))));
    assert_eq!(CardRules::valid_main_card(&main, &cards), Some(id(11)));
    let foreign = PaymentMethod { main_card_id: Some(id(21)), ..main };
    assert_eq!(CardRules::valid_main_card(&foreign, &cards), None);
    let _: HashMap<u8, u8> = HashMap::new();
}
