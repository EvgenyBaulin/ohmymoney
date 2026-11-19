//! Entry words in every language, and their boundaries.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeSet;

use common::*;
use core_kit::kit::currency_catalog::CurrencyCatalog;
use core_kit::kit::starter_language::StarterLanguage;
use core_kit::model::{ParsedRole, ParserVocabulary, TransactionKind};
use core_kit::{CalendarContext, CurrencyCode, DateOnly, Decimal, Uuid};
use core_parse::InputLineParser;
use core_parse::entry_language::EntryLanguageWords;

fn the_day() -> DateOnly {
    DateOnly::new(2026, 11, 9)
}

fn account_a() -> Uuid {
    id("01")
}
fn account_b() -> Uuid {
    id("02")
}
fn debt() -> Uuid {
    id("03")
}
fn goal() -> Uuid {
    id("04")
}

fn language_parser(language: StarterLanguage) -> InputLineParser {
    let code = EntryLanguageWords::of(language).map_or("EUR", |w| w.currency_code);
    let vocabulary = ParserVocabulary {
        payment_methods: vec![entry(account_a(), "Alpha", &[]), entry(account_b(), "Beta", &[])],
        goals: vec![entry(goal(), "Holiday", &[])],
        debts: vec![entry(debt(), "Mortgage", &[])],
        enabled_currencies: vec![CurrencyCode::new(code)],
        ..ParserVocabulary::default()
    };
    InputLineParser::new(vocabulary, CalendarContext::utc(), CurrencyCatalog::empty(), language.raw_value())
}

fn days_from(offset: i64) -> Option<DateOnly> {
    Some(CalendarContext::utc().adding_days(offset, the_day()))
}

#[test]
fn datesTypesAndAmounts() {
    for &language in StarterLanguage::ALL {
        let parser = language_parser(language);
        let Some(words) = EntryLanguageWords::of(language) else {
            let date = if language == StarterLanguage::Ru { "вчера" } else { "yesterday" };
            let kind = if language == StarterLanguage::Ru { "зарплата" } else { "salary" };
            let parsed = parser.parse(&format!("{date} {kind} 250"), the_day(), None);
            assert_eq!(parsed.date, days_from(-1), "{language:?}");
            assert_eq!(parsed.kind, TransactionKind::Income, "{language:?}");
            assert_eq!(parsed.amount, Some(dec("250")), "{language:?}");
            assert!(parsed.note.is_empty(), "{language:?}");
            continue;
        };
        for (text, offset) in [(words.today, 0), (words.yesterday, -1), (words.day_before_yesterday, -2)] {
            for date in EntryLanguageWords::alternatives(text) {
                let parsed = parser.parse(&format!("{date} 1 250,50"), the_day(), None);
                assert_eq!(parsed.date, days_from(offset), "{language:?} {date}");
                assert_eq!(parsed.amount, Some(dec("1250.50")), "{language:?} {date}");
                assert!(parsed.note.is_empty(), "{language:?} {date}");
            }
        }
        for (text, kind) in [
            (words.income, TransactionKind::Income),
            (words.salary, TransactionKind::Income),
            (words.expense, TransactionKind::Expense),
            (words.refund, TransactionKind::Refund),
            (words.reimbursement, TransactionKind::Reimbursement),
        ] {
            for word in EntryLanguageWords::alternatives(text) {
                let line = format!("{word} 250");
                let parsed = parser.parse(&line, the_day(), None);
                assert_eq!(parsed.kind, kind, "{language:?} {word}");
                assert_eq!(parsed.amount, Some(dec("250")), "{language:?} {word}");
                assert!(parsed.note.is_empty(), "{language:?} {word}");
                assert_eq!(parser.read(&line, the_day(), None).parsed, parsed, "{language:?} {word}");
            }
        }
        for word in EntryLanguageWords::alternatives(words.thousand) {
            let spaced = parser.parse(&format!("2 {word}"), the_day(), None);
            assert_eq!(spaced.amount, Some(dec("2000")), "{language:?} {word}");
            assert!(spaced.note.is_empty(), "{language:?} {word}");
            assert_eq!(parser.parse(&format!("2{word}"), the_day(), None).amount, Some(dec("2000")), "{word}");
        }
        for word in EntryLanguageWords::alternatives(words.currency) {
            let parsed = parser.parse(&format!("250 {word}"), the_day(), None);
            assert_eq!(parsed.currency, Some(CurrencyCode::new(words.currency_code)), "{language:?} {word}");
            assert_eq!(parsed.amount, Some(dec("250")), "{language:?} {word}");
        }
    }
}

