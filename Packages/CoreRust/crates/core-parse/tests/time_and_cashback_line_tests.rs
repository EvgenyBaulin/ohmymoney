//! The time of day and the cashback in the entry line.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::DateOnly;
use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::model::{ParsedRole, ParsedToken, ParserVocabulary, TransactionKind};
use core_parse::{CashbackReading, InputLineReading};

fn read(line: &str) -> InputLineReading {
    parser().read(line, today(), None)
}

fn yesterday() -> Option<DateOnly> {
    Some(DateOnly::new(2026, 9, 17))
}

#[test]
fn theOwnersLine() {
    let reading = read("груша вчера в 18:09 325 кэшбек 9.76");
    assert_eq!(reading.parsed.amount, Some(dec("325")));
    assert_eq!(reading.parsed.date, yesterday());
    assert_eq!(reading.time_of_day, Some(TimeOfDay::new(18, 9)));
    assert_eq!(reading.cashback, Some(CashbackReading::Amount(dec("9.76"))));
    assert_eq!(reading.parsed.note, "груша");
    assert_eq!(reading.time_problem, None);
    assert!(reading.is_saveable());
    assert_eq!(reading.time_phrase.as_deref(), Some("в 18:09"));
    assert_eq!(reading.cashback_phrase.as_deref(), Some("кэшбек 9.76"));
}

#[test]
fn aTimeOfDayIsRead() {
    let today = Some(DateOnly::new(2026, 9, 18));
    for (line, hour, minute, amount, date, note) in [
        ("кофе вчера в 18:09 250", 18, 9, "250", yesterday(), "кофе"),
        ("кофе в 9:30 250", 9, 30, "250", None, "кофе"),
        ("кофе 18:09 250", 18, 9, "250", None, "кофе"),
        ("кофе 250 сегодня в 07:05", 7, 5, "250", today, "кофе"),
        ("обед 12.09 в 13:45 900", 13, 45, "900", Some(DateOnly::new(2026, 9, 12)), "обед"),
        ("обед 500 в 12:30", 12, 30, "500", None, "обед"),
        ("coffee yesterday at 6:09pm 250", 18, 9, "250", yesterday(), "coffee"),
        ("coffee at 18:09 250", 18, 9, "250", None, "coffee"),
        ("coffee 250 at 9am", 9, 0, "250", None, "coffee"),
        ("taxi 700 at 11:45pm", 23, 45, "700", None, "taxi"),
        ("taxi 700 at 12am", 0, 0, "700", None, "taxi"),
        ("lunch today 12pm 900", 12, 0, "900", today, "lunch"),
        ("taxi 700 at 6:30 pm", 18, 30, "700", None, "taxi"),
        ("кофе 0:00 250", 0, 0, "250", None, "кофе"),
        ("кофе 23:59, 250", 23, 59, "250", None, "кофе"),
    ] {
        let reading = read(line);
        assert_eq!(reading.time_of_day, Some(TimeOfDay::new(hour, minute)), "{line}");
        assert_eq!(reading.time_problem, None, "{line}");
        assert_eq!(reading.parsed.amount, Some(dec(amount)), "{line}");
        assert_eq!(reading.parsed.date, date, "{line}");
        assert_eq!(reading.parsed.note, note, "{line}");
    }
}

#[test]
fn aTimeIsNeverTheAmount() {
    let alone = read("кофе в 18:09");
    assert_eq!(alone.time_of_day, Some(TimeOfDay::new(18, 9)));
    assert_eq!(alone.parsed.amount, None);
    assert_eq!(alone.parsed.note, "кофе");
    assert!(!alone.is_saveable());
    let first = read("18:09 кофе 250");
    assert_eq!(first.parsed.amount, Some(dec("250")));
    assert_eq!(first.time_of_day, Some(TimeOfDay::new(18, 9)));
}

#[test]
fn anImpossibleTimeIsRefused() {
    for (line, written) in [
        ("кофе 250 в 25:00", "25:00"),
        ("кофе 18:61 250", "18:61"),
        ("кофе 24:00 250", "24:00"),
        ("taxi 700 at 13pm", "13pm"),
        ("taxi 700 at 0am", "0am"),
        ("taxi 700 at 11:75pm", "11:75pm"),
    ] {
        let reading = read(line);
        assert_eq!(reading.time_of_day, None, "{line}");
        assert_eq!(reading.time_problem.as_deref(), Some(written), "{line}");
        assert!(!reading.is_saveable(), "{line}");
        assert!(reading.parsed.amount.is_some(), "{line}");
        assert!(!reading.parsed.note.contains(written), "{line}");
    }
}

#[test]
fn notATime() {
    for (line, note) in
        [("кофе 2:1 250", "кофе 2:1"), ("кофе 18:09:30 250", "кофе 18:09:30"), ("кофе 180:09 250", "кофе 180:09")]
    {
        let reading = read(line);
        assert_eq!(reading.time_of_day, None, "{line}");
        assert_eq!(reading.time_problem, None, "{line}");
        assert_eq!(reading.parsed.note, note, "{line}");
    }
}

#[test]
fn aPlaceAndATime() {
    let reading = read("кофе в Пятёрочке в 18:09 250");
    assert_eq!(reading.parsed.place_id, Some(pyaterochka()));
    assert_eq!(reading.time_of_day, Some(TimeOfDay::new(18, 9)));
    assert_eq!(reading.parsed.note, "кофе");
    let unknown = read("кофе в 18:09 в Кофемании 250");
    assert_eq!(unknown.parsed.unknown_place_name.as_deref(), Some("Кофемании"));
    assert_eq!(unknown.time_of_day, Some(TimeOfDay::new(18, 9)));
}

