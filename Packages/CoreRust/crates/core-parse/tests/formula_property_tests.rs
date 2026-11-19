//! Formulas against exact fractions.
#![allow(non_snake_case)]

use core_kit::kit::number_text::NumberText;
use core_kit::{AmountE4, CoreError, Decimal};
use core_parse::ExpressionEvaluator;

#[derive(Clone)]
struct FormulaDice {
    state: u64,
}

impl FormulaDice {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
    fn pick(&mut self, choices: &[&'static str]) -> &'static str {
        choices[self.below(choices.len())]
    }
    fn raw(&mut self, limit: i64) -> i64 {
        let magnitude = match self.below(4) {
            0 => self.below(100_000) as i64,
            1 => self.below(100_000) as i64 * 10_000,
            2 => limit - self.below(3) as i64,
            _ => (self.next() % limit as u64) as i64,
        };
        if self.below(3) == 0 { -magnitude } else { magnitude }
    }
}

/// A fraction in lowest terms, the denominator above zero.
#[derive(Clone, Copy)]
struct Ratio {
    numerator: i128,
    denominator: i128,
}

fn greatest_common_divisor(a: u128, b: u128) -> u128 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    if x == 0 { 1 } else { x }
}

impl Ratio {
    fn new(numerator: i128, denominator: i128) -> Option<Ratio> {
        if denominator == 0 {
            return None;
        }
        let divisor = greatest_common_divisor(numerator.unsigned_abs(), denominator.unsigned_abs()) as i128;
        let (mut top, mut bottom) = (numerator / divisor, denominator / divisor);
        if bottom < 0 {
            top = -top;
            bottom = -bottom;
        }
        Some(Ratio { numerator: top, denominator: bottom })
    }

    fn is_zero(&self) -> bool {
        self.numerator == 0
    }

    fn combined(&self, other: &Ratio, operation: char) -> Option<Ratio> {
        let product = |a: i128, b: i128| -> Option<i128> {
            a.checked_mul(b).filter(|value| value.unsigned_abs() <= 1u128 << 100)
        };
        match operation {
            '+' | '-' => {
                let left = product(self.numerator, other.denominator)?;
                let right = product(other.numerator, self.denominator)?;
                let bottom = product(self.denominator, other.denominator)?;
                Ratio::new(if operation == '+' { left + right } else { left - right }, bottom)
            }
            '*' => Ratio::new(product(self.numerator, other.numerator)?, product(self.denominator, other.denominator)?),
            _ => Ratio::new(product(self.numerator, other.denominator)?, product(self.denominator, other.numerator)?),
        }
    }
}

fn rounded_half_away(numerator: i128, denominator: i128) -> i128 {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if remainder == 0 || remainder.unsigned_abs() * 2 < denominator.unsigned_abs() {
        return quotient;
    }
    if (numerator < 0) != (denominator < 0) { quotient - 1 } else { quotient + 1 }
}

#[derive(Clone, Copy)]
enum Exact {
    Value(Ratio),
    DivisionByZero,
}

struct Written {
    text: String,
    value: Option<Exact>,
}

struct FormulaWriter {
    random: FormulaDice,
}

fn grouped(digits: &str, separator: &str) -> String {
    let count = digits.len();
    let mut result = String::new();
    for (offset, digit) in digits.chars().enumerate() {
        if offset > 0 && (count - offset).is_multiple_of(3) {
            result.push_str(separator);
        }
        result.push(digit);
    }
    result
}

impl FormulaWriter {
    fn expression(&mut self, depth: usize) -> Written {
        let mut result = self.term(depth);
        for _ in 0..self.random.below(if depth == 0 { 4 } else { 3 }) {
            let plus = self.random.below(2) == 0;
            let sign = if plus { "+" } else { self.random.pick(&["-", "\u{2212}", "\u{2013}", "\u{2014}"]) };
            let right = self.term(depth);
            result = self.combine(result, right, if plus { '+' } else { '-' }, sign);
        }
        result
    }

