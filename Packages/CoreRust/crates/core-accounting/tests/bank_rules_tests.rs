//! Port of CoreAccountingTests/BankRulesTests.swift: rules of the banks.
#![allow(non_snake_case)]

use std::collections::HashSet;

use core_accounting::banks::bank_rules::{BankIssue, BankRules};
use core_kit::model::{Bank, PaymentMethod, PaymentMethodKind};
use core_kit::{CurrencyCode, Uuid};

fn bank(name: &str) -> Bank {
    Bank { name: name.into(), ..Default::default() }
}
fn archived_bank(name: &str) -> Bank {
    Bank { name: name.into(), archived: true, ..Default::default() }
}
fn sorted_bank(name: &str, sort: i64) -> Bank {
    Bank { name: name.into(), sort, ..Default::default() }
}
fn names(banks: &[Bank]) -> Vec<String> {
    banks.iter().map(|b| b.name.clone()).collect()
}

// MARK: names

#[test]
fn aBankNeedsAName() {
    assert_eq!(BankRules::validate(&bank("  "), &[]), vec![BankIssue::EmptyName]);
    assert_eq!(BankRules::validate(&bank(""), &[]), vec![BankIssue::EmptyName]);
}

#[test]
fn aLiveBankIsNotCalledLikeAnotherLiveBank() {
    let sber = bank("Сбер");
    assert_eq!(BankRules::validate(&bank(" сбер "), std::slice::from_ref(&sber)), vec![BankIssue::NameTaken(sber.id)]);
    // «ё» and «е» are one letter to the entry line, so they are to the banks.
    let elka = bank("Ёлка");
    assert_eq!(BankRules::validate(&bank("елка"), std::slice::from_ref(&elka)), vec![BankIssue::NameTaken(elka.id)]);
}

#[test]
fn aBankDoesNotClashWithItself() {
    let sber = bank("Сбер");
    assert!(BankRules::validate(&sber, std::slice::from_ref(&sber)).is_empty());
    let renamed = Bank { name: "СБЕР".into(), ..sber.clone() };
    assert!(BankRules::validate(&renamed, &[sber]).is_empty());
}

/// The archive keeps names the way every other list does: a name in it is free.
#[test]
fn aNameInTheArchiveIsFree() {
    assert!(BankRules::validate(&bank("Сбер"), &[archived_bank("Сбер")]).is_empty());
}

/// A bank brought back from the archive meets the live ones again.
#[test]
fn aBankComingBackMeetsTheLiveOnes() {
    let live = bank("Сбер");
    let old = archived_bank("Сбер");
    let back = Bank { archived: false, ..old.clone() };
    assert_eq!(BankRules::validate(&back, &[live.clone(), old]), vec![BankIssue::NameTaken(live.id)]);
}

#[test]
fn anArchivedBankIsNotHeldToTheNames() {
    assert!(BankRules::validate(&archived_bank("Сбер"), &[bank("Сбер")]).is_empty());
}

// MARK: order

#[test]
fn banksAreOrderedByPlaceThenNameAndTheArchiveIsLeftOut() {
    let a = bank("Альфа");
    let v = bank("ВТБ");
    let s = bank("Сбер");
    let gone = archived_bank("Аaa");
    assert_eq!(names(&BankRules::ordered(&[s.clone(), v.clone(), a.clone(), gone])), vec!["Альфа", "ВТБ", "Сбер"]);
    // Dragged banks keep the place they were dragged to; the ones never dragged (0) come first,
    // alphabetically, as the accounts and the groups do.
    let dragged = Bank { sort: 1, ..s };
    let second = Bank { sort: 2, ..a };
    assert_eq!(names(&BankRules::ordered(&[second, v, dragged])), vec!["ВТБ", "Сбер", "Альфа"]);
}

#[test]
fn aNewBankIsPlacedAfterTheDraggedOnesOrAlphabetically() {
    assert_eq!(BankRules::sort_for_new_bank(&[]), 0);
    assert_eq!(BankRules::sort_for_new_bank(&[bank("A"), bank("B")]), 0);
    assert_eq!(BankRules::sort_for_new_bank(&[sorted_bank("A", 3), bank("B")]), 4);
}

// MARK: what is under a bank

fn account(name: &str, bank: Option<&Bank>, archived: bool) -> PaymentMethod {
    PaymentMethod { name: name.into(), archived, bank_id: bank.map(|b| b.id), ..Default::default() }
}

