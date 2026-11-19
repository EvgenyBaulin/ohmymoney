//! The warranty and return terms in the entry line.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::model::TransactionKind;
use core_parse::{CashbackReading, InputLineReading, TermReading, TermUnit};

fn read(line: &str) -> InputLineReading {
    parser().read(line, today(), None)
}

fn term(count: i64, unit: TermUnit) -> Option<TermReading> {
    Some(TermReading { count, unit })
}

#[test]
fn termsAreRead() {
    use TermUnit::*;
    for (line, warranty, return_term, note) in [
        ("холодильник 50000 гарантия 2г", term(2, Year), None, "холодильник"),
        ("холодильник гарантия 2 года 50000", term(2, Year), None, "холодильник"),
        ("чайник 3000 гарантия на 6 мес", term(6, Month), None, "чайник"),
        ("fridge 900 warranty 2y", term(2, Year), None, "fridge"),
        ("fridge warranty for 18 months 900", term(18, Month), None, "fridge"),
        ("наушники 8000 возврат 14д", None, term(14, Day), "наушники"),
        ("headphones 80 return 14d", None, term(14, Day), "headphones"),
        ("headphones 80 return 2 weeks", None, term(2, Week), "headphones"),
        ("телевизор 40000 гарантия 3г возврат 30 дней", term(3, Year), term(30, Day), "телевизор"),
    ] {
        let reading = read(line);
        assert_eq!(reading.warranty, warranty, "{line}");
        assert_eq!(reading.return_term, return_term, "{line}");
        assert_eq!(reading.parsed.note, note, "{line}");
        assert!(reading.parsed.amount.is_some(), "{line}");
        assert!(reading.is_saveable(), "{line}");
    }
}

#[test]
fn theAmountIsNotTheCountOfTheTerm() {
    assert_eq!(read("гарантия 2г 12000").parsed.amount, Some(dec("12000")));
}

#[test]
fn theWordsOfTheTermAreGivenBack() {
    let reading = read("чайник 3000 гарантия 2г возврат 14д");
    assert_eq!(reading.warranty_phrase.as_deref(), Some("гарантия 2г"));
    assert_eq!(reading.return_phrase.as_deref(), Some("возврат 14д"));
}

#[test]
fn incompleteWordsStay() {
    for line in [
        "гарантия 250",
        "гарантия 250 кофе",
        "гарантия долго 250",
        "warranty 250",
        "возврат 14 250",
        "гарантия 2х 250",
        "гарантия 0д 250",
        "гарантия 99г 250",
        "return 5000d 250",
    ] {
        let reading = read(line);
        assert_eq!(reading.warranty, None, "{line}");
        assert_eq!(reading.return_term, None, "{line}");
    }
}

#[test]
fn aBareReturnIsStillARefund() {
    let reading = read("возврат наушники 8000");
    assert_eq!(reading.parsed.kind, TransactionKind::Refund);
    assert_eq!(reading.return_term, None);
    assert_eq!(reading.parsed.note, "наушники");
}

#[test]
fn aReturnTermDoesNotMakeARefund() {
    assert_eq!(read("наушники 8000 возврат 14д").parsed.kind, TransactionKind::Expense);
}

#[test]
fn parseLeavesTheWordsInTheNote() {
    let parsed = parse("чайник 3000 гарантия 2г");
    assert_eq!(parsed.amount, Some(dec("3000")));
    assert!(parsed.note.contains("гарантия"));
}

#[test]
fn theTimeAndTheCashbackStillWorkNextToTerms() {
    let reading = read("груша вчера в 18:09 325 кэшбек 9.76 гарантия 1г");
    assert_eq!(reading.warranty, term(1, TermUnit::Year));
    assert_eq!(reading.time_of_day, Some(TimeOfDay::new(18, 9)));
    assert_eq!(reading.cashback, Some(CashbackReading::Amount(dec("9.76"))));
    assert_eq!(reading.parsed.note, "груша");
}