    fn term(&mut self, depth: usize) -> Written {
        let mut result = self.factor(depth);
        for _ in 0..self.random.below(3) {
            let times = self.random.below(3) != 0;
            let sign = if times {
                self.random.pick(&["*", "\u{00D7}", "\u{00B7}", "\u{22C5}"])
            } else {
                self.random.pick(&["/", "\u{00F7}", "\u{2215}"])
            };
            let right = self.factor(depth);
            result = self.combine(result, right, if times { '*' } else { '/' }, sign);
        }
        result
    }

    fn factor(&mut self, depth: usize) -> Written {
        let mut negations = 0;
        while self.random.below(6) == 0 && negations < 2 {
            negations += 1;
        }
        let mut inner = if depth < 2 && self.random.below(5) == 0 {
            let body = self.expression(depth + 1);
            let (open, close) = (self.space(), self.space());
            Written { text: format!("({open}{}{close})", body.text), value: body.value }
        } else {
            self.number()
        };
        for _ in 0..negations {
            let sign = self.random.pick(&["-", "\u{2212}", "+"]);
            inner.text = format!("{sign}{}{}", self.space(), inner.text);
            if sign != "+"
                && let Some(Exact::Value(ratio)) = inner.value
            {
                inner.value = Some(Exact::Value(Ratio::new(-ratio.numerator, ratio.denominator).unwrap()));
            }
        }
        inner
    }

    fn number(&mut self) -> Written {
        let base = [0, 1, 7, 12, 250, 999, 1_000, 1_500, 12_345, 99_999, 123_456, 1_234_567][self.random.below(12)];
        let whole = base + if self.random.below(3) == 0 { self.random.below(1_000) } else { 0 };
        let fraction_digits = self.random.below(3);
        let fraction =
            if fraction_digits == 0 { 0 } else { self.random.below(if fraction_digits == 1 { 10 } else { 100 }) };
        let fraction_text =
            if fraction_digits == 0 { String::new() } else { format!("{fraction:0width$}", width = fraction_digits) };
        let thousands = self.random.below(6) == 0;
        let whole_text = whole.to_string();
        let with = |separator: &str| {
            if fraction_text.is_empty() { String::new() } else { format!("{separator}{fraction_text}") }
        };
        let mut text = match self.random.below(5) {
            0 => format!("{whole_text}{}", with(".")),
            1 => format!("{whole_text}{}", with(",")),
            2 => format!("{}{}", grouped(&whole_text, ","), with(".")),
            3 => format!("{}{}", grouped(&whole_text, " "), with(",")),
            _ => {
                if fraction_text.is_empty() {
                    whole_text.clone()
                } else {
                    format!("{},{fraction_text}", grouped(&whole_text, "."))
                }
            }
        };
        let lone_comma_before_k = thousands && fraction_text.is_empty() && text.matches(',').count() == 1;
        if thousands {
            text.push_str(self.random.pick(&["k", "K", "\u{043A}", "\u{041A}"]));
        }
        let scale: i128 = 10i128.pow(fraction_digits as u32);
        let mut numerator = whole as i128 * scale + fraction as i128;
        if thousands && !lone_comma_before_k {
            numerator *= 1_000;
        }
        Written { text, value: Some(Exact::Value(Ratio::new(numerator, scale).unwrap())) }
    }

    fn combine(&mut self, left: Written, right: Written, operation: char, sign: &str) -> Written {
        let text = format!("{}{}{sign}{}{}", left.text, self.space(), self.space(), right.text);
        let (Some(left_value), Some(right_value)) = (left.value, right.value) else {
            return Written { text, value: None };
        };
        match (left_value, right_value) {
            (Exact::DivisionByZero, _) | (_, Exact::DivisionByZero) => {
                Written { text, value: Some(Exact::DivisionByZero) }
            }
            (Exact::Value(a), Exact::Value(b)) => {
                if operation == '/' && b.is_zero() {
                    return Written { text, value: Some(Exact::DivisionByZero) };
                }
                match a.combined(&b, operation) {
                    Some(result)
                        if result.numerator.unsigned_abs() / result.denominator.unsigned_abs() < 10u128.pow(30) =>
                    {
                        Written { text, value: Some(Exact::Value(result)) }
                    }
                    _ => Written { text, value: None },
                }
            }
        }
    }

    fn space(&mut self) -> &'static str {
        if self.random.below(3) == 0 { " " } else { "" }
    }
}