#[test]
fn theTimeToken() {
    let reading = read("кофе в 18:09 250");
    assert!(reading.parsed.tokens.contains(&ParsedToken { role: ParsedRole::Date, text: "в 18:09".into() }));
}

#[test]
fn theCashbackIsRead() {
    use CashbackReading::{Amount, Percent};
    for (line, cashback, amount, note) in [
        ("груша 325 кэшбек 9.76", Amount(dec("9.76")), "325", "груша"),
        ("груша 325 кэшбэк 9,76", Amount(dec("9.76")), "325", "груша"),
        ("кешбек 10 груша 325", Amount(dec("10")), "325", "груша"),
        ("кешбэк: 10, груша 325", Amount(dec("10")), "325", "груша"),
        ("pear 325 cashback 9.76", Amount(dec("9.76")), "325", "pear"),
        ("телевизор 45000 кэшбэк 1,350", Amount(dec("1350")), "45000", "телевизор"),
        ("телевизор 45000 кэшбэк 1,5к", Amount(dec("1500")), "45000", "телевизор"),
        ("груша 325 кэшбек 3%", Percent(dec("3")), "325", "груша"),
        ("груша 325 кэшбек 1,5 %", Percent(dec("1.5")), "325", "груша"),
        ("pear 325 cashback 5 percent", Percent(dec("5")), "325", "pear"),
        ("груша 325 кэшбек 7 процентов", Percent(dec("7")), "325", "груша"),
        ("кэшбек 5% груша 325", Percent(dec("5")), "325", "груша"),
        ("груша 325 кэшбек 3.10", Amount(dec("3.10")), "325", "груша"),
    ] {
        let reading = read(line);
        assert_eq!(reading.cashback, Some(cashback), "{line}");
        assert_eq!(reading.parsed.amount, Some(dec(amount)), "{line}");
        assert_eq!(reading.parsed.note, note, "{line}");
        assert_eq!(reading.parsed.date, None, "{line}");
    }
}

#[test]
fn cashBackInTwoWords() {
    let bare = parser_with(ParserVocabulary::empty()).read("pear 325 cash back 9.76", today(), None);
    assert_eq!(bare.cashback, Some(CashbackReading::Amount(dec("9.76"))));
    assert_eq!(bare.parsed.amount, Some(dec("325")));
    assert_eq!(bare.parsed.note, "pear");
    let with_cash = read("pear 325 cash back 9.76");
    assert_eq!(with_cash.parsed.payment_method_id, Some(cash()));
    assert_eq!(with_cash.cashback, None);
    assert_eq!(with_cash.parsed.amount, Some(dec("325")));
}

#[test]
fn theWordAloneStays() {
    for (line, note) in [
        ("груша 325 кэшбек", "груша кэшбек"),
        ("кэшбек груша 325", "кэшбек груша"),
        ("pear 325 cashback", "pear cashback"),
    ] {
        let reading = read(line);
        assert_eq!(reading.cashback, None, "{line}");
        assert_eq!(reading.parsed.amount, Some(dec("325")), "{line}");
        assert_eq!(reading.parsed.note, note, "{line}");
    }
}

#[test]
fn theOnlyNumberIsTheAmount() {
    let alone = read("кэшбэк 250");
    assert_eq!(alone.cashback, None);
    assert_eq!(alone.parsed.amount, Some(dec("250")));
    assert_eq!(alone.parsed.note, "кэшбэк");
    let signed = read("кэшбэк +250");
    assert_eq!(signed.cashback, None);
    assert_eq!(signed.parsed.kind, TransactionKind::Income);
    assert_eq!(signed.parsed.amount, Some(dec("250")));
    let glued = read("+кэшбэк 250 вчера");
    assert_eq!(glued.cashback, None);
    assert_eq!(glued.parsed.kind, TransactionKind::Income);
    assert_eq!(glued.parsed.amount, Some(dec("250")));
}

#[test]
fn incomeHasNoCashback() {
    let income = read("+ зарплата 100000 кэшбэк 50");
    assert_eq!(income.cashback, None);
    assert_eq!(income.parsed.amount, Some(dec("100000")));
    let panel = parser().read("кэшбэк 50 сбер 300", today(), Some(TransactionKind::Income));
    assert_eq!(panel.cashback, None);
}

#[test]
fn anImpossibleCashbackIsNotRead() {
    for (line, note) in [
        ("груша 325 кэшбек 0", "груша кэшбек 0"),
        ("груша 325 кэшбек 150%", "груша кэшбек 150%"),
        ("груша 325 кэшбек -5", "груша кэшбек -5"),
    ] {
        let reading = read(line);
        assert_eq!(reading.cashback, None, "{line}");
        assert_eq!(reading.parsed.amount, Some(dec("325")), "{line}");
        assert_eq!(reading.parsed.note, note, "{line}");
    }
}

#[test]
fn togetherInEnglish() {
    let reading = read("pear yesterday at 6:09pm 325 cashback 9.76");
    assert_eq!(reading.parsed.amount, Some(dec("325")));
    assert_eq!(reading.parsed.date, yesterday());
    assert_eq!(reading.time_of_day, Some(TimeOfDay::new(18, 9)));
    assert_eq!(reading.cashback, Some(CashbackReading::Amount(dec("9.76"))));
    assert_eq!(reading.parsed.note, "pear");
}

#[test]
fn parseIsUnchanged() {
    let parsed = parse("груша вчера в 18:09 325 кэшбек 9.76");
    assert_eq!(parsed.amount, Some(dec("325")));
    assert_eq!(parsed.note, "груша в 18:09 кэшбек 9.76");
    assert_eq!(read("груша 325").parsed, parse("груша 325"));
}
