//! Port of CoreAccountingTests/DebtNamingTests.swift: a debt called like an account.
#![allow(non_snake_case)]

mod common;

use core_accounting::debt_naming::{DebtNameMatch, DebtNaming};
use core_kit::model::{PaymentCard, PaymentMethod, PaymentMethodKind};

fn credit() -> PaymentMethod {
    PaymentMethod {
        name: "Кредитка".into(),
        kind: PaymentMethodKind::Card,
        aliases: vec!["кредитная карта".into()],
        ..Default::default()
    }
}

fn sber() -> PaymentMethod {
    PaymentMethod { name: "Сбер".into(), kind: PaymentMethodKind::Card, ..Default::default() }
}

fn found(name: &str, accounts: &[PaymentMethod], cards: &[PaymentCard]) -> Option<DebtNameMatch> {
    DebtNaming::account_answering(name, accounts, cards)
}

#[test]
fn aDebtCalledLikeALiveAccountIsTold() {
    let matched = found("Кредитка", &[sber(), credit()], &[]);
    assert_eq!(matched, Some(DebtNameMatch { account_name: "Кредитка".into(), is_card: false }));
}

/// Case, spaces around and «ё» against «е» do not count, as everywhere the line reads a name.
#[test]
fn theNameIsReadTheWayTheEntryLineReadsIt() {
    let elka = PaymentMethod { name: "Ёлка".into(), ..Default::default() };
    assert_eq!(found("  елка ", &[elka], &[]).map(|m| m.account_name), Some("Ёлка".to_string()));
    assert_eq!(found("КРЕДИТКА", &[credit()], &[]).map(|m| m.account_name), Some("Кредитка".to_string()));
}

#[test]
fn anotherNameOfAnAccountIsToldToo() {
    assert_eq!(found("Кредитная карта", &[credit()], &[]).map(|m| m.account_name), Some("Кредитка".to_string()));
}

#[test]
fn aLiveCardIsToldByItsAccount() {
    let sber = sber();
    let black =
        PaymentCard {
            account_id: sber.id, name: "Black".into(), aliases: vec!["блэк".into()], ..Default::default()
        };
    assert_eq!(
        found("Black", std::slice::from_ref(&sber), std::slice::from_ref(&black)),
        Some(DebtNameMatch { account_name: "Сбер".into(), is_card: true })
    );
    assert_eq!(found("Блэк", &[sber], &[black]).map(|m| m.is_card), Some(true));
}

#[test]
fn whatIsInTheArchiveAnswersToNothing() {
    let old = PaymentMethod { archived: true, ..credit() };
    assert_eq!(found("Кредитка", &[old], &[]), None);
    let sber = sber();
    let gone = PaymentCard { account_id: sber.id, name: "Old".into(), archived: true, ..Default::default() };
    assert_eq!(found("Old", std::slice::from_ref(&sber), &[gone]), None);
    // A live card of an archived account is read by nobody.
    let archived_sber = PaymentMethod { archived: true, ..sber.clone() };
    let card = PaymentCard { account_id: sber.id, name: "Black".into(), ..Default::default() };
    assert_eq!(found("Black", &[archived_sber], &[card]), None);
}

#[test]
fn otherNamesAreNotTold() {
    assert_eq!(found("Ипотека", &[sber(), credit()], &[]), None);
    assert_eq!(found("Кредит", &[credit()], &[]), None);
}

#[test]
fn anEmptyNameIsNoName() {
    assert_eq!(found("   ", &[credit()], &[]), None);
    assert_eq!(found("", &[credit()], &[]), None);
}

/// An account wins over a card of the same word: the account is what the owner has named.
#[test]
fn anAccountIsToldBeforeACard() {
    let sber = sber();
    let card = PaymentCard { account_id: sber.id, name: "Кредитка".into(), ..Default::default() };
    let matched = found("Кредитка", &[sber, credit()], &[card]);
    assert_eq!(matched, Some(DebtNameMatch { account_name: "Кредитка".into(), is_card: false }));
}
