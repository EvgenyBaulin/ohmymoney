//! Port of CoreAccountingTests/AccountLabelsTests.swift: what a list of accounts and cards calls
//! its choices.
#![allow(non_snake_case)]

use core_accounting::banks::account_labels::{AccountLabelEntry, AccountLabels};
use core_accounting::cards::card_rules::CardRules;
use core_kit::Uuid;
use core_kit::model::{Bank, PaymentCard, PaymentMethod};

/// A bank with accounts and cards, as the book is made of them.
#[derive(Default)]
struct Shelf {
    banks: Vec<Bank>,
    accounts: Vec<PaymentMethod>,
    cards: Vec<PaymentCard>,
}

impl Shelf {
    fn bank(&mut self, name: &str) -> Bank {
        let bank = Bank { name: name.into(), ..Default::default() };
        self.banks.push(bank.clone());
        bank
    }

    fn account(&mut self, name: &str, bank: Option<&Bank>, archived: bool, main: bool) -> PaymentMethod {
        let account = PaymentMethod {
            name: name.into(),
            is_default: main,
            archived,
            bank_id: bank.map(|b| b.id),
            ..Default::default()
        };
        self.accounts.push(account.clone());
        account
    }

    fn live(&mut self, name: &str, bank: &Bank) -> PaymentMethod {
        self.account(name, Some(bank), false, false)
    }

    fn card(&mut self, name: &str, of: &PaymentMethod, archived: bool) -> PaymentCard {
        let card = PaymentCard { account_id: of.id, name: name.into(), archived, ..Default::default() };
        self.cards.push(card.clone());
        card
    }

    fn book(&self) -> AccountLabels {
        AccountLabels::new(&self.accounts, &self.cards, &self.banks)
    }

    fn entries(&self, offering: Option<Vec<PaymentMethod>>, with_cards: bool) -> Vec<AccountLabelEntry> {
        let offered = offering.unwrap_or_else(|| self.accounts.iter().filter(|a| !a.archived).cloned().collect());
        self.book().entries(&offered, with_cards)
    }

    fn names(&self) -> Vec<String> {
        self.entries(None, true).into_iter().map(|e| e.name).collect()
    }
}

// MARK: one account, and its cards

/// «Если 1 счёт и 1 карта, то при выборе просто показывается банк.»
#[test]
fn oneAccountAndOneCardShowOnlyTheBank() {
    let mut shelf = Shelf::default();
    let sber = shelf.bank("Сбер");
    let account = shelf.live("Сбер", &sber);
    shelf.card("Сбер", &account, false);
    assert_eq!(shelf.names(), vec!["Сбер"]);
}

/// The card that is called differently is still one card: the bank says it all.
#[test]
fn oneAccountAndOneCardOfAnotherNameShowOnlyTheBank() {
    let mut shelf = Shelf::default();
    let tbank = shelf.bank("Т-Банк");
    let account = shelf.live("Т-Банк", &tbank);
    shelf.card("Black", &account, false);
    assert_eq!(shelf.names(), vec!["Т-Банк"]);
}

#[test]
fn theBankNamesTheAccountEvenWhenTheAccountIsCalledOtherwise() {
    let mut shelf = Shelf::default();
    let sber = shelf.bank("Сбер");
    let account = shelf.live("Основной", &sber);
    shelf.card("Visa", &account, false);
    assert_eq!(shelf.names(), vec!["Сбер"]);
}

#[test]
fn anAccountWithoutCardsShowsOnlyTheBank() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Накопительный");
    shelf.live("Накопительный", &bank);
    assert_eq!(shelf.names(), vec!["Накопительный"]);
}

/// «Если 1 счёт но 2 карты, то при выборе показывается банк > карта.»
#[test]
fn oneAccountAndTwoCardsShowBankAndEachCard() {
    let mut shelf = Shelf::default();
    let tbank = shelf.bank("Т-Банк");
    let account = shelf.live("Т-Банк", &tbank);
    shelf.card("Black", &account, false);
    shelf.card("Virtual", &account, false);
    assert_eq!(shelf.names(), vec!["Т-Банк", "Т-Банк › Black", "Т-Банк › Virtual"]);
}