#[test]
fn transferDebtAndGoal() {
    for &language in StarterLanguage::ALL {
        let words = EntryLanguageWords::of(language);
        let parser = language_parser(language);
        let transfer = words.map(|w| w.transfer).unwrap_or(if language == StarterLanguage::Ru {
            "перевод"
        } else {
            "transfer"
        });
        for word in EntryLanguageWords::alternatives(transfer) {
            let parsed = parser.parse(&format!("{word} Alpha Beta 250"), the_day(), None);
            let reading = parsed.transfer.clone().unwrap_or_default();
            assert_eq!(reading.from_account_id, Some(account_a()), "{language:?} {word}");
            assert_eq!(reading.to_account_id, Some(account_b()), "{language:?} {word}");
            assert_eq!(parsed.amount, Some(dec("250")), "{language:?} {word}");
            assert!(parsed.note.is_empty(), "{language:?} {word}");
            let from = EntryLanguageWords::alternatives(words.map_or("from", |w| w.from))[0].clone();
            let to = EntryLanguageWords::alternatives(words.map_or("to", |w| w.to))[0].clone();
            let reversed = parser.parse(&format!("{word} {to} Beta {from} Alpha 250"), the_day(), None);
            let reading = reversed.transfer.unwrap_or_default();
            assert_eq!(reading.from_account_id, Some(account_a()), "{language:?} {word} reversed");
            assert_eq!(reading.to_account_id, Some(account_b()), "{language:?} {word} reversed");
        }
        for word in EntryLanguageWords::alternatives(words.map_or("debt", |w| w.debt)) {
            let parsed = parser.parse(&format!("{word} Mortgage 250"), the_day(), None);
            assert_eq!(parsed.debt_id, Some(debt()), "{language:?} {word}");
            assert!(parsed.note.is_empty(), "{language:?} {word}");
        }
        for word in EntryLanguageWords::alternatives(words.map_or("goal", |w| w.goal)) {
            let parsed = parser.parse(&format!("{word} Holiday 250"), the_day(), None);
            assert_eq!(parsed.goal_id, Some(goal()), "{language:?} {word}");
            assert!(parsed.note.is_empty(), "{language:?} {word}");
        }
    }
}

#[test]
fn localDigits() {
    for language in ["ar", "hi", "th", "zh-Hans"] {
        let parser = language_parser(StarterLanguage::from_identifier(language));
        for amount in ["١٬٢٥٠٫٥٠", "۱۲۵۰٫۵۰", "१२५०.५०", "๑๒๕๐.๕๐", "１２５０.５０"]
        {
            let parsed = parser.parse(amount, the_day(), None);
            assert_eq!(parsed.amount, Some(dec("1250.50")), "{language} {amount}");
            assert!(parsed.note.is_empty(), "{language} {amount}");
        }
    }
}

