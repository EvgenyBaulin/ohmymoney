//! Правила разбора строки.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::kit::currency_catalog::CurrencyCatalog;
use core_kit::model::{DateProblem, ForWhom, ParsedRole, ParsedToken, ParserVocabulary, TransactionKind};
use core_kit::{CalendarContext, CurrencyCode, DateOnly, Zone};
use core_parse::InputLineParser;

#[test]
fn emptyLine() {
    let result = parse("   ");
    assert_eq!(result.amount, None);
    assert!(result.note.is_empty());
    assert!(result.tokens.is_empty());
    assert!(!result.is_saveable());
}

#[test]
fn collapsesSpaces() {
    let result = parse("  кофе   с   молоком    250  ");
    assert_eq!(result.note, "кофе с молоком");
    assert_eq!(result.amount, Some(dec("250")));
}

#[test]
fn plainNumberIsNotAnExpression() {
    assert_eq!(parse("кофе 250").amount_expression, None);
    assert_eq!(parse("кофе 1 250,50").amount_expression, None);
    assert_eq!(parse("кофе 2k").amount_expression, None);
    assert_eq!(parse("кофе (250)").amount_expression.as_deref(), Some("(250)"));
}

#[test]
fn brokenExpressionIsNotAnAmount() {
    let result = parse("кофе 12++");
    assert_eq!(result.amount, None);
    assert!(!result.is_saveable());
    assert_eq!(result.note, "кофе 12++");
}

#[test]
fn claimedWordsNeverReachTheNote() {
    let result = parse("торт 2 500 вчера в Пятёрочке для Ани День рождения тинек");
    assert_eq!(result.note, "торт");
    for fragment in ["вчера", "Пятёрочке", "Ани", "День", "рождения", "тинек", "500"]
    {
        assert!(!result.note.contains(fragment));
    }
}

#[test]
fn tokensCoverEveryRecognisedPart() {
    let result = parse("кофе 250 руб вчера в Пятёрочке");
    let roles: Vec<ParsedRole> = result.tokens.iter().map(|t| t.role).collect();
    assert_eq!(
        roles,
        vec![ParsedRole::Note, ParsedRole::Amount, ParsedRole::Currency, ParsedRole::Date, ParsedRole::Place]
    );
    let text_of = |role| result.tokens.iter().find(|t| t.role == role).map(|t| t.text.as_str());
    assert_eq!(text_of(ParsedRole::Amount), Some("250"));
    assert_eq!(text_of(ParsedRole::Currency), Some("руб"));
    assert_eq!(text_of(ParsedRole::Note), Some("кофе"));
}

#[test]
fn expressionKeepsItsToken() {
    let result = parse("такси (1000+600)/2");
    assert!(result.tokens.contains(&ParsedToken { role: ParsedRole::Amount, text: "(1000+600)/2".into() }));
    assert_eq!(result.amount_expression.as_deref(), Some("(1000+600)/2"));
    assert_eq!(result.amount, Some(dec("800")));
}

#[test]
fn leadingPlusMeansIncome() {
    assert_eq!(parse("+50000 зарплата").kind, TransactionKind::Income);
    assert_eq!(parse("+ 50000").kind, TransactionKind::Income);
    assert_eq!(parse("+ 50000").amount, Some(dec("50000")));
    assert!(parse("+ 50000").note.is_empty());
    assert_eq!(parse("50000 кофе").kind, TransactionKind::Expense);
}

#[test]
fn longestKindPhraseWins() {
    assert_eq!(parse("возврат 500").kind, TransactionKind::Refund);
    assert_eq!(parse("возврат денег 500").kind, TransactionKind::Reimbursement);
    assert!(parse("возврат денег 500").note.is_empty());
}

#[test]
fn dayAndMonthNeverLandInTheFuture() {
    assert_eq!(parse("кофе 250 18.09").date, Some(DateOnly::new(2026, 9, 18)));
    assert_eq!(parse("кофе 250 19.09").date, Some(DateOnly::new(2025, 9, 19)));
    assert_eq!(parse("кофе 250 01.01").date, Some(DateOnly::new(2026, 1, 1)));
    assert_eq!(parse("кофе 250 31.12").date, Some(DateOnly::new(2025, 12, 31)));
}

