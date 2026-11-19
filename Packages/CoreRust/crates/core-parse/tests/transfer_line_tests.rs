//! Перевод строкой.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::Uuid;
use core_kit::model::{CardEntry, ParsedInput, ParserVocabulary, TransferReading};

fn t_bank() -> Uuid {
    id("81")
}
fn sber() -> Uuid {
    id("82")
}
fn cash_account() -> Uuid {
    id("83")
}
fn black() -> Uuid {
    id("84")
}
fn masha() -> Uuid {
    id("85")
}

fn read(line: &str) -> ParsedInput {
    let vocabulary = ParserVocabulary {
        people: vec![entry(masha(), "Маша", &[]), entry(id("86"), "Сбер", &[])],
        payment_methods: vec![
            entry(t_bank(), "Т-Банк", &["тинькофф"]),
            entry(sber(), "Сбер", &[]),
            entry(cash_account(), "Наличные", &["cash"]),
        ],
        cards: vec![CardEntry { entry: entry(black(), "Black", &[]), account_id: t_bank() }],
        ..ParserVocabulary::default()
    };
    parser_with(vocabulary).parse(line, today(), None)
}

fn transfer(from: Uuid, to: Uuid) -> Option<TransferReading> {
    Some(TransferReading { from_account_id: Some(from), to_account_id: Some(to), ..TransferReading::default() })
}

#[test]
fn twoAccountsAreATransferFromTheFirstToTheSecond() {
    let line = read("перевод 5000 сбер т-банк");
    assert_eq!(line.transfer, transfer(sber(), t_bank()));
    assert_eq!(line.transfer.as_ref().map(|t| t.is_complete()), Some(true));
    assert_eq!(line.amount, Some(dec("5000")));
    assert_eq!(line.payment_method_id, Some(sber()));
    assert_eq!(line.note, "");
}

#[test]
fn theOrderOfTheAmountAndTheAccountsDoesNotMatter() {
    for text in ["сбер т-банк перевод 5000", "перевод сбер т-банк 5000", "5000 перевод сбер т-банк"]
    {
        let line = read(text);
        assert_eq!(line.transfer.as_ref().and_then(|t| t.from_account_id), Some(sber()), "{text}");
        assert_eq!(line.transfer.as_ref().and_then(|t| t.to_account_id), Some(t_bank()), "{text}");
        assert_eq!(line.amount, Some(dec("5000")), "{text}");
    }
}

#[test]
fn markersSayWhichWay() {
    assert_eq!(read("перевёл 5000 на сбер с т-банка").transfer, transfer(t_bank(), sber()));
    let english = read("transfer 300 to cash from black").transfer.expect("a transfer");
    assert_eq!(english.from_account_id, Some(t_bank()));
    assert_eq!(english.from_card_id, Some(black()));
    assert_eq!(english.to_account_id, Some(cash_account()));
    assert_eq!(read("перевод 1000 сбер в наличные").transfer, transfer(sber(), cash_account()));
}

#[test]
fn aCardNamesItsAccount() {
    let line = read("перевод 700 black наличные").transfer.expect("a transfer");
    assert_eq!(line.from_account_id, Some(t_bank()));
    assert_eq!(line.from_card_id, Some(black()));
    assert_eq!(line.to_account_id, Some(cash_account()));
}

#[test]
fn thousandsWithK() {
    let line = read("перевод 5к сбер т-банк");
    assert_eq!(line.amount, Some(dec("5000")));
    assert_eq!(line.transfer.map(|t| t.is_complete()), Some(true));
}

#[test]
fn aPersonOrNoAccountIsAnOperation() {
    assert_eq!(read("перевод другу 500").transfer, None);
    assert_eq!(read("перевод маше 500").transfer, None);
    assert_eq!(read("перевод маше 500").note, "перевод маше");
    assert_eq!(read("перевод 500 для маши сбер").transfer, None);
    assert_eq!(read("перевод 500").transfer, None);
    assert_eq!(read("перевод 500 сбер").transfer, None, "one account alone pays for the transfer");
}

#[test]
fn anUnknownSecondAccountLeavesTheTransferIncomplete() {
    let line = read("перевод 5000 со сбера на альфу").transfer.expect("a transfer");
    assert_eq!(line.from_account_id, Some(sber()));
    assert_eq!(line.to_account_id, None);
    assert_eq!(line.unknown_name.as_deref(), Some("альфу"));
    assert!(!line.is_complete());
    let first = read("перевод 5000 на сбер с альфы").transfer.expect("a transfer");
    assert!(first.to_account_id == Some(sber()) && first.from_account_id.is_none());
}

#[test]
fn aPersonCalledLikeAnAccount() {
    assert_eq!(read("перевод 500 для сбер т-банк").transfer, None);
    assert_eq!(read("перевод 500 сбер т-банк").transfer.map(|t| t.is_complete()), Some(true));
}

#[test]
fn theSameAccountTwiceIsNoTransfer() {
    assert_eq!(read("перевод 500 сбер сбер").transfer, None);
}

#[test]
fn anAccountNamedWithForIsNoPerson() {
    let trip = id("87");
    let parser = parser_with(ParserVocabulary {
        people: vec![entry(masha(), "Маша", &[])],
        payment_methods: vec![entry(cash_account(), "Наличные", &[]), entry(trip, "Карта для поездок", &[])],
        ..ParserVocabulary::default()
    });
    let parse = |line: &str| parser.parse(line, today(), None);
    let there = parse("перевод 1000 наличные карта для поездок");
    assert_eq!(there.transfer, transfer(cash_account(), trip));
    assert_eq!(there.unknown_person_name, None);
    assert_eq!(there.amount, Some(dec("1000")));
    assert_eq!(parse("перевод 500 на наличные с карты для поездок").transfer, transfer(trip, cash_account()));
    let coffee = parse("кофе 300 карта для поездок");
    assert_eq!(coffee.payment_method_id, Some(trip));
    assert!(coffee.unknown_person_name.is_none() && coffee.person_id.is_none());
    assert_eq!(coffee.note, "кофе");
    assert_eq!(parse("цветы 500 для маши карта для поездок").person_id, Some(masha()));
}

#[test]
fn noTransferWordNoTransfer() {
    assert_eq!(read("кофе 300 сбер т-банк").transfer, None);
    assert_eq!(read("кофе 300 сбер").payment_method_id, Some(sber()));
}
