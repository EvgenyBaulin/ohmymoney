//! Карта в строке ввода.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::Uuid;
use core_kit::model::{CardEntry, ParsedInput, ParsedRole, ParserVocabulary, TransactionKind};

fn t_bank() -> Uuid {
    id("61")
}
fn sber() -> Uuid {
    id("62")
}
fn kaspi() -> Uuid {
    id("63")
}
fn black() -> Uuid {
    id("71")
}
fn virtual_card() -> Uuid {
    id("72")
}
fn sber_card() -> Uuid {
    id("73")
}
fn kaspi_card() -> Uuid {
    id("74")
}

fn card(entry_id: Uuid, name: &str, aliases: &[&str], account_id: Uuid) -> CardEntry {
    CardEntry { entry: entry(entry_id, name, aliases), account_id }
}

fn cards_vocabulary() -> ParserVocabulary {
    ParserVocabulary {
        payment_methods: vec![
            entry(t_bank(), "Т-Банк", &[]),
            entry(sber(), "Сбер", &[]),
            entry(kaspi(), "Kaspi", &[]),
            entry(id("64"), "Наличные", &[]),
        ],
        cards: vec![
            card(black(), "Black", &[], t_bank()),
            card(virtual_card(), "Virtual", &["виртуалка"], t_bank()),
            card(sber_card(), "Сбер", &[], sber()),
            card(kaspi_card(), "Kaspi", &[], kaspi()),
        ],
        ..ParserVocabulary::default()
    }
}

fn read(line: &str) -> ParsedInput {
    read_with(line, cards_vocabulary())
}

fn read_with(line: &str, vocabulary: ParserVocabulary) -> ParsedInput {
    parser_with(vocabulary).parse(line, today(), None)
}

#[test]
fn readsTheCard() {
    for (line, account, card, note) in [
        ("кофе 300 black", Some(t_bank()), Some(black()), "кофе"),
        ("кофе 300 виртуалка", Some(t_bank()), Some(virtual_card()), "кофе"),
        ("кофе 300 т-банк black", Some(t_bank()), Some(black()), "кофе"),
        ("кофе 300 black т-банк", Some(t_bank()), Some(black()), "кофе"),
        ("кофе 300 сбер", Some(sber()), None, "кофе"),
        ("кофе 300 сбер black", Some(sber()), None, "кофе black"),
        ("кофе 300 в Сбере", Some(sber()), None, "кофе"),
        ("кофе 300 kaspi", Some(kaspi()), None, "кофе"),
        ("кофе 300", None, None, "кофе"),
    ] {
        let result = read(line);
        assert_eq!(result.amount, Some(dec("300")), "{line}");
        assert_eq!(result.payment_method_id, account, "{line}");
        assert_eq!(result.card_id, card, "{line}");
        assert_eq!(result.note, note, "{line}");
    }
}

#[test]
fn cardAliasResolves() {
    let result = read("такси 450 Виртуалка");
    assert_eq!(result.card_id, Some(virtual_card()));
    assert_eq!(result.payment_method_id, Some(t_bank()));
    assert!(result.tokens.iter().any(|t| t.role == ParsedRole::PaymentMethod && t.text == "Виртуалка"));
}

#[test]
fn twoCardsOneSpellingOneAccountGiveTheAccount() {
    let mut vocabulary = cards_vocabulary();
    vocabulary.cards.push(card(id("75"), "Black", &[], t_bank()));
    let result = read_with("кофе 300 black", vocabulary);
    assert_eq!(result.payment_method_id, Some(t_bank()));
    assert_eq!(result.card_id, None);
    assert_eq!(result.note, "кофе");
}

#[test]
fn twoCardsOneSpellingTwoAccountsGiveNothing() {
    let mut vocabulary = cards_vocabulary();
    vocabulary.cards.push(card(id("75"), "Black", &[], sber()));
    let result = read_with("кофе 300 black", vocabulary);
    assert_eq!(result.payment_method_id, None);
    assert_eq!(result.card_id, None);
    assert_eq!(result.note, "кофе black");
}

#[test]
fn aCardIsAKnownName() {
    let mut vocabulary = cards_vocabulary();
    vocabulary.cards.push(card(id("76"), "Доход плюс", &[], sber()));
    let income = read_with("кофе 300 доход плюс", vocabulary);
    assert_eq!(income.kind, TransactionKind::Expense);
    assert_eq!(income.card_id, Some(id("76")));
    assert_eq!(read("кофе 300 для black").unknown_person_name, None);
}
