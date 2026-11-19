//! Corners of the amount formula.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::CoreError;
use core_parse::ExpressionEvaluator;

fn eval(text: &str) -> Result<core_kit::Decimal, CoreError> {
    ExpressionEvaluator::evaluate(text)
}

fn zeros(count: usize) -> String {
    "0".repeat(count)
}

fn refused(text: &str) {
    assert_eq!(eval(text), Err(CoreError::AmountOutOfRange), "«{text}»");
}

fn malformed_at(text: &str, position: i64) {
    assert_eq!(eval(text), Err(CoreError::MalformedExpression { position }), "«{text}»");
}

#[test]
fn hugeNumbersThatCancelAreRefused() {
    let ten_to_forty = format!("1{}", zeros(40));
    let ten_to_forty_and_one = format!("1{}1", zeros(39));
    for text in [
        format!("{ten_to_forty_and_one}-{ten_to_forty}"),
        format!("{ten_to_forty_and_one}-{ten_to_forty}+250"),
        format!("({ten_to_forty}+5)-{ten_to_forty}"),
    ] {
        refused(&text);
    }
}

#[test]
fn productsTooLargeToKeepEveryDigitAreRefused() {
    let ten_to_twenty = format!("1{}", zeros(20));
    for text in [
        "99999999999999999999*99999999999999999999-99999999999999999998*100000000000000000000".to_string(),
        "12345678901234567890123*12345678901234567890123-12345678901234567890122*12345678901234567890124".to_string(),
        format!("{ten_to_twenty}*{ten_to_twenty}+7-{ten_to_twenty}*{ten_to_twenty}"),
    ] {
        refused(&text);
    }
}

#[test]
fn aHugeFigureIsRefusedWhereverItStands() {
    let ten_to_forty = format!("1{}", zeros(40));
    for text in [format!("{ten_to_forty}*0+7"), format!("0*{ten_to_forty}"), format!("{ten_to_forty}/{ten_to_forty}")] {
        refused(&text);
    }
}

#[test]
fn theEdgeOfTheFiguresOfAFormula() {
    let nines = "9".repeat(33);
    let nines_but_one = format!("{}8", "9".repeat(32));
    let ten_to_thirty_three = format!("1{}", zeros(33));
    let ten_to_thirty = format!("1{}", zeros(30));
    let thirty_nines = "9".repeat(30);
    assert_eq!(eval(&format!("{nines}-{nines_but_one}")), Ok(dec("1")));
    assert_eq!(eval(&format!("{nines}-{nines}+5")), Ok(dec("5")));
    assert_eq!(eval(&format!("{thirty_nines}k-{thirty_nines}k+5")), Ok(dec("5")));
    let below = format!("{}{}", "9".repeat(16), zeros(17));
    assert_eq!(eval(&format!("100000000000000000*9999999999999999-{below}+5")), Ok(dec("5")));
    for text in [
        format!("{ten_to_thirty_three}-{nines}"),
        format!("{ten_to_thirty}k-{ten_to_thirty}k"),
        format!("100000000000000000*10000000000000000-{nines}"),
        format!("-{ten_to_thirty_three}+{nines}"),
        format!("{nines}+1-{nines}"),
    ] {
        refused(&text);
    }
}

#[test]
fn theFirstThingWrongIsWhatAFormulaSays() {
    let ten_to_forty = format!("1{}", zeros(40));
    let hundreds = "9".repeat(400);
    refused(&format!("{ten_to_forty}/0"));
    refused(&format!("({ten_to_forty}"));
    assert_eq!(eval(&format!("5/0+{ten_to_forty}")), Err(CoreError::DivisionByZero));
    assert_eq!(eval("5/0+(1"), Err(CoreError::DivisionByZero));
    malformed_at(&format!("{ten_to_forty}+abc"), 42);
    refused(&format!("{hundreds}+abc"));
    malformed_at("5/0+abc", 4);
}

#[test]
fn largeButExactIntermediatesStillCount() {
    let ten_to_thirty = format!("1{}", zeros(30));
    assert_eq!(eval(&format!("{ten_to_thirty}-{ten_to_thirty}+5")), Ok(dec("5")));
    assert_eq!(eval(&format!("{ten_to_thirty}/{ten_to_thirty}*250")), Ok(dec("250")));
    assert_eq!(eval("123456789012*1000000/1000000"), Ok(dec("123456789012")));
    assert_eq!(eval("999999999999*999999/999999"), Ok(dec("999999999999")));
}