#[test]
fn theAccountsUnderABankAreThoseThatNameIt() {
    let sber = bank("Сбер");
    let vtb = bank("ВТБ");
    let one = account("Сбер", Some(&sber), false);
    let two = account("Накопительный", Some(&sber), true);
    let other = account("ВТБ", Some(&vtb), false);
    let loose = account("Наличные", None, false);
    let found = BankRules::accounts(sber.id, &[one.clone(), two.clone(), other, loose]);
    assert_eq!(found.iter().map(|a| a.id).collect::<HashSet<_>>(), HashSet::from([one.id, two.id]));
}

#[test]
fn aBankGoesToTheArchiveOnceEveryAccountUnderItHas() {
    let sber = bank("Сбер");
    let live = account("Сбер", Some(&sber), false);
    let old = account("Старый", Some(&sber), true);
    assert!(!BankRules::can_be_archived(sber.id, &[live, old.clone()]));
    assert!(BankRules::can_be_archived(sber.id, &[old]));
    assert!(BankRules::can_be_archived(sber.id, &[]));
}

#[test]
fn aBankIsDeletedOnlyWithNoAccountUnderItArchivedOnesIncluded() {
    let sber = bank("Сбер");
    assert!(BankRules::can_be_deleted(sber.id, &[]));
    assert!(!BankRules::can_be_deleted(sber.id, &[account("Сбер", Some(&sber), true)]));
    assert!(!BankRules::can_be_deleted(sber.id, &[account("Сбер", Some(&sber), false)]));
    assert!(BankRules::can_be_deleted(sber.id, &[account("ВТБ", Some(&bank("ВТБ")), false)]));
}

// MARK: a new bank

#[test]
fn aNewBankStartsWithAnAccountAndACardOfItsName() {
    let live =
        [PaymentMethod { name: "Cash".into(), is_default: true, bank_id: Some(Uuid::new_v4()), ..Default::default() }];
    let kit = BankRules::starting_kit("  Т-Банк ", PaymentMethodKind::Card, Some(CurrencyCode::usd()), &live, &[]);
    assert_eq!(kit.bank.name, "Т-Банк");
    assert_eq!(kit.account.name, "Т-Банк");
    assert_eq!(kit.account.kind, PaymentMethodKind::Card);
    assert_eq!(kit.account.currency, Some(CurrencyCode::usd()));
    assert_eq!(kit.account.bank_id, Some(kit.bank.id));
    assert!(!kit.account.is_default);
    let card = kit.card.as_ref().unwrap();
    assert_eq!(card.name, "Т-Банк");
    assert_eq!(card.account_id, kit.account.id);
    assert!(!card.archived);
}

/// The first account of a book is the main one: the entry line puts it on every operation that
/// names none.
#[test]
fn theFirstAccountOfABookIsTheMainOne() {
    let kit = BankRules::starting_kit("Сбер", PaymentMethodKind::Card, Some(CurrencyCode::rub()), &[], &[]);
    assert!(kit.account.is_default);
}

#[test]
fn theNewAccountAndBankGoAfterTheDraggedOnes() {
    let accounts = [PaymentMethod {
        name: "A".into(),
        is_default: true,
        sort: 2,
        bank_id: Some(Uuid::new_v4()),
        ..Default::default()
    }];
    let banks = [sorted_bank("A", 5)];
    let kit = BankRules::starting_kit("B", PaymentMethodKind::Card, Some(CurrencyCode::rub()), &accounts, &banks);
    assert_eq!(kit.account.sort, 3);
    assert_eq!(kit.bank.sort, 6);
}

#[test]
fn aNewAccountNamedLikeALiveBankJoinsIt() {
    let sber = bank("Сбер");
    let joined = BankRules::bank_for_new_account(" сбер", std::slice::from_ref(&sber));
    assert_eq!(joined.bank, sber);
    assert!(!joined.is_new);
}

#[test]
fn aNewAccountNamedLikeNoBankMakesOne() {
    let sber = archived_bank("Сбер");
    let made = BankRules::bank_for_new_account("Сбер", &[sber.clone(), bank("ВТБ")]);
    assert!(made.is_new);
    assert_eq!(made.bank.name, "Сбер");
    assert_ne!(made.bank.id, sber.id);
    assert!(!made.bank.archived);
}
