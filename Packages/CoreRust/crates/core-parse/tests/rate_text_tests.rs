//! Курс формулой.
#![allow(non_snake_case)]

use core_kit::Decimal;
use core_kit::kit::decimal_math;
use core_kit::kit::number_text::NumberText;
use core_parse::ExpressionEvaluator;
use core_parse::rate_text::RateText;

fn decimal(text: &str) -> Decimal {
    decimal_math::foundation_decimal(text).expect("a decimal")
}

#[test]
fn aPlainNumberReadsAsRatesAlwaysDid() {
    for text in ["81,4321", "83,125", "1 250,50", "1,250,000", "0.0105", "95.5", "  81.4  ", "-5"] {
        assert_eq!(RateText::value(text), decimal_math::parse(text), "{text}");
        assert!(!RateText::is_formula(text), "{text}");
    }
}

#[test]
fn aFormulaIsWorkedOut() {
    assert_eq!(RateText::value("(90+92)/2"), Some(Decimal::from(91)));
    assert_eq!(RateText::value("95,5/1,02"), Some(decimal("93.6274509804")));
    assert_eq!(RateText::value("1/0.0105"), Some(decimal("95.2380952381")));
    assert_eq!(RateText::value("83,125*2"), Some(decimal("166.25")));
    assert_eq!(RateText::value("1 250,50 / 10"), Some(decimal("125.05")));
    assert_eq!(RateText::value("92×1.01"), Some(decimal("92.92")));
    assert_eq!(RateText::value("184÷2"), Some(Decimal::from(92)));
    assert!(RateText::is_formula("95,5/1,02"));
    assert!(RateText::is_formula("(90+92)/2"));
}

#[test]
fn theRateKeepsItsPrecision() {
    assert_eq!(RateText::value("1/12345"), Some(decimal("0.0000810045")));
    assert_eq!(RateText::value("0.00351234*1"), Some(decimal("0.00351234")));
    const { assert!(RateText::FRACTION_DIGITS > ExpressionEvaluator::FRACTION_DIGITS) };
}

#[test]
fn unreadableTextIsNoRate() {
    for text in ["", "  ", "abc", "95/", "1/0", "(90+92", "2k", "1,2.3", "1 5"] {
        assert_eq!(RateText::value(text), None, "{text}");
        assert_eq!(RateText::rate(text), None, "{text}");
    }
}

#[test]
fn aRateAtOrBelowZeroIsRefused() {
    for text in ["0", "-5", "1-1", "90-92", "0*5", "-(1/2)"] {
        assert_eq!(RateText::rate(text), None, "{text}");
    }
}

#[test]
fn aPositiveRateIsTaken() {
    assert_eq!(RateText::rate("81,4"), Some(decimal("81.4")));
    assert_eq!(RateText::rate("(90+92)/2"), Some(Decimal::from(91)));
}

#[test]
fn theSettledTextReadsBackAsTheSameRate() {
    for text in ["95,5/1,02", "1/0.0105", "(90+92)/2", "1/12345", "81,40", "1 250,50"] {
        let rate = RateText::value(text).expect("a rate");
        let written = NumberText::plain(rate);
        assert!(!written.contains(','), "{written}");
        assert_eq!(RateText::value(&written), Some(rate), "{text} → {written}");
    }
}

#[test]
fn randomFormulasOfTwoRates() {
    let mut state: u64 = 0x5241_5445;
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    for _ in 0..500 {
        let a = Decimal::new((next() % 2_000_000) as i64 + 1, 4);
        let b = Decimal::new((next() % 2_000_000) as i64 + 1, 4);
        let left = NumberText::plain(a).replace('.', ",");
        let right = NumberText::plain(b);
        assert_eq!(RateText::value(&left), Some(a));
        assert_eq!(RateText::value(&format!("{left}*{right}")), Some(decimal_math::round(a * b, 10)));
        assert_eq!(RateText::value(&format!("{left}+{right}")), Some(a + b));
        let quotient = RateText::value(&format!("{left}/{right}")).expect("a quotient");
        assert!((quotient - a / b).abs() < Decimal::new(1, 10));
    }
}
