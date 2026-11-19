//! Port of NumberTextPropertyTests.swift — numbers as the app writes them, against plain
//! arithmetic. Every text is written in the standard style («1,234.56»).
#![allow(non_snake_case)]

use core_kit::kit::decimal_math as DecimalMath;
use core_kit::kit::number_text::{NumberStyle, NumberText};
use core_kit::{AmountE4, Decimal};

const MINUS: &str = "\u{2212}";

struct TextDice(u64);

impl TextDice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    fn signed_below(&mut self, bound: i64) -> i64 {
        let magnitude = match self.below(4) {
            0 => self.below(1_000) as i64,
            1 => self.below(100_000) as i64 * 10 + 5,
            _ => (self.next() % bound as u64) as i64,
        };
        let bounded = magnitude % bound;
        if self.below(2) == 0 { -bounded } else { bounded }
    }

    fn raw(&mut self) -> i64 {
        match self.below(4) {
            0 => self.below(1_000_000) as i64 - 500_000,
            1 => self.next() as i64,
            _ => {
                let a = self.below(2_000_000_000) as i64;
                let b = self.below(10_000) as i64;
                a * b - 1_000_000_000
            }
        }
    }
}

fn groups(digits: &str, separator: &str) -> String {
    if separator.is_empty() {
        return digits.to_string();
    }
    let count = digits.chars().count();
    let mut result = String::new();
    for (offset, digit) in digits.chars().enumerate() {
        if offset > 0 && (count - offset).is_multiple_of(3) {
            result.push_str(separator);
        }
        result.push(digit);
    }
    result
}

fn comma_groups(digits: &str) -> String {
    groups(digits, ",")
}

/// The whole and the fraction of an amount as `Decimal` describes it: no trailing zeros, but at
/// least two digits of a fraction there is.
fn whole_and_fraction(raw: i64) -> (String, String) {
    let magnitude = raw.unsigned_abs();
    let whole = (magnitude / 10_000).to_string();
    let mut fraction = format!("{:04}", magnitude % 10_000);
    while fraction.ends_with('0') {
        fraction.pop();
    }
    if !fraction.is_empty() && fraction.len() < 2 {
        fraction.push('0');
    }
    (whole, fraction)
}

fn power(exponent: usize) -> i64 {
    10i64.pow(exponent as u32)
}

fn sign(negative: bool) -> &'static str {
    if negative { MINUS } else { "" }
}

#[test]
fn amountsAreWrittenExactly() {
    let mut random = TextDice(1);
    let mut raws = vec![0, 1, -1, 99, 100, 9_999, 10_000, i64::MAX, i64::MIN, i64::MIN + 1];
    raws.extend((0..20_000).map(|_| random.raw()));
    for raw in raws {
        let amount = AmountE4::new(raw);
        let (whole, fraction) = whole_and_fraction(raw);
        let tail = if fraction.is_empty() { String::new() } else { format!(".{fraction}") };
        let body = format!("{}{tail}", comma_groups(&whole));
        let bare = format!("{whole}{tail}");
        let hyphen = if raw < 0 { "-" } else { "" };
        assert_eq!(
            NumberText::amount_with(amount, true, MINUS, NumberStyle::Point),
            format!("{}{body}", sign(raw < 0)),
            "{raw}"
        );
        assert_eq!(NumberText::amount_with(amount, true, "-", NumberStyle::Point), format!("{hyphen}{body}"), "{raw}");
        assert_eq!(NumberText::amount_with(amount, false, "-", NumberStyle::Point), format!("{hyphen}{bare}"), "{raw}");
    }
}