/// The card called like its account is not shown twice: «Сбер › Сбер» says nothing the bank does
/// not.
#[test]
fn aCardCalledLikeItsAccountOrItsBankIsNotShownAgain() {
    let mut shelf = Shelf::default();
    let sber = shelf.bank("Сбер");
    let account = shelf.live("Сбер", &sber);
    shelf.card("Сбер", &account, false);
    shelf.card("Сбер Мир", &account, false);
    assert_eq!(shelf.names(), vec!["Сбер", "Сбер › Сбер Мир"]);

    let mut other = Shelf::default();
    let bank = other.bank("Сбер");
    let main = other.live("Основной", &bank);
    other.card("сбер", &main, false); // called like the bank
    other.card("Мир", &main, false);
    assert_eq!(other.names(), vec!["Сбер", "Сбер › Мир"]);
}

#[test]
fn cardsComeInTheOrderOfTheLists() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Банк");
    let account = shelf.live("Банк", &bank);
    shelf.card("B", &account, false);
    shelf.card("A", &account, false);
    let mut dragged = shelf.card("C", &account, false);
    dragged.sort = 1;
    shelf.cards[2] = dragged;
    assert_eq!(shelf.names(), vec!["Банк", "Банк › A", "Банк › B", "Банк › C"]);
}

#[test]
fn anArchivedCardIsNeitherOfferedNorCounted() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Банк");
    let account = shelf.live("Банк", &bank);
    shelf.card("Black", &account, false);
    shelf.card("Old", &account, true);
    // One live card: the bank alone.
    assert_eq!(shelf.names(), vec!["Банк"]);
}

#[test]
fn aKindThatNamesNoCardOffersTheAccountsAlone() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Т-Банк");
    let account = shelf.live("Т-Банк", &bank);
    shelf.card("Black", &account, false);
    shelf.card("Virtual", &account, false);
    let names: Vec<String> = shelf.entries(None, false).into_iter().map(|e| e.name).collect();
    assert_eq!(names, vec!["Т-Банк"]);
}

// MARK: several accounts under a bank

#[test]
fn aBankWithSeveralAccountsNamesEachByItsOwnName() {
    let mut shelf = Shelf::default();
    let tbank = shelf.bank("Т-Банк");
    let black = shelf.live("Black", &tbank);
    let savings = shelf.live("Накопительный", &tbank);
    shelf.card("Black", &black, false);
    assert_eq!(shelf.names(), vec!["Т-Банк › Black", "Т-Банк › Накопительный"]);
    assert_eq!(shelf.book().label_account(savings.id).as_deref(), Some("Т-Банк › Накопительный"));
}

/// The account that carries the name of its bank is the bank itself.
#[test]
fn theAccountCalledLikeItsBankIsTheBank() {
    let mut shelf = Shelf::default();
    let tbank = shelf.bank("Т-Банк");
    shelf.live("Т-Банк", &tbank);
    shelf.live("Накопительный", &tbank);
    assert_eq!(shelf.names(), vec!["Т-Банк", "Т-Банк › Накопительный"]);
}

#[test]
fn cardsOfAnAccountOfSeveralAreFiledUnderIt() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Т-Банк");
    let black = shelf.live("Black", &bank);
    shelf.live("Накопительный", &bank);
    shelf.card("Debit", &black, false);
    shelf.card("Virtual", &black, false);
    assert_eq!(
        shelf.names(),
        vec!["Т-Банк › Black", "Т-Банк › Black › Debit", "Т-Банк › Black › Virtual", "Т-Банк › Накопительный"]
    );
}

/// An account in the archive does not make its bank look like several accounts.
#[test]
fn anArchivedAccountDoesNotCountAsAPeer() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Т-Банк");
    shelf.live("Т-Банк", &bank);
    shelf.account("Старый", Some(&bank), true, false);
    assert_eq!(shelf.names(), vec!["Т-Банк"]);
}

// MARK: no bank

#[test]
fn anAccountWithoutABankIsNamedByItself() {
    let mut shelf = Shelf::default();
    let account = shelf.account("Наличные", None, false, false);
    shelf.card("A", &account, false);
    shelf.card("B", &account, false);
    assert_eq!(shelf.names(), vec!["Наличные", "Наличные › A", "Наличные › B"]);
}

#[test]
fn anAccountWhoseBankIsGoneIsNamedByItself() {
    let mut shelf = Shelf::default();
    shelf.accounts.push(PaymentMethod { name: "Сбер".into(), bank_id: Some(Uuid::new_v4()), ..Default::default() });
    assert_eq!(shelf.names(), vec!["Сбер"]);
}

