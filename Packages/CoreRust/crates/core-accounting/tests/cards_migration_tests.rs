//! Port of CoreAccountingTests/CardsMigrationTests.swift: the update gives every live account of
//! the kind «card» one card named like it, with an id derived from the account's.
#![allow(non_snake_case)]

use std::collections::HashSet;

use core_accounting::cards::cards_migration::{CardsMigration, CardsMigrationPlan, MigratingCardAccount};
use core_kit::Uuid;
use core_kit::model::{PaymentCard, PaymentMethodKind};

fn account(name: &str, kind: Option<PaymentMethodKind>, archived: bool) -> MigratingCardAccount {
    MigratingCardAccount { id: Uuid::new_v4(), name: name.into(), kind, archived }
}

fn card(name: &str) -> MigratingCardAccount {
    account(name, Some(PaymentMethodKind::Card), false)
}

#[test]
fn theCardIdIsTheAccountIdXorCard() {
    let account = Uuid::parse("11111111-2222-3333-4444-555555555555").unwrap();
    assert_eq!(CardsMigration::card_id(account).uuid_string(), "72706375-4143-4157-2725-273136342731");
    assert_eq!(CardsMigration::ID_MASK.to_vec(), b"cardcardcardcard".to_vec());
}

#[test]
fn theCardIdIsNeverItsAccountsAndComesBack() {
    let mut seen: HashSet<Uuid> = HashSet::new();
    for _ in 0..500 {
        let account = Uuid::new_v4();
        let card = CardsMigration::card_id(account);
        assert_ne!(card, account);
        assert_eq!(CardsMigration::card_id(card), account);
        seen.insert(card);
    }
    assert_eq!(seen.len(), 500);
}

/// The table of the rule: a card for a live account of the kind «card» only.
#[test]
fn onlyLiveCardAccountsGetACard() {
    let tbank = card("Т-Банк");
    let old_visa = account("Old Visa", Some(PaymentMethodKind::Card), true);
    let cash = account("Наличные", Some(PaymentMethodKind::Cash), false);
    let deposit = account("Вклад", Some(PaymentMethodKind::Account), false);
    let other = account("Другое", Some(PaymentMethodKind::Other), false);
    let unknown = account("Неизвестный вид", None, false);
    let blank = card("  ");
    let sber = card(" Сбер ");

    let plan = CardsMigration::plan(&[tbank.clone(), old_visa, cash, deposit, other, unknown, blank, sber.clone()]);

    assert_eq!(
        plan.cards,
        vec![
            PaymentCard {
                id: CardsMigration::card_id(tbank.id),
                account_id: tbank.id,
                name: "Т-Банк".into(),
                ..Default::default()
            },
            PaymentCard {
                id: CardsMigration::card_id(sber.id),
                account_id: sber.id,
                name: "Сбер".into(),
                ..Default::default()
            },
        ]
    );
    assert_eq!(plan.skipped, 1);
}

#[test]
fn aBlankNameIsSkippedAndCounted() {
    let plan = CardsMigration::plan(&[
        card(""),
        card("   "),
        card("\t\n"),
        card(" \u{00A0} "),
        account("   ", Some(PaymentMethodKind::Card), true),
        account("", Some(PaymentMethodKind::Cash), false),
    ]);
    assert!(plan.cards.is_empty());
    assert_eq!(plan.skipped, 4);
}

#[test]
fn theNameIsTrimmed() {
    let visa = card("\t Visa Gold \n");
    let plan = CardsMigration::plan(std::slice::from_ref(&visa));
    assert_eq!(plan.cards.iter().map(|c| c.name.clone()).collect::<Vec<_>>(), vec!["Visa Gold".to_string()]);
    assert_eq!(plan.cards[0].aliases, Vec::<String>::new());
    assert_eq!(plan.cards[0].sort, 0);
    assert!(!plan.cards[0].archived);
    assert_eq!(plan.cards[0].account_id, visa.id);
}

#[test]
fn theCardsComeInTheOrderOfTheAccounts() {
    let accounts: Vec<MigratingCardAccount> = (0..12).map(|i| card(&format!("Card {i}"))).collect();
    let plan = CardsMigration::plan(&accounts);
    assert_eq!(
        plan.cards.iter().map(|c| c.account_id).collect::<Vec<_>>(),
        accounts.iter().map(|a| a.id).collect::<Vec<_>>()
    );
    assert_eq!(plan.skipped, 0);
}

/// One id read twice — a file edited by hand holding it in two cases — gets one card: two would
/// take one id and stop the update.
#[test]
fn anAccountIdReadTwiceGetsOneCard() {
    let id = Uuid::new_v4();
    let plan = CardsMigration::plan(&[
        MigratingCardAccount { id, name: "Visa".into(), kind: Some(PaymentMethodKind::Card), archived: false },
        MigratingCardAccount { id, name: "Visa again".into(), kind: Some(PaymentMethodKind::Card), archived: false },
    ]);
    assert_eq!(plan.cards.iter().map(|c| c.name.clone()).collect::<Vec<_>>(), vec!["Visa".to_string()]);
    assert_eq!(plan.skipped, 0);
}

#[test]
fn noAccountsNoCards() {
    let plan = CardsMigration::plan(&[]);
    assert_eq!(plan, CardsMigrationPlan { cards: vec![], skipped: 0 });
}