#[test]
fn aOneDigitMonthIsAFraction() {
    let milk = parse("молоко 1.5 90");
    assert_eq!(milk.date, None);
    assert_eq!(milk.amount, Some(dec("1.5")));
    assert_eq!(milk.note, "молоко 90");
    let petrol = parse("бензин 12.5 700");
    assert_eq!(petrol.date, None);
    assert_eq!(petrol.amount, Some(dec("12.5")));
    assert_eq!(parse("такси 450 1.09").date, Some(DateOnly::new(2026, 9, 1)));
    assert_eq!(parse("такси 450 01.09").date, Some(DateOnly::new(2026, 9, 1)));
    assert_eq!(parse("такси 450 1.9.2026").date, Some(DateOnly::new(2026, 9, 1)));
}

#[test]
fn leapDayOfAYearWithoutOneIsRefused() {
    let common = parse("кофе 250 29.02");
    assert_eq!(common.date, None);
    assert_eq!(common.date_problem, Some(DateProblem::NotInYear { day: 29, month: 2, year: 2026 }));
    let parser = parser();
    let day_before = parser.parse("кофе 250 29.02", DateOnly::new(2024, 2, 28), None);
    assert_eq!(day_before.date_problem, Some(DateProblem::NotInYear { day: 29, month: 2, year: 2023 }));
    let on_the_day = parser.parse("кофе 250 29.02", DateOnly::new(2024, 2, 29), None);
    assert_eq!(on_the_day.date, Some(DateOnly::new(2024, 2, 29)));
    assert_eq!(on_the_day.date_problem, None);
    let century = parser.parse("кофе 250 29.02", DateOnly::new(2103, 6, 1), None);
    assert_eq!(century.date_problem, Some(DateProblem::NotInYear { day: 29, month: 2, year: 2103 }));
    assert!(!century.is_saveable());
}

#[test]
fn aTwoDigitYearIsTheNearestOne() {
    assert_eq!(parse("кофе 250 12.09.99").date, Some(DateOnly::new(1999, 9, 12)));
    assert_eq!(parse("кофе 250 12.09.26").date, Some(DateOnly::new(2026, 9, 12)));
    assert_eq!(parse("кофе 250 01.01.00").date, Some(DateOnly::new(2000, 1, 1)));
    assert_eq!(parse("кофе 250 12.09.46").date, Some(DateOnly::new(2046, 9, 12)));
    assert_eq!(parse("кофе 250 12.09.47").date, Some(DateOnly::new(1947, 9, 12)));
    assert_eq!(parse("кофе 250 12.09.2046").date, Some(DateOnly::new(2046, 9, 12)));
    assert_eq!(parse("кофе 250 12.09.2099").date, None);
}

#[test]
fn impossibleDateIsRefused() {
    let result = parse("кофе 250 31.02");
    assert_eq!(result.date, None);
    assert_eq!(result.date_problem, Some(DateProblem::NoSuchDate { written: "31.02".into() }));
    assert_eq!(result.note, "кофе");
    assert!(!result.is_saveable());
}

#[test]
fn loneDayMonthIsAnAmount() {
    let lone = parse("кофе 12.09");
    assert_eq!(lone.date, None);
    assert_eq!(lone.amount, Some(dec("12.09")));
    let with_amount = parse("кофе 250 12.09");
    assert_eq!(with_amount.date, Some(DateOnly::new(2026, 9, 12)));
    assert_eq!(with_amount.amount, Some(dec("250")));
}

#[test]
fn theFirstNumberWins() {
    let result = parse("кофе 250 и чай 300");
    assert_eq!(result.amount, Some(dec("250")));
    assert_eq!(result.note, "кофе и чай 300");
}

