//! Суммы, набранные руками: запятая тысяч и точка дроби.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::model::AmountProblem;
use core_kit::{CoreError, DateOnly};
use core_parse::ExpressionEvaluator;

#[test]
fn evaluatesEveryExample() {
    for (text, expected) in [
        ("1,5", "1.5"),
        ("1,50", "1.5"),
        ("1,500", "1500"),
        ("12,345", "12345"),
        ("100,200", "100200"),
        ("0,500", "0.5"),
        ("1,234,567", "1234567"),
        ("1 234,56", "1234.56"),
        ("1.234,56", "1234.56"),
        ("1234.5", "1234.5"),
        ("250,00", "250"),
        ("1500,5", "1500.5"),
        ("1.500", "1.5"),
        ("2,5k", "2500"),
        ("2,500k", "2500"),
        ("1,500+2,50", "1502.5"),
        ("2k", "2000"),
        ("(1000+600)/2", "800"),
        ("3000\u{00F7}4", "750"),
    ] {
        assert_eq!(ExpressionEvaluator::evaluate(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn rewritesAFormulaCanonically() {
    for (text, canonical) in [
        ("1500,5+2,50", "1,500.5+2.50"),
        ("(1 000+600)/2", "(1,000+600)/2"),
        ("(1000 + 600) / 2", "(1,000 + 600) / 2"),
        ("2,5k+500", "2.5k+500"),
        ("2,5\u{043A}", "2.5\u{043A}"),
        ("1.234,56\u{00D7}2", "1,234.56\u{00D7}2"),
        ("+1000+500", "+1,000+500"),
        ("3000\u{00F7}4", "3,000\u{00F7}4"),
        ("0,500+,5", "0.500+0.5"),
        ("1,500", "1,500"),
    ] {
        assert_eq!(ExpressionEvaluator::canonical(text).as_deref(), Some(canonical), "{text}");
        assert_eq!(ExpressionEvaluator::evaluate(canonical), ExpressionEvaluator::evaluate(text), "{text}");
    }
}

#[test]
fn garbageHasNoCanonicalForm() {
    assert_eq!(ExpressionEvaluator::canonical("12abc"), None);
    assert_eq!(ExpressionEvaluator::canonical("1,2.3"), None);
}

fn preview(line: &str) -> Option<String> {
    parse(line).amount_to_preview()
}

#[test]
fn theLineReadsACommaOfThousands() {
    let thousands = parse("кофе 1,500");
    assert_eq!(thousands.amount, Some(dec("1500")));
    assert_eq!(thousands.note, "кофе");
    assert_eq!(thousands.amount_to_preview(), None);
    let decimal = parse("кофе 1500,5");
    assert_eq!(decimal.amount, Some(dec("1500.5")));
    assert_eq!(decimal.amount_canonical_text.as_deref(), Some("1,500.5"));
    assert_eq!(decimal.amount_to_preview().as_deref(), Some("1500,5"));
    assert_eq!(parse("кофе 1.500").amount, Some(dec("1.5")));
    assert_eq!(preview("кофе 1.500").as_deref(), Some("1.500"));
    assert_eq!(preview("обед 15.000").as_deref(), Some("15.000"));
    assert_eq!(preview("кофе 0.500"), None);
    assert_eq!(preview("кофе 1.50"), None);
    assert_eq!(parse("кофе 0,500").amount, Some(dec("0.5")));
    assert_eq!(preview("кофе 0,500").as_deref(), Some("0,500"));
    assert_eq!(parse("кофе 2,5k").amount, Some(dec("2500")));
    assert_eq!(preview("кофе 2,5k").as_deref(), Some("2,5k"));
    assert_eq!(preview("ремонт 1 250 000").as_deref(), Some("1 250 000"));
    assert_eq!(preview("ремонт 1,250,000"), None);
    assert_eq!(preview("кофе 250"), None);
    assert_eq!(preview("+500 кэшбэк"), None);
    assert_eq!(preview("+50000 зарплата").as_deref(), Some("+50000"));
}

#[test]
fn aFormulaOfTheLine() {
    let formula = parse("такси 1,500+2,50");
    assert_eq!(formula.amount, Some(dec("1502.5")));
    assert_eq!(formula.amount_expression.as_deref(), Some("1,500+2,50"));
    assert_eq!(formula.amount_canonical_text.as_deref(), Some("1,500+2.50"));
    assert_eq!(formula.amount_to_preview().as_deref(), Some("1,500+2,50"));
}

#[test]
fn aNumberTooLongForADecimalIsTooLarge() {
    let nines = "9".repeat(200);
    let line = parse(&format!("кофе {nines}"));
    assert_eq!(line.amount, None);
    assert_eq!(line.amount_problem, Some(AmountProblem::TooLarge));
    assert_eq!(line.amount_to_preview(), None);
    assert_eq!(ExpressionEvaluator::evaluate(&nines), Err(CoreError::AmountOutOfRange));
    assert_eq!(ExpressionEvaluator::evaluate(&format!("{nines}+1")), Err(CoreError::AmountOutOfRange));
    assert_eq!(ExpressionEvaluator::canonical(&nines), None);
}

#[test]
fn whatStaysAsItWas() {
    let milk = parse("молоко 1,5 120");
    assert_eq!(milk.amount, Some(dec("1.5")));
    assert_eq!(milk.note, "молоко 120");
    let dated = parse("такси 450 12.09");
    assert_eq!(dated.amount, Some(dec("450")));
    assert_eq!(dated.date, Some(DateOnly::new(2026, 9, 12)));
    let october = parse("кофе 10.10 250");
    assert_eq!(october.amount, Some(dec("250")));
    assert_eq!(october.date, Some(DateOnly::new(2025, 10, 10)));
    assert_eq!(parse("кофе 12.09").amount, Some(dec("12.09")));
    assert_eq!(parse("кофе 2к").amount, Some(dec("2000")));
}
