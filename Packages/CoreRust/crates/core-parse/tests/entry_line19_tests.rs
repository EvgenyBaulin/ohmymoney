//! Строка ввода 1.9: со счёта, смз, свои валюты.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::kit::currency_catalog::CurrencyCatalog;
use core_kit::model::{CustomCurrency, ParserVocabulary, TransactionKind};
use core_kit::{CalendarContext, CurrencyCode};
use core_parse::{InputLineParser, InputLineReading};

fn zzt() -> CurrencyCode {
    CurrencyCode::new("ZZT")
}

fn catalog() -> CurrencyCatalog {
    CurrencyCatalog::new(vec![
        CustomCurrency {
            code: zzt(),
            name: "Звёзды".into(),
            symbol: Some("★".into()),
            fraction_digits: 0,
            ..CustomCurrency::default()
        },
        CustomCurrency {
            code: CurrencyCode::new("QQX"),
            name: "Old".into(),
            symbol: Some("¤q".into()),
            fraction_digits: 2,
            archived: true,
            ..CustomCurrency::default()
        },
    ])
}

fn read_in(line: &str, catalog: CurrencyCatalog) -> InputLineReading {
    InputLineParser::new(vocabulary(), CalendarContext::utc(), catalog, "en").read(line, today(), None)
}

fn read(line: &str) -> InputLineReading {
    read_in(line, catalog())
}

#[test]
fn withoutCard() {
    for line in [
        "кофе 250 со счёта",
        "кофе 250 со счета",
        "кофе со счёта 250",
        "кофе 250 счётом",
        "кофе 250 со своего счёта",
        "coffee 250 from account",
        "coffee 250 from the account",
        "Кофе 250 СО СЧЁТА",
    ] {
        let parsed = read(line).parsed;
        assert!(parsed.without_card, "{line}");
        assert_eq!(parsed.amount, Some(dec("250")), "{line}");
        assert_eq!(parsed.kind, TransactionKind::Expense, "{line}");
        let expected = if line.starts_with('c') { "coffee" } else { "кофе" };
        assert_eq!(core_parse::text_normalizer::lowercased(&parsed.note), expected, "{line}");
    }
}

#[test]
fn withCard() {
    for line in ["кофе 250", "счёт за свет 2000", "coffee 250 from Anya", "кофе 250 счёт"] {
        assert!(!read(line).parsed.without_card, "{line}");
    }
}

#[test]
fn namedAccountWithoutCard() {
    let parsed = read("кофе 250 тинек со счёта").parsed;
    assert_eq!(parsed.payment_method_id, Some(tinkoff()));
    assert!(parsed.without_card);
    assert_eq!(parsed.card_id, None);
    assert_eq!(parsed.note, "кофе");
}

#[test]
fn transferKeepsItsWords() {
    let parsed = read("перевод 5000 тинек наличные").parsed;
    assert!(parsed.transfer.is_some());
    assert!(!parsed.without_card);
}

#[test]
fn selfEmployed() {
    for line in ["смз 15000", "СМЗ 15000", "+смз 15000"] {
        let reading = read(line);
        assert!(reading.self_employed, "{line}");
        assert_eq!(reading.parsed.kind, TransactionKind::Income, "{line}");
        assert_eq!(reading.parsed.amount, Some(dec("15000")), "{line}");
        assert!(reading.parsed.note.is_empty(), "{line}");
    }
}

#[test]
fn selfEmployedWithANote() {
    let reading = read("смз 6000 вёрстка сайта");
    assert!(reading.self_employed);
    assert_eq!(reading.parsed.note, "вёрстка сайта");
}

#[test]
fn parseReadsIncome() {
    let parsed = parser_with(ParserVocabulary::empty()).parse("смз 15000", today(), None);
    assert_eq!(parsed.kind, TransactionKind::Income);
    assert!(parsed.note.is_empty());
}

#[test]
fn refundKeepsTheWord() {
    let reading = read("возврат смз 500");
    assert!(!reading.self_employed);
    assert_eq!(reading.parsed.kind, TransactionKind::Refund);
    assert_eq!(reading.parsed.note, "смз");
}

#[test]
fn notSelfEmployed() {
    assert!(!read("зарплата 100000").self_employed);
    assert!(!read("кофе 300").self_employed);
}

#[test]
fn customCurrency() {
    for line in
        ["ZZT 100", "100 ZZT", "100zzt", "100 zzt", "zzt100", "★100", "100★", "подарок 100 ZZT", "ZZT подарок 100"]
    {
        let parsed = read(line).parsed;
        assert_eq!(parsed.currency, Some(zzt()), "{line}");
        assert_eq!(parsed.amount, Some(dec("100")), "{line}");
    }
}

#[test]
fn notACustomCurrency() {
    let apart = read("подарок 100 ★").parsed;
    assert_eq!(apart.currency, None);
    assert_eq!(apart.amount, Some(dec("100")));
    let lower = read("zzt подарок 100").parsed;
    assert_eq!(lower.currency, None);
    assert!(lower.note.contains("zzt"));
}

#[test]
fn archivedOrUnknown() {
    assert_eq!(read("QQX 100").parsed.currency, None);
    assert_eq!(read_in("ZZT 100", CurrencyCatalog::empty()).parsed.currency, None);
    assert_eq!(read_in("ZZT 100", CurrencyCatalog::empty()).parsed.note, "ZZT");
}

#[test]
fn bankCurrenciesStay() {
    assert_eq!(read("кофе 5$").parsed.currency, Some(CurrencyCode::usd()));
    assert_eq!(read("кофе 5 EUR").parsed.currency, Some(CurrencyCode::new("EUR")));
}

#[test]
fn instalmentWordsStayInTheNote() {
    for line in ["телефон рассрочка 12000", "телефон частями 12000", "phone instalments 12000"]
    {
        let parsed = read(line).parsed;
        assert_eq!(parsed.kind, TransactionKind::Expense, "{line}");
        assert_eq!(parsed.amount, Some(dec("12000")), "{line}");
        assert_eq!(parsed.debt_id, None, "{line}");
        assert_eq!(parsed.note, line.replace(" 12000", ""), "{line}");
    }
}
