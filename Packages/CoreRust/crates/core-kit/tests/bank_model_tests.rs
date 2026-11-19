//! Port of BankModelTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{Bank, PaymentMethod, PaymentMethodKind};
use core_kit::{CurrencyCode, kit::uuid::Uuid};

fn bank(name: &str) -> Bank {
    Bank { name: name.into(), ..Default::default() }
}

#[test]
fn aNewBankIsLiveAndUnordered() {
    let bank = bank("Сбер");
    assert_eq!(bank.name, "Сбер");
    assert_eq!(bank.sort, 0);
    assert!(!bank.archived);
}

#[test]
fn anAccountHasNoBankUntilItIsFiledUnderOne() {
    assert_eq!(PaymentMethod::new("Cash", PaymentMethodKind::Cash).bank_id, None);
    let bank = bank("Т-Банк");
    let account = PaymentMethod { bank_id: Some(bank.id), ..PaymentMethod::new("Black", PaymentMethodKind::Card) };
    assert_eq!(account.bank_id, Some(bank.id));
}

#[test]
fn anAccountEncodedWithoutABankStillDecodes() {
    let account =
        PaymentMethod { currency: Some(CurrencyCode::usd()), ..PaymentMethod::new("Card", PaymentMethodKind::Account) };
    let text = serde_json::to_string(&account).unwrap();
    assert!(!text.contains("bankId"));
    assert_eq!(serde_json::from_str::<PaymentMethod>(&text).unwrap(), account);
}

#[test]
fn theBankOfAnAccountSurvivesAnEncoding() {
    let account =
        PaymentMethod { bank_id: Some(Uuid::new_v4()), ..PaymentMethod::new("Black", PaymentMethodKind::Card) };
    let text = serde_json::to_string(&account).unwrap();
    assert_eq!(serde_json::from_str::<PaymentMethod>(&text).unwrap().bank_id, account.bank_id);
}

#[test]
fn aBankSurvivesAnEncoding() {
    let bank = Bank { name: "ВТБ".into(), sort: 3, archived: true, ..Default::default() };
    let text = serde_json::to_string(&bank).unwrap();
    assert_eq!(serde_json::from_str::<Bank>(&text).unwrap(), bank);
}
