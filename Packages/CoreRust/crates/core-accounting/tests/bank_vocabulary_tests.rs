//! Port of CoreAccountingTests/BankVocabularyTests.swift: the entry line knows a bank by its name
//! too: «кофе 300 сбер» is the first account of the bank «Сбер» whatever that account is called,
//! unless the word already means something else.
#![allow(non_snake_case)]

use std::collections::HashMap;

use core_accounting::banks::bank_vocabulary::BankVocabulary;
use core_kit::Uuid;
use core_kit::model::{Bank, PaymentCard, PaymentMethod};

fn bank(name: &str, archived: bool) -> Bank {
    Bank { name: name.into(), archived, ..Default::default() }
}

fn account(name: &str, bank: Option<&Bank>, main: bool, sort: i64, archived: bool, aliases: &[&str]) -> PaymentMethod {
    PaymentMethod {
        name: name.into(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        is_default: main,
        archived,
        sort,
        bank_id: bank.map(|b| b.id),
        ..Default::default()
    }
}

fn plain(name: &str, bank: Option<&Bank>) -> PaymentMethod {
    account(name, bank, false, 0, false, &[])
}

fn spell(banks: &[Bank], accounts: &[PaymentMethod], cards: &[PaymentCard]) -> HashMap<Uuid, String> {
    BankVocabulary::spellings(banks, accounts, cards)
}

#[test]
fn aBankIsAnotherNameOfItsOnlyAccount() {
    let sber = bank("Сбер", false);
    let main = account("Основной", Some(&sber), true, 0, false, &[]);
    assert_eq!(spell(&[sber], std::slice::from_ref(&main), &[]), HashMap::from([(main.id, "Сбер".to_string())]));
}

/// An account called like its bank answers to it already.
#[test]
fn anAccountCalledLikeItsBankNeedsNoSecondName() {
    let sber = bank("Сбер", false);
    let same = plain("сбер", Some(&sber));
    assert!(spell(std::slice::from_ref(&sber), &[same], &[]).is_empty());
    let aliased = account("Основной", Some(&sber), false, 0, false, &["СБЕР"]);
    assert!(spell(&[sber], &[aliased], &[]).is_empty());
}

/// With several accounts the word means the first one of the lists: the main account, then the
/// order the owner dragged them to, then the name.
#[test]
fn aBankWithSeveralAccountsIsItsFirstAccount() {
    let t_bank = bank("Т-Банк", false);
    let savings = plain("Накопительный", Some(&t_bank));
    let black = account("Black", Some(&t_bank), false, 1, false, &[]);
    let main = account("Зарплатный", Some(&t_bank), true, 2, false, &[]);
    assert_eq!(
        spell(std::slice::from_ref(&t_bank), &[savings.clone(), black.clone(), main.clone()], &[]),
        HashMap::from([(main.id, "Т-Банк".to_string())])
    );
    // Without the main one: the places the owner dragged them to, then by name; one never
    // dragged (0) comes before the ones numbered, as it does in every list.
    assert_eq!(spell(&[t_bank], &[savings.clone(), black], &[]), HashMap::from([(savings.id, "Т-Банк".to_string())]));
}

#[test]
fn theArchiveHasNoVoice() {
    let old = bank("Старый", true);
    let archived_bank = plain("Основной", Some(&old));
    assert!(spell(&[old], &[archived_bank], &[]).is_empty());
    let live = bank("Сбер", false);
    let gone = account("Основной", Some(&live), false, 0, true, &[]);
    assert!(spell(&[live], &[gone], &[]).is_empty(), "a bank with no live account has nothing to name");
}

/// A word another account or a card answers to is theirs.
#[test]
fn aWordSomethingElseAnswersToIsNotTaken() {
    let sber = bank("Сбер", false);
    let main = plain("Основной", Some(&sber));
    let wallet = bank("Кошелёк", false);
    let other = account("Кошелёк", Some(&wallet), false, 0, false, &["сбер"]);
    assert!(spell(std::slice::from_ref(&sber), &[main.clone(), other.clone()], &[]).is_empty());
    let card = PaymentCard { account_id: other.id, name: "Сбер".into(), ..Default::default() };
    let reserve = bank("Запас", false);
    let second = plain("Запас", Some(&reserve));
    assert!(spell(&[sber], &[main, second, other], &[card]).is_empty());
}

#[test]
fn aCardOfAnArchivedAccountOrAnArchivedCardClaimsNothing() {
    let sber = bank("Сбер", false);
    let main = plain("Основной", Some(&sber));
    let quiet = PaymentCard { account_id: main.id, name: "Сбер".into(), archived: true, ..Default::default() };
    assert_eq!(spell(&[sber], std::slice::from_ref(&main), &[quiet]), HashMap::from([(main.id, "Сбер".to_string())]));
}

#[test]
fn anAccountWithoutABankClaimsNothingAndTwoBanksNeverShareAWord() {
    let loose = plain("Наличные", None);
    let sber = bank("Сбер", false);
    let main = plain("Основной", Some(&sber));
    assert_eq!(
        spell(std::slice::from_ref(&sber), &[loose, main.clone()], &[]),
        HashMap::from([(main.id, "Сбер".to_string())])
    );
    // Two banks of one folded name cannot be live together; if a hand edit made them, the first
    // keeps the word.
    let twin = bank("сбер", false);
    let other = plain("Запас", Some(&twin));
    let spellings = spell(&[sber, twin], &[main, other], &[]);
    assert_eq!(spellings.len(), 1);
}