#[test]
fn readsEveryCurrency() {
    for (line, code) in [
        ("кофе 250 RUB", "RUB"),
        ("кофе 250 рублей", "RUB"),
        ("кофе 250\u{20BD}", "RUB"),
        ("обед 30 USD", "USD"),
        ("обед 30 dollars", "USD"),
        ("обед $30", "USD"),
        ("билет 100 EUR", "EUR"),
        ("билет 100 евро", "EUR"),
        ("билет 100\u{20AC}", "EUR"),
        ("рынок 3000 KZT", "KZT"),
        ("рынок 3000 тенге", "KZT"),
        ("рынок 3000\u{20B8}", "KZT"),
        ("чай 50 CNY", "CNY"),
        ("чай 50 юаней", "CNY"),
        ("чай 50\u{00A5}", "CNY"),
        ("кофе 80 TRY", "TRY"),
        ("кофе 80 лир", "TRY"),
        ("кофе 80\u{20BA}", "TRY"),
        ("такси 40 AED", "AED"),
        ("такси 40 дирхамов", "AED"),
        ("вино 25 GEL", "GEL"),
        ("вино 25 лари", "GEL"),
        ("вино 25\u{20BE}", "GEL"),
        ("хачапури 900 AMD", "AMD"),
        ("хачапури 900 драмов", "AMD"),
        ("хачапури 900\u{058F}", "AMD"),
        ("пад тай 120 THB", "THB"),
        ("пад тай 120 бат", "THB"),
        ("пад тай 120\u{0E3F}", "THB"),
    ] {
        let result = parse(line);
        assert_eq!(result.currency.map(|c| c.code), Some(code.to_string()), "«{line}»");
        assert!(result.amount.is_some(), "«{line}»");
    }
}

#[test]
fn disabledCurrencyIsIgnored() {
    let narrow = ParserVocabulary { enabled_currencies: vec![CurrencyCode::rub()], ..ParserVocabulary::empty() };
    let parser = parser_with(narrow);
    let rubles = parser.parse("кофе 250 руб", today(), None);
    assert_eq!(rubles.currency, Some(CurrencyCode::rub()));
    let dollars = parser.parse("кофе 250 usd", today(), None);
    assert_eq!(dollars.currency, None);
    assert_eq!(dollars.note, "кофе usd");
    for (line, note) in [("кофе 250usd", "кофе usd"), ("кофе $250", "кофе $"), ("кофе 250$.", "кофе $")]
    {
        let glued = parser.parse(line, today(), None);
        assert_eq!(glued.currency, None, "«{line}»");
        assert_eq!(glued.amount, Some(dec("250")), "«{line}»");
        assert_eq!(glued.note, note, "«{line}»");
    }
    let rubles_glued = parser.parse("кофе 250р", today(), None);
    assert_eq!(rubles_glued.currency, Some(CurrencyCode::rub()));
    assert_eq!(rubles_glued.note, "кофе");
}

#[test]
fn worksWithoutAnyDictionary() {
    let parser = parser_with(ParserVocabulary::empty());
    let result = parser.parse("кофе 250 вчера в Пятёрочке", today(), None);
    assert_eq!(result.amount, Some(dec("250")));
    assert_eq!(result.date, Some(DateOnly::new(2026, 9, 17)));
    assert_eq!(result.unknown_place_name.as_deref(), Some("Пятёрочке"));
    assert_eq!(result.note, "кофе");
}

#[test]
fn timeZoneDoesNotMatter() {
    for identifier in ["UTC", "Europe/Moscow", "Pacific/Kiritimati", "America/Los_Angeles"] {
        let zone = Zone::from_identifier(identifier).expect("a zone");
        let parser = InputLineParser::new(vocabulary(), CalendarContext::in_zone(zone), CurrencyCatalog::empty(), "en");
        let result = parser.parse("кофе 250 позавчера", today(), None);
        assert_eq!(result.date, Some(DateOnly::new(2026, 9, 16)), "{identifier}");
        assert_eq!(result.amount, Some(dec("250")), "{identifier}");
    }
}

#[test]
fn bothLanguagesAtOnce() {
    let result = parse("coffee 250 вчера at Starbucks для Ани");
    assert_eq!(result.amount, Some(dec("250")));
    assert_eq!(result.date, Some(DateOnly::new(2026, 9, 17)));
    assert_eq!(result.place_id, Some(starbucks()));
    assert_eq!(result.person_id, Some(anya()));
    assert_eq!(result.note, "coffee");
}

#[test]
fn unknownPersonIsKept() {
    let result = parse("обед 700 для Пети");
    assert_eq!(result.unknown_person_name.as_deref(), Some("Пети"));
    assert_eq!(result.person_id, None);
    assert_eq!(result.for_whom, Some(ForWhom::Other));
}

#[test]
fn numberIsNeverAName() {
    let result = parse("подарок для 3000");
    assert_eq!(result.unknown_person_name, None);
    assert_eq!(result.amount, Some(dec("3000")));
    assert_eq!(result.note, "подарок для");
}