// MARK: the order and the identity of the choices

#[test]
fn choicesFollowTheOrderOfTheAccountsGiven() {
    let mut shelf = Shelf::default();
    let a = shelf.bank("Альфа");
    let s = shelf.bank("Сбер");
    let alfa = shelf.live("Альфа", &a);
    let sber = shelf.account("Сбер", Some(&s), false, true);
    let entries = shelf.book().entries(&[sber.clone(), alfa.clone()], true);
    assert_eq!(entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), vec!["Сбер", "Альфа"]);
    assert_eq!(entries.iter().map(|e| e.id).collect::<Vec<_>>(), vec![sber.id, alfa.id]);
    assert!(entries.iter().all(|e| !e.is_card));
}

#[test]
fn aCardChoiceCarriesTheIdOfTheCard() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Т-Банк");
    let account = shelf.live("Т-Банк", &bank);
    let black = shelf.card("Black", &account, false);
    shelf.card("Virtual", &account, false);
    let entries = shelf.book().entries(std::slice::from_ref(&account), true);
    assert_eq!(entries.iter().map(|e| e.is_card).collect::<Vec<_>>(), vec![false, true, true]);
    assert_eq!(entries[0].id, account.id);
    assert_eq!(entries[1].id, black.id);
}

#[test]
fn onlyTheAccountsOfferedAreListedAndTheirCards() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Т-Банк");
    let tinkoff = shelf.live("Т-Банк", &bank);
    shelf.card("A", &tinkoff, false);
    shelf.card("B", &tinkoff, false);
    let other = shelf.bank("Сбер");
    let sber = shelf.live("Сбер", &other);
    let names: Vec<String> = shelf.entries(Some(vec![sber]), true).into_iter().map(|e| e.name).collect();
    assert_eq!(names, vec!["Сбер"]);
}

// MARK: what a column shows

#[test]
fn anOperationShowsItsAccountAsTheListsNameIt() {
    let mut shelf = Shelf::default();
    let sber = shelf.bank("Сбер");
    let account = shelf.live("Сбер", &sber);
    let card = shelf.card("Сбер", &account, false);
    let book = shelf.book();
    assert_eq!(book.label(account.id, None).as_deref(), Some("Сбер"));
    assert_eq!(book.label(account.id, Some(card.id)).as_deref(), Some("Сбер"));
}

#[test]
fn anOperationOnACardNamedByTheOwnerShowsTheCard() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Т-Банк");
    let account = shelf.live("Т-Банк", &bank);
    let black = shelf.card("Black", &account, false);
    shelf.card("Virtual", &account, false);
    let book = shelf.book();
    assert_eq!(book.label(account.id, Some(black.id)).as_deref(), Some("Т-Банк › Black"));
    assert_eq!(book.label(account.id, None).as_deref(), Some("Т-Банк"));
}

/// The card of an old operation, archived since, is still told.
#[test]
fn anArchivedCardIsStillTold() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Т-Банк");
    let account = shelf.live("Т-Банк", &bank);
    let old = shelf.card("Old", &account, true);
    assert_eq!(shelf.book().label_card(old.id).as_deref(), Some("Т-Банк › Old"));
    assert_eq!(shelf.book().label(account.id, Some(old.id)).as_deref(), Some("Т-Банк › Old"));
}

#[test]
fn anArchivedAccountIsNamedWithItsBankAndItself() {
    let mut shelf = Shelf::default();
    let bank = shelf.bank("Т-Банк");
    shelf.live("Т-Банк", &bank);
    let old = shelf.account("Старый", Some(&bank), true, false);
    // As far as the old one is concerned the bank has two accounts: it and the live one.
    assert_eq!(shelf.book().label_account(old.id).as_deref(), Some("Т-Банк › Старый"));
}

#[test]
fn anUnknownAccountHasNoLabel() {
    let book = Shelf::default().book();
    assert_eq!(book.label_account(Uuid::new_v4()), None);
    assert_eq!(book.label_card(Uuid::new_v4()), None);
    assert_eq!(book.label(Uuid::new_v4(), Some(Uuid::new_v4())), None);
}

#[test]
fn theSeparatorIsOneAngleBracket() {
    assert_eq!(AccountLabels::SEPARATOR, " › ");
    assert_eq!(CardRules::display_name("T-Bank", Some("Black")), "T-Bank › Black");
}