#[test]
fn independentExamples() {
    for (language, line) in [
        ("uk", "вчора дохід 250"),
        ("be", "учора даход 250"),
        ("kk", "кеше кіріс 250"),
        ("uz", "kecha daromad 250"),
        ("ky", "кечээ киреше 250"),
        ("tg", "дирӯз даромад 250"),
        ("hy", "երեկ եկամուտ 250"),
        ("ka", "გუშინ შემოსავალი 250"),
        ("az", "dünən gəlir 250"),
        ("de", "gestern einkommen 250"),
        ("fr", "hier revenu 250"),
        ("es", "ayer ingreso 250"),
        ("it", "ieri entrata 250"),
        ("pt-PT", "ontem rendimento 250"),
        ("pl", "wczoraj dochód 250"),
        ("cs", "včera příjem 250"),
        ("nl", "gisteren inkomen 250"),
        ("tr", "dün gelir 250"),
        ("zh-Hans", "昨天收入250"),
        ("zh-Hant", "昨天收入250"),
        ("ja", "昨日収入250"),
        ("ko", "어제수입250"),
        ("vi", "hôm qua thu nhập 250"),
        ("id", "kemarin pendapatan 250"),
        ("th", "เมื่อวานรายได้250"),
        ("hi", "कल आय २५०"),
        ("pt-BR", "ontem renda 250"),
        ("ar", "أمس دخل ٢٥٠"),
        ("he", "אתמול הכנסה 250"),
        ("ru", "вчера доход 250"),
        ("en", "yesterday income 250"),
    ] {
        let parsed = language_parser(StarterLanguage::from_identifier(language)).parse(line, the_day(), None);
        assert_eq!(parsed.kind, TransactionKind::Income, "{language}");
        assert_eq!(parsed.date, days_from(-1), "{language}");
        assert_eq!(parsed.amount, Some(dec("250")), "{language}");
        assert!(parsed.note.is_empty(), "{language}");
    }
}

#[test]
fn bilingualCompatibilityAndIsolation() {
    let lines: Vec<String> =
        common::line_tables::russian().into_iter().chain(common::line_tables::english()).map(|c| c.line).collect();
    let original = parser();
    for line in &lines {
        for language in ["ru", "en", "en-US", "ru_RU", "unknown"] {
            let other = InputLineParser::new(vocabulary(), CalendarContext::utc(), CurrencyCatalog::empty(), language);
            assert_eq!(other.parse(line, today(), None), original.parse(line, today(), None), "{line} {language}");
            assert_eq!(other.read(line, today(), None), original.read(line, today(), None), "{line} {language}");
        }
    }
    assert_eq!(original.parse("gestern gehalt 250", the_day(), None).note, "gestern gehalt");
    assert_eq!(EntryLanguageWords::all().len(), 29);
    let keys: BTreeSet<&str> = EntryLanguageWords::all().iter().map(|(l, _)| l.raw_value()).collect();
    let expected: BTreeSet<&str> = StarterLanguage::ALL
        .iter()
        .filter(|l| **l != StarterLanguage::Ru && **l != StarterLanguage::En)
        .map(|l| l.raw_value())
        .collect();
    assert_eq!(keys, expected);
}

// Localized entry boundaries.

#[test]
fn amountsKeepTheirOriginalSpelling() {
    for (language, line, amount) in [("ar", "٢٥٠", Decimal::from(250)), ("de", "2 tausend", Decimal::from(2000))] {
        let parsed =
            InputLineParser::new(ParserVocabulary::empty(), CalendarContext::utc(), CurrencyCatalog::empty(), language)
                .parse(line, the_day(), None);
        assert_eq!(parsed.amount, Some(amount), "{language}");
        assert_eq!(parsed.tokens.iter().find(|t| t.role == ParsedRole::Amount).map(|t| t.text.as_str()), Some(line));
    }
}

#[test]
fn compactKnownNamesWinOverKeywords() {
    let account = id("01");
    for (language, name) in [("ja", "給与口座"), ("zh-Hans", "工资卡"), ("th", "เงินเดือนบัญชี")]
    {
        let vocabulary =
            ParserVocabulary { payment_methods: vec![entry(account, name, &[])], ..ParserVocabulary::default() };
        let parser = InputLineParser::new(vocabulary, CalendarContext::utc(), CurrencyCatalog::empty(), language);
        let parsed = parser.parse(&format!("{name}250"), the_day(), None);
        assert_eq!(parsed.payment_method_id, Some(account), "{language}");
        assert_eq!(parsed.kind, TransactionKind::Expense, "{language}");
        assert_eq!(parsed.amount, Some(dec("250")), "{language}");
        assert!(parsed.note.is_empty(), "{language}");
    }
}