#[test]
fn theLargestAmount() {
    for (text, expected) in [
        ("999999999999.99995", "1000000000000"),
        ("-999999999999.99995", "-1000000000000"),
        ("999999999999.99994", "999999999999.9999"),
        ("1000000000000", "1000000000000"),
        ("1,000,000,000,000", "1000000000000"),
        ("1 000 000 000 000,0000", "1000000000000"),
        ("1000000000k", "1000000000000"),
        ("500000000000*2", "1000000000000"),
        ("2000000000000/2", "1000000000000"),
    ] {
        assert_eq!(eval(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn onePastTheLargestAmount() {
    for text in [
        "1000000000000.00005",
        "-1000000000000.00005",
        "1000000000000.0001",
        "1000000000001",
        "1000000001k",
        "1000000000000+0,0001",
        "999999999999+2",
        "-999999999999-2",
    ] {
        refused(text);
    }
}

#[test]
fn resultsRoundHalfAwayFromZero() {
    for (text, expected) in [
        ("0.00005", "0.0001"),
        ("-0.00005", "-0.0001"),
        ("0.00004999", "0"),
        ("1/8", "0.125"),
        ("2/3", "0.6667"),
        ("-2/3", "-0.6667"),
        ("1/3*3", "1"),
        ("10/3*3", "10"),
        ("5/2", "2.5"),
        ("1/16", "0.0625"),
        ("1/32", "0.0313"),
        ("-1/32", "-0.0313"),
        ("100/7", "14.2857"),
        ("0,00015+0,00015", "0.0003"),
        ("1.23456+1.23454", "2.4691"),
    ] {
        assert_eq!(eval(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn aSeparatorAtTheEndIsRefused() {
    for (text, position) in [("250,", 3), ("250.", 3), ("1,250.", 5), ("1 250,", 5), ("2+250,", 5), (",", 0)] {
        malformed_at(text, position);
    }
}

#[test]
fn theKOfThousands() {
    for (text, expected) in [
        ("2k", "2000"),
        ("2K", "2000"),
        ("2\u{043A}", "2000"),
        ("2\u{041A}", "2000"),
        ("2,5k", "2500"),
        ("2.5\u{043A}", "2500"),
        ("0,5K", "500"),
        ("-2k", "-2000"),
        ("(2k)", "2000"),
        ("2k*2k", "4000000"),
        ("2\u{043A}+1\u{043A}", "3000"),
        ("1,5k/3", "500"),
        ("1 250k", "1250000"),
    ] {
        assert_eq!(eval(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn aGluedOrLonelyKIsRefused() {
    for (text, position) in [
        ("2kg", 1),
        ("2\u{043A}\u{043C}", 1),
        ("2kk", 1),
        ("2k5", 1),
        ("2 k", 2),
        ("k", 0),
        ("k2", 0),
        ("2k-", 3),
        ("2\u{043A}\u{0433}", 1),
    ] {
        malformed_at(text, position);
    }
}

#[test]
fn errorsPointAtTheBrokenCharacter() {
    for (text, position) in [
        ("1+*2", 2),
        ("()", 1),
        ("(1+2))", 5),
        ("1 250 00", 6),
        ("2+abc", 2),
        ("12\u{20AC}", 2),
        ("1,2.3+4", 0),
        ("4+1,2.3", 2),
        ("5(", 1),
        ("(5", 2),
        ("5 (1)", 2),
        ("1..5", 1),
        ("2 +", 3),
        ("\u{00D7}5", 0),
        ("5\u{00F7}", 2),
    ] {
        malformed_at(text, position);
    }
}

#[test]
fn everySignOfTheFourOperations() {
    for minus in ["-", "\u{2212}", "\u{2013}", "\u{2014}"] {
        assert_eq!(eval(&format!("10{minus}4")), Ok(dec("6")), "«{minus}»");
        assert_eq!(eval(&format!("{minus}4+10")), Ok(dec("6")), "«{minus}»");
    }
    for times in ["*", "\u{00D7}", "\u{00B7}", "\u{22C5}"] {
        assert_eq!(eval(&format!("10{times}4")), Ok(dec("40")), "«{times}»");
    }
    for divide in ["/", "\u{00F7}", "\u{2215}"] {
        assert_eq!(eval(&format!("10{divide}4")), Ok(dec("2.5")), "«{divide}»");
    }
    for space in [" ", "\u{00A0}", "\u{202F}", "\u{2009}", "\t"] {
        assert_eq!(eval(&format!("10{space}+{space}4")), Ok(dec("14")), "{space:?}");
    }
}

#[test]
fn tellsAFormulaFromANumber() {
    for (text, is_formula) in [
        ("250", false),
        ("-250", false),
        ("+250", false),
        ("\u{2212}250", false),
        ("\u{2013}250", false),
        ("\u{2014}250", false),
        ("1,250.50", false),
        ("1 250", false),
        ("2k", false),
        ("  +250  ", false),
        ("(250)", true),
        ("+-250", true),
        ("--250", true),
        ("250+", true),
        ("2*3", true),
        ("10\u{00F7}2", true),
        ("1 250 + 50", true),
        ("250\u{2212}50", true),
    ] {
        assert_eq!(ExpressionEvaluator::is_formula(text), is_formula, "«{text}»");
    }
}

#[test]
fn theCanonicalRewriteTouchesOnlyNumbers() {
    for (text, canonical) in [
        ("", ""),
        ("  250 ", "  250 "),
        (" 1 250 ", " 1,250 "),
        ("2+", "2+"),
        ("(1500,5)\u{00D7}2", "(1,500.5)\u{00D7}2"),
        ("1500,5 \u{2212} 2,50", "1,500.5 \u{2212} 2.50"),
        ("\u{2212}1500", "\u{2212}1,500"),
        ("1.234.567,8\u{043A}", "1,234,567.8\u{043A}"),
        ("12345678,9/3", "12,345,678.9/3"),
        ("0,5+,25", "0.5+0.25"),
        ("007+1", "7+1"),
        ("-0", "-0"),
        ("-0,00", "-0.00"),
        ("\u{2212}000", "\u{2212}0"),
    ] {
        assert_eq!(ExpressionEvaluator::canonical(text).as_deref(), Some(canonical), "«{text}»");
    }
}

#[test]
fn notNumbersHasNoCanonicalForm() {
    for text in ["abc", "2kg", "12\u{20AC}", "1,2.3", "1..5", "\u{00BD}"] {
        assert_eq!(ExpressionEvaluator::canonical(text), None, "«{text}»");
    }
}
