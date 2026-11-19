//! Port of CoreAccountingTests/CreditCardCardRulesTests.swift: a credit card is never opened, or
//! left, without a card.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::cards::card_rules::CardRules;
use core_kit::AmountE4;
use core_kit::Uuid;
use core_kit::model::{CreditCardTerms, PaymentCard, PaymentMethod, PaymentMethodKind};

fn t_bank() -> PaymentMethod {
    PaymentMethod { id: id(1), name: "T-Bank".into(), kind: PaymentMethodKind::Card, ..Default::default() }
}
fn sber() -> PaymentMethod {
    PaymentMethod { id: id(2), name: "Sber".into(), kind: PaymentMethodKind::Card, ..Default::default() }
}
fn black() -> PaymentCard {
    PaymentCard { id: id(11), account_id: id(1), name: "Black".into(), ..Default::default() }
}
fn sber_card() -> PaymentCard {
    PaymentCard { id: id(21), account_id: id(2), name: "Sber".into(), ..Default::default() }
}
fn credit() -> PaymentMethod {
    PaymentMethod {
        id: id(5),
        name: "Loan card".into(),
        kind: PaymentMethodKind::Other,
        credit: Some(CreditCardTerms { limit_e4: AmountE4::whole(1), ..Default::default() }),
        ..Default::default()
    }
}
fn card_of(account: &PaymentMethod, name: &str, archived: bool) -> PaymentCard {
    PaymentCard { account_id: account.id, name: name.into(), archived, ..Default::default() }
}

#[test]
fn aCreditCardOfAnyKindStartsWithACardNamedAsTyped() {
    let credit = credit();
    let named = CardRules::starting_card(&credit, Some(" Gold "), Uuid::new_v4()).unwrap();
    assert!(named.name == "Gold" && named.account_id == credit.id);
    assert_eq!(CardRules::starting_card(&credit, None, Uuid::new_v4()).map(|c| c.name), Some("Loan card".to_string()));
    assert_eq!(
        CardRules::starting_card(&credit, Some("   "), Uuid::new_v4()).map(|c| c.name),
        Some("Loan card".to_string())
    );
}

#[test]
fn aCreditCardLacksACardUntilOneIsLive() {
    let credit = credit();
    assert!(CardRules::credit_card_lacks_card(&credit, &[]));
    assert!(!CardRules::credit_card_lacks_card(&t_bank(), &[]));
    let archived = card_of(&credit, "Old", true);
    assert!(CardRules::credit_card_lacks_card(&credit, &[archived.clone(), black()]));
    let live = card_of(&credit, "Gold", false);
    assert!(!CardRules::credit_card_lacks_card(&credit, &[archived, live]));
    let shut = PaymentMethod { archived: true, ..credit };
    assert!(!CardRules::credit_card_lacks_card(&shut, &[]));
}

#[test]
fn theOnlyCardOfACreditCardStays() {
    let credit = credit();
    let only = card_of(&credit, "Gold", false);
    let all = vec![t_bank(), sber(), credit.clone()];
    assert!(CardRules::is_last_card_of_credit_card(&only, std::slice::from_ref(&only), &all));
    let second = card_of(&credit, "Silver", false);
    assert!(!CardRules::is_last_card_of_credit_card(&only, &[only.clone(), second], &all));
    let gone = card_of(&credit, "Old", true);
    assert!(CardRules::is_last_card_of_credit_card(&only, &[only.clone(), gone], &all));
    // A plain card may go.
    assert!(!CardRules::is_last_card_of_credit_card(&sber_card(), &[black(), sber_card()], &all));
}