#[test]
fn roundedFiguresAreWrittenAsIntegersRoundThem() {
    let mut random = TextDice(2);
    for _ in 0..30_000 {
        let numerator = random.signed_below(10_000_000_000_000);
        let digits = random.below(7);
        let upper = random.below(5);
        let lower = random.below(upper + 1);
        let value = Decimal::from_i128_with_scale(i128::from(numerator), digits as u32);
        let units = if upper >= digits {
            numerator * power(upper - digits)
        } else {
            let divisor = power(digits - upper);
            let (quotient, remainder) = (numerator / divisor, numerator % divisor);
            if remainder.unsigned_abs() * 2 >= divisor.unsigned_abs() {
                quotient + if numerator < 0 { -1 } else { 1 }
            } else {
                quotient
            }
        };
        let mut digits_text = units.unsigned_abs().to_string();
        if digits_text.len() <= upper {
            digits_text = format!("{}{digits_text}", "0".repeat(upper + 1 - digits_text.len()));
        }
        let whole = &digits_text[..digits_text.len() - upper];
        let mut fraction = digits_text[digits_text.len() - upper..].to_string();
        while fraction.len() > lower && fraction.ends_with('0') {
            fraction.pop();
        }
        let tail = if fraction.is_empty() { String::new() } else { format!(".{fraction}") };
        let expected = format!("{}{}{tail}", sign(units < 0), comma_groups(whole));
        assert_eq!(NumberText::decimal(value, lower, upper), expected, "{value} with {lower}...{upper}");
    }
}

#[test]
fn aFigureInHundredthsWithFixedDigits() {
    let mut random = TextDice(3);
    for _ in 0..20_000 {
        let basis_points = random.signed_below(2_000_000);
        let digits = random.below(3);
        let percent = DecimalMath::round(Decimal::from(basis_points) / Decimal::from(100), digits as i64);
        let text = NumberText::decimal(percent, digits, digits);
        let scale = [100i64, 10, 1][digits];
        let (quotient, remainder) = (basis_points / scale, basis_points % scale);
        let units = if remainder.unsigned_abs() * 2 >= scale as u64 {
            quotient + if basis_points < 0 { -1 } else { 1 }
        } else {
            quotient
        };
        let mut digits_text = units.unsigned_abs().to_string();
        if digits_text.len() <= digits {
            digits_text = format!("{}{digits_text}", "0".repeat(digits + 1 - digits_text.len()));
        }
        let whole = comma_groups(&digits_text[..digits_text.len() - digits]);
        let tail = if digits == 0 { String::new() } else { format!(".{}", &digits_text[digits_text.len() - digits..]) };
        assert_eq!(text, format!("{}{whole}{tail}", sign(units < 0)), "{basis_points} bp with {digits}");
    }
    let hundredths = |n: i64| Decimal::from(n) / Decimal::from(100);
    assert_eq!(NumberText::decimal(hundredths(-4), 1, 1), "0.0");
    assert_eq!(NumberText::decimal(hundredths(3_335), 1, 1), "33.4");
    assert_eq!(NumberText::decimal(hundredths(-3_335), 1, 1), "\u{2212}33.4");
    assert_eq!(NumberText::decimal(hundredths(10_000), 2, 2), "100.00");
}

#[test]
fn aFigureInMillionsToOneDigit() {
    let mut random = TextDice(4);
    let millions = |n: i64| Decimal::from(n) / Decimal::from(1_000_000);
    for _ in 0..20_000 {
        let whole = random.signed_below(999_000_000_000);
        let text = NumberText::decimal(DecimalMath::round(millions(whole), 1), 0, 1);
        let (quotient, remainder) = (whole / 100_000, whole % 100_000);
        let tenths =
            if remainder.unsigned_abs() * 2 >= 100_000 { quotient + if whole < 0 { -1 } else { 1 } } else { quotient };
        let magnitude = tenths.unsigned_abs();
        let tail = if magnitude % 10 == 0 { String::new() } else { format!(".{}", magnitude % 10) };
        assert_eq!(
            text,
            format!("{}{}{tail}", sign(tenths < 0), comma_groups(&(magnitude / 10).to_string())),
            "{whole}"
        );
    }
    assert_eq!(NumberText::decimal(millions(1_250_000), 0, 1), "1.3");
    assert_eq!(NumberText::decimal(DecimalMath::round(millions(1_250_000), 1), 0, 1), "1.3");
    assert_eq!(NumberText::decimal(DecimalMath::round(millions(999_950_000), 1), 0, 1), "1,000");
}

