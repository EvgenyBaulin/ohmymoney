//! Formulas are exact where a quotient never ends.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::kit::number_text::NumberText;
use core_kit::{CoreError, Decimal};
use core_parse::ExpressionEvaluator;

#[test]
fn aTieBehindAnEndlessQuotient() {
    for (text, expected) in [
        ("1/3*0.00015", "0.0001"),
        ("-1/3*0.00015", "-0.0001"),
        ("1/3*-0.00015", "-0.0001"),
        ("0.12345/7*7", "0.1235"),
        ("-0.12345/7*7", "-0.1235"),
        ("7/3*0.00045", "0.0011"),
        ("1/7*0.00035", "0.0001"),
        ("1/3*0.00015+1", "1.0001"),
        ("(1/3)*(0.00015)", "0.0001"),
        ("0.00015/3*1", "0.0001"),
        ("1000.00015/3*3", "1000.0002"),
        ("2,5/3*0,00006", "0.0001"),
    ] {
        assert_eq!(ExpressionEvaluator::evaluate(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn anEndlessQuotientAwayFromATie() {
    for (text, expected) in [
        ("1000/3", "333.3333"),
        ("2000/3", "666.6667"),
        ("-2000/3", "-666.6667"),
        ("1/3*3", "1"),
        ("10/3*3", "10"),
        ("100/7", "14.2857"),
        ("1000/7*7", "1000"),
        ("2/3*0.00015", "0.0001"),
        ("1/3*0.00014", "0"),
        ("1/3*0.00016", "0.0001"),
        ("250/3+250/3+250/3", "250"),
        ("1/9*9/1", "1"),
    ] {
        assert_eq!(ExpressionEvaluator::evaluate(text), Ok(dec(expected)), "{text}");
    }
}

#[test]
fn aDivisorExactlyZero() {
    for text in
        ["1/(1/3*3-1)", "1/(10/7*7-10)", "250/(1/3+1/3+1/3-1)", "5/(2/3-2/3)", "5/(0.1/3*30-1)", "1/(1/3-1/3)*0"]
    {
        assert_eq!(ExpressionEvaluator::evaluate(text), Err(CoreError::DivisionByZero), "«{text}»");
    }
}

#[test]
fn pastTheExactArithmetic() {
    let primes = [
        3, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109,
        113,
    ];
    let divided = format!("1{}", primes.iter().map(|p| format!("/{p}")).collect::<String>());
    let multiplied: String = primes.iter().map(|p| format!("*{p}")).collect();
    assert_eq!(ExpressionEvaluator::evaluate(&format!("{divided}{multiplied}")), Ok(dec("1")));
    assert_eq!(ExpressionEvaluator::evaluate(&format!("250*{divided}{multiplied}")), Ok(dec("250")));
    assert_eq!(ExpressionEvaluator::evaluate(&format!("{divided}*1000")), Ok(dec("0")));
}

#[test]
fn formulasWithDivisionsAreExact() {
    let mut state: u64 = 30_004;
    let mut below = |bound: i64| -> i64 {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) % bound as u64) as i64
    };
    let mut ties = 0;
    for _ in 0..20_000 {
        let a = 1 + below(2_000);
        let b = [3, 7, 9, 11, 13, 21, 3_000, 7_000][below(8) as usize];
        let c_units = if below(3) == 0 { (2 * below(50) + 1) * b } else { 1 + below(1_000_000) };
        let c = Decimal::new(c_units, 5);
        let text = format!("{a}/{b}*{}", NumberText::plain(c));
        let numerator = i128::from(a) * i128::from(c_units);
        let denominator = i128::from(b) * 10;
        let mut units = numerator / denominator;
        let remainder = numerator % denominator;
        if remainder * 2 >= denominator {
            units += 1;
        }
        if remainder * 2 == denominator {
            ties += 1;
        }
        let expected = Decimal::new(units as i64, 4);
        assert_eq!(ExpressionEvaluator::evaluate(&text).ok(), Some(expected), "«{text}»");
    }
    assert!(ties > 100);
}
