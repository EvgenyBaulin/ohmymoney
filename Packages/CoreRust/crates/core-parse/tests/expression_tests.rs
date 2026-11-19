//! Выражения в строке суммы и границы их вычисления.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::{AmountE4, CoreError, Decimal};
use core_parse::ExpressionEvaluator;
use core_parse::expression::MAX_DEPTH;

fn eval(text: &str) -> Result<Decimal, CoreError> {
    ExpressionEvaluator::evaluate(text)
}

fn malformed(position: i64) -> CoreError {
    CoreError::MalformedExpression { position }
}

#[test]
fn evaluates() {
    for (text, expected) in [
        ("120+80.5+45", "245.5"),
        ("(1000+600)/2", "800"),
        ("3000\u{00F7}4", "750"),
        ("1500\u{00D7}3\u{2212}2000", "2500"),
        ("2+2*2", "6"),
        ("(2+2)*2", "8"),
        ("2+2\u{00D7}2", "6"),
        ("10-2-3", "5"),
        ("100/4/5", "5"),
        ("((1+2))*3", "9"),
        ("2*(3+4)-5", "9"),
        ("1000\u{00D7}2\u{00F7}4", "500"),
        ("-5+10", "5"),
        ("\u{2212}5+10", "5"),
        ("+50000", "50000"),
        ("10*-2", "-20"),
        ("-(2+3)", "-5"),
        ("250", "250"),
        ("  250  ", "250"),
        ("1 250,50", "1250.5"),
        ("1,250.50", "1250.5"),
        ("1.250,50", "1250.5"),
        ("1\u{00A0}250,50", "1250.5"),
        ("1 250 000", "1250000"),
        ("0,5*4", "2"),
        (",5+,5", "1"),
        ("2k", "2000"),
        ("2\u{043A}", "2000"),
        ("2.5k", "2500"),
        ("2,5\u{041A}", "2500"),
        ("2k+500", "2500"),
        ("10/3", "3.3333"),
        ("1 250,50+0,5", "1251"),
    ] {
        assert_eq!(eval(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn rejects() {
    for (text, expected) in [
        ("", CoreError::EmptyInput),
        ("   ", CoreError::EmptyInput),
        ("1/0", CoreError::DivisionByZero),
        ("10/(5-5)", CoreError::DivisionByZero),
        ("10\u{00F7}0", CoreError::DivisionByZero),
        ("abc", malformed(0)),
        (")", malformed(0)),
        ("1.2.3", malformed(0)),
        ("2+", malformed(2)),
        ("(1+2", malformed(4)),
        ("5 5", malformed(2)),
        ("1**2", malformed(2)),
        ("12 34 abc", malformed(6)),
        ("2,5 300", malformed(4)),
        ("2.5 300", malformed(4)),
        ("1 250,50 000", malformed(9)),
    ] {
        assert_eq!(eval(text), Err(expected), "{text}");
    }
}

#[test]
fn commaBeforeKIsDecimal() {
    for (text, expected) in [
        ("1,500\u{043A}", "1500"),
        ("1,500k", "1500"),
        ("1,500K", "1500"),
        ("1,500\u{041A}", "1500"),
        ("12,345\u{043A}", "12345"),
        ("100,200\u{041A}", "100200"),
        ("2,5\u{043A}", "2500"),
        ("0,500\u{043A}", "500"),
        ("1,500,000\u{043A}", "1500000000"),
        ("1.234,5\u{043A}", "1234500"),
        ("1,234.5k", "1234500"),
        ("1,500", "1500"),
        ("1,500\u{043A}+250", "1750"),
    ] {
        assert_eq!(eval(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn canonicalBeforeK() {
    assert_eq!(ExpressionEvaluator::canonical("1,500\u{043A}").as_deref(), Some("1.500\u{043A}"));
    assert_eq!(ExpressionEvaluator::canonical("12,345k").as_deref(), Some("12.345k"));
    assert_eq!(ExpressionEvaluator::canonical("1500\u{043A}").as_deref(), Some("1500\u{043A}"));
    assert_eq!(ExpressionEvaluator::canonical("1 234k").as_deref(), Some("1234k"));
    assert_eq!(ExpressionEvaluator::canonical("1234567k").as_deref(), Some("1,234,567k"));
    assert_eq!(ExpressionEvaluator::canonical("1234,5k").as_deref(), Some("1,234.5k"));
    assert_eq!(eval("1234k"), Ok(Decimal::from(1_234_000)));
}

#[test]
fn tellsFormulaFromNumber() {
    assert!(ExpressionEvaluator::is_formula("120+80.5+45"));
    assert!(ExpressionEvaluator::is_formula("(1000+600)/2"));
    assert!(ExpressionEvaluator::is_formula("1500\u{00D7}3\u{2212}2000"));
    assert!(!ExpressionEvaluator::is_formula("250"));
    assert!(!ExpressionEvaluator::is_formula("+50000"));
    assert!(!ExpressionEvaluator::is_formula("-250"));
    assert!(!ExpressionEvaluator::is_formula("1 250,50"));
    assert!(!ExpressionEvaluator::is_formula("2k"));
}

// Границы вычисления выражений.

fn huge() -> String {
    "9".repeat(38)
}

#[test]
fn overflowIsRejected() {
    let h = huge();
    assert_eq!(eval(&format!("{h}*{h}*{h}*{h}")), Err(CoreError::AmountOutOfRange));
}

#[test]
fn aResultBiggerThanMoneyIsRejected() {
    let h = huge();
    assert_eq!(eval(&format!("{h}*{h}")), Err(CoreError::AmountOutOfRange));
    assert_eq!(eval("1000000000000000"), Err(CoreError::AmountOutOfRange));
    assert_eq!(eval("-1000000000000000"), Err(CoreError::AmountOutOfRange));
}

#[test]
fn theLargestAcceptedAmountStillWorks() {
    let limit = eval("1 000 000 000 000").unwrap();
    assert_eq!(limit, ExpressionEvaluator::max_magnitude());
    assert_eq!(AmountE4::from_decimal(limit), Ok(AmountE4::INPUT_LIMIT));
    assert_eq!(eval("999999999999,9999"), Ok(dec("999999999999.9999")));
    assert_eq!(eval("-1000000000000"), Ok(-limit));
}

#[test]
fn anAmountTwoOfWhichOverflowIsRejected() {
    for text in ["600000000000000", "922337203685477.5807", "1000000000000,0001", "500000000000*3"] {
        assert_eq!(eval(text), Err(CoreError::AmountOutOfRange), "{text}");
    }
    let result = parse("кофе 600000000000000");
    assert_eq!(result.amount, None);
    assert!(!result.is_saveable());
}

#[test]
fn anOverflowingLineHasNoAmount() {
    let h = huge();
    let result = parse(&format!("кофе {h}*{h}"));
    assert_eq!(result.amount, None);
    assert!(!result.is_saveable());
    assert_eq!(result.note, format!("кофе {h}*{h}"));
}

#[test]
fn deeplyNestedBracketsRaiseAnError() {
    for depth in [MAX_DEPTH + 1, 500, 5_000] {
        let text = format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
        assert!(eval(&text).is_err(), "{depth}");
    }
}

#[test]
fn aLongChainOfSignsRaisesAnError() {
    assert!(eval(&format!("{}5", "-".repeat(5_000))).is_err());
}

#[test]
fn ordinaryNestingStillEvaluates() {
    assert_eq!(eval("((((1+2))))*2"), Ok(dec("6")));
    assert_eq!(eval("---5+10"), Ok(dec("5")));
    assert_eq!(eval("(1+2)*(3+4)-(5-6)"), Ok(dec("22")));
}

#[test]
fn aPastedWallOfBracketsIsJustText() {
    let result = parse(&format!("кофе {}250", "(".repeat(5_000)));
    assert_eq!(result.amount, None);
    assert!(!result.is_saveable());
}