#[test]
fn wholeNumbersAreGrouped() {
    let mut random = TextDice(5);
    let mut values = vec![0, 7, 999, 1_000, -1_000, 999_999, 1_000_000, i64::MAX, i64::MIN];
    values.extend((0..10_000).map(|_| random.raw()));
    for value in values {
        let digits = value.unsigned_abs().to_string();
        assert_eq!(NumberText::integer(value), format!("{}{}", sign(value < 0), comma_groups(&digits)), "{value}");
        assert_eq!(
            NumberText::integer_with(value, false, MINUS, NumberStyle::Point),
            format!("{}{digits}", sign(value < 0)),
            "{value}"
        );
        let ungrouped = NumberText::integer_with(value, true, "-", NumberStyle::Point).replace(',', "");
        assert_eq!(ungrouped, format!("{}{digits}", if value < 0 { "-" } else { "" }));
        assert_eq!(NumberText::grouped(&digits), comma_groups(&digits));
    }
    for text in ["", "12a4567", "1,234", "-1234", "١٢٣٤"] {
        assert_eq!(NumberText::grouped(text), text);
    }
}

#[test]
fn aRateWrittenPlainlyReadsBack() {
    let mut random = TextDice(6);
    for _ in 0..20_000 {
        let numerator = random.signed_below(100_000_000_000).unsigned_abs();
        let digits = random.below(9);
        let rate = Decimal::from_i128_with_scale(i128::from(numerator), digits as u32);
        let text = NumberText::plain(rate);
        assert!(!text.contains(','), "{rate}");
        assert_eq!(DecimalMath::parse(&text), Some(rate), "{rate} as «{text}»");
    }
    let dec = |t: &str| DecimalMath::decimal_from_plain(t).unwrap();
    assert_eq!(NumberText::plain(dec("83.1250")), "83.125");
    assert_eq!(NumberText::plain(dec("-0.5")), "-0.5");
    assert_eq!(NumberText::plain(dec("0.00001")), "0.00001");
    assert_eq!(NumberText::plain(Decimal::from(1_000)), "1000");
}

#[test]
fn countsInSentencesAreGroupedWithCommas() {
    let mut random = TextDice(7);
    let words = ["Удалить", "операций?", "rows:", "Delete", "items", "записей", "—", "(", ")", "из", "of"];
    for _ in 0..5_000 {
        let count = random.signed_below(10_000_000_000).unsigned_abs();
        let separator = ["", ",", "\u{00A0}", "\u{202F}"][random.below(4)];
        let written = groups(&count.to_string(), separator);
        let before = words[random.below(words.len())];
        let after = words[random.below(words.len())];
        let sentence = format!("{before} {written} {after}");
        let grouped = if count >= 1_000 { comma_groups(&count.to_string()) } else { count.to_string() };
        assert_eq!(
            NumberText::grouping_counts(&[count as i64], &sentence),
            format!("{before} {grouped} {after}"),
            "«{sentence}»"
        );
    }
}

#[test]
fn aCountIsGroupedWhereverItStands() {
    assert_eq!(NumberText::grouping_counts(&[2_026], "2026 операций за 2026 год"), "2,026 операций за 2,026 год");
    assert_eq!(NumberText::grouping_counts(&[1_250], "1250 of 1250"), "1,250 of 1,250");
    assert_eq!(NumberText::grouping_counts(&[1_250], "1250 из 12500"), "1,250 из 12500");
    assert_eq!(NumberText::grouping_counts(&[1_250], "12.1250 и 1250,5"), "12.1250 и 1250,5");
    assert_eq!(NumberText::grouping_counts(&[999], "999 rows"), "999 rows");
    assert_eq!(NumberText::grouping_counts(&[-1_250], "\u{2212}1250"), "\u{2212}1,250");
    assert_eq!(NumberText::grouping_counts(&[], "1250"), "1250");
}