#[test]
fn randomFormulasComeToTheirExactValue() {
    let mut writer = FormulaWriter { random: FormulaDice { state: 20_260_926 } };
    let (mut checked, mut by_zero, mut too_large, mut ties) = (0, 0, 0, 0);
    for _ in 0..20_000 {
        let written = writer.expression(0);
        let Some(exact) = written.value else { continue };
        let text = written.text;
        match exact {
            Exact::DivisionByZero => {
                by_zero += 1;
                assert_eq!(ExpressionEvaluator::evaluate(&text), Err(CoreError::DivisionByZero), "«{text}»");
            }
            Exact::Value(ratio) => {
                let units = rounded_half_away(ratio.numerator * 10_000, ratio.denominator);
                if units.unsigned_abs() > AmountE4::INPUT_LIMIT.raw as u128 {
                    too_large += 1;
                    assert_eq!(ExpressionEvaluator::evaluate(&text), Err(CoreError::AmountOutOfRange), "«{text}»");
                    continue;
                }
                let result = ExpressionEvaluator::evaluate(&text);
                assert_eq!(result, Ok(Decimal::new(units as i64, 4)), "«{text}»");
                if (ratio.numerator * 10_000 % ratio.denominator).unsigned_abs() * 2 == ratio.denominator.unsigned_abs()
                {
                    ties += 1;
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 10_000, "checked {checked}, refused {by_zero} by zero, {too_large} too large");
    assert!(by_zero > 50 && too_large > 50);
    assert!(ties > 0, "ties half way between two units are among the formulas");
}

#[test]
fn theCanonicalTextKeepsTheValue() {
    let mut writer = FormulaWriter { random: FormulaDice { state: 15_005 } };
    for _ in 0..10_000 {
        let text = writer.expression(0).text;
        let canonical = ExpressionEvaluator::canonical(&text).unwrap_or_else(|| panic!("«{text}»"));
        assert_eq!(ExpressionEvaluator::canonical(&canonical).as_deref(), Some(canonical.as_str()), "«{text}»");
        assert_eq!(
            ExpressionEvaluator::evaluate(&canonical),
            ExpressionEvaluator::evaluate(&text),
            "«{text}» → «{canonical}»"
        );
    }
}

#[test]
fn thousandsWithKComeBack() {
    let mut random = FormulaDice { state: 2_500 };
    for _ in 0..20_000 {
        let amount = AmountE4::new(random.raw(AmountE4::INPUT_LIMIT.raw));
        let thousands = NumberText::plain_with(amount.decimal() / Decimal::from(1_000), false, "-");
        for suffix in ["k", "K", "\u{043A}", "\u{041A}"] {
            let text = format!("{thousands}{suffix}");
            assert_eq!(ExpressionEvaluator::evaluate(&text), Ok(amount.decimal()), "«{text}»");
            let canonical = ExpressionEvaluator::canonical(&text).expect("a canonical text");
            assert_eq!(ExpressionEvaluator::evaluate(&canonical), Ok(amount.decimal()), "«{text}» → «{canonical}»");
        }
    }
}

#[test]
fn thousandsWithKTypedTheRussianWay() {
    let mut random = FormulaDice { state: 2_501 };
    let mut three_after_the_comma = 0;
    for _ in 0..20_000 {
        let raw = random.raw(AmountE4::INPUT_LIMIT.raw);
        let magnitude = raw.unsigned_abs();
        let whole = (magnitude / 10_000_000).to_string();
        let fraction = format!("{:07}", magnitude % 10_000_000).trim_end_matches('0').to_string();
        let sign = if raw < 0 { "-" } else { "" };
        let comma = if fraction.is_empty() { String::new() } else { format!(",{fraction}") };
        let text = format!("{sign}{}{comma}\u{043A}", grouped(&whole, " "));
        if fraction.len() == 3 && whole.len() <= 3 && whole != "0" {
            three_after_the_comma += 1;
        }
        assert_eq!(ExpressionEvaluator::evaluate(&text), Ok(AmountE4::new(raw).decimal()), "«{text}»");
    }
    assert!(three_after_the_comma > 0);
}
