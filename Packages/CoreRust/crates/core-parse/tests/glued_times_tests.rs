//! Умножение буквой x, приклеенной к цифрам.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_parse::ExpressionEvaluator;

#[test]
fn evaluatesAGluedTimes() {
    for (text, expected) in [
        ("250x2", "500"),
        ("250X2", "500"),
        ("250\u{0445}2", "500"),
        ("250\u{0425}2", "500"),
        ("2,5x400", "1000"),
        ("1,500x2", "3000"),
        ("1500x3", "4500"),
        ("2x3x4", "24"),
        ("250x2+100", "600"),
    ] {
        assert_eq!(ExpressionEvaluator::evaluate(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn refusesALetterThatIsNotGlued() {
    for text in ["250x", "x2", "(250)x2", "250 x 2", "250x 2", "250 x2"] {
        assert!(ExpressionEvaluator::evaluate(text).is_err(), "{text}");
    }
}

#[test]
fn keepsTheSignAsTyped() {
    assert_eq!(ExpressionEvaluator::canonical("1500x3").as_deref(), Some("1,500x3"));
    assert_eq!(ExpressionEvaluator::canonical("250\u{0445}2").as_deref(), Some("250\u{0445}2"));
    assert_eq!(ExpressionEvaluator::canonical("2,5x400").as_deref(), Some("2.5x400"));
}

#[test]
fn aGluedTimesIsAFormula() {
    assert!(ExpressionEvaluator::is_formula("250x2"));
    assert!(ExpressionEvaluator::is_formula("250\u{0425}2"));
    assert!(!ExpressionEvaluator::is_formula("250"));
    assert!(!ExpressionEvaluator::is_formula("x2"));
}

#[test]
fn readsTheLine() {
    for (line, amount, expression, note) in [
        ("кофе 250x2", Some("500"), Some("250x2"), "кофе"),
        ("кофе 250\u{0445}2", Some("500"), Some("250\u{0445}2"), "кофе"),
        ("обед 2,5x400", Some("1000"), Some("2,5x400"), "обед"),
        ("билеты 1500x3", Some("4500"), Some("1500x3"), "билеты"),
        ("кофе 250x2 вчера", Some("500"), Some("250x2"), "кофе"),
        ("кофе 250 x 2", Some("250"), None, "кофе x 2"),
        ("кофе 250 \u{0445} 2", Some("250"), None, "кофе \u{0445} 2"),
        ("кофе 250x", None, None, "кофе 250x"),
        ("кофе x2 250", Some("250"), None, "кофе x2"),
    ] {
        let result = parse(line);
        assert_eq!(result.amount, amount.map(dec), "{line}");
        assert_eq!(result.amount_expression.as_deref(), expression, "{line}");
        assert_eq!(result.note, note, "{line}");
    }
}

#[test]
fn aGluedTokenBesideAPriceStaysInTheNote() {
    let board = parse("доска 20x30 1500");
    assert_eq!(board.amount, Some(dec("1500")));
    assert_eq!(board.amount_expression, None);
    assert_eq!(board.note, "доска 20x30");
    let screen = parse("монитор 1920x1080 25000");
    assert_eq!(screen.amount, Some(dec("25000")));
    assert_eq!(screen.note, "монитор 1920x1080");
}

#[test]
fn isPreviewed() {
    assert_eq!(parse("кофе 250x2").amount_to_preview().as_deref(), Some("250x2"));
}
