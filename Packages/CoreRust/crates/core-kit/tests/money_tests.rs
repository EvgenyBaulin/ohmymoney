//! Port of CoreKitTests/MoneyTests.swift — «Money is stored as integer 1/10000 units».
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::kit::decimal_math::{self as DecimalMath};
use core_kit::{AmountE4, CoreError, Decimal};

#[test]
fn decimalRoundTripKeepsFourFractionDigits() {
    let amount = AmountE4::from_decimal(dec("1234.5678")).unwrap();
    assert_eq!(amount.raw, 12_345_678);
    assert_eq!(amount.decimal(), dec("1234.5678"));
}

#[test]
fn roundsHalfAwayFromZero() {
    assert_eq!(AmountE4::from_decimal(dec("0.00005")).unwrap().raw, 1);
    assert_eq!(AmountE4::from_decimal(dec("-0.00005")).unwrap().raw, -1);
    assert_eq!(AmountE4::from_decimal(dec("0.00004")).unwrap().raw, 0);
}

#[test]
fn wholeUnitsUseTheDeclaredScale() {
    assert_eq!(whole(250).raw, 2_500_000);
    assert_eq!(whole(250).decimal(), Decimal::from(250));
}

#[test]
fn sumOfPartsEqualsTheTotal() {
    let parts = [whole(100), raw(12_345), raw(-45)];
    assert_eq!(AmountE4::sum(parts).raw, 1_000_000 + 12_345 - 45);
}

#[test]
fn splittingNeverLosesAUnit() {
    let total = raw(1_000);
    for count in 1..=7 {
        let shares = total.split(count);
        assert_eq!(shares.len() as i64, count);
        assert_eq!(AmountE4::sum(shares), total);
    }
}

#[test]
fn splittingNegativeAmountsAlsoBalances() {
    let total = raw(-1_001);
    assert_eq!(AmountE4::sum(total.split(3)), total);
}

#[test]
fn parsesBothDecimalSeparators() {
    let cases = [
        ("250", dec("250")),
        ("1 250,50", dec("1250.50")),
        ("1,250.50", dec("1250.50")),
        ("1.250,50", dec("1250.50")),
        ("0,01", dec("0.01")),
        ("-42", dec("-42")),
        ("1 250 000", dec("1250000")),
        ("12 345.67", dec("12345.67")),
        ("1\u{00A0}250,50", dec("1250.50")),
        ("1\u{202F}250\u{2009}000", dec("1250000")),
        (" 250 ", dec("250")),
    ];
    for (input, expected) in cases {
        assert_eq!(DecimalMath::parse(input), Some(expected), "{input}");
    }
}

#[test]
fn rejectsGarbage() {
    for input in ["", "abc", "12abc", "1..2"] {
        assert_eq!(DecimalMath::parse(input), None, "{input}");
    }
}

#[test]
fn rejectsASpaceThatDoesNotGroupThousands() {
    for input in [
        "1 2",
        "1 5",
        "9 0",
        "12 5",
        "1 2 3",
        "1 25,50",
        "1 2345",
        "1 250 00",
        "1,5 120",
        "2.5 300",
        "1 250,50 0",
        "- 250",
        "1  250",
    ] {
        assert_eq!(DecimalMath::parse(input), None, "{input}");
    }
}

#[test]
fn aRepeatedSeparatorGroupsThousands() {
    let cases = [
        ("1,250,000", dec("1250000")),
        ("1.250.000", dec("1250000")),
        ("1,234,567.89", dec("1234567.89")),
        ("1.234.567,89", dec("1234567.89")),
        ("-1,250,000", dec("-1250000")),
        ("12,500.5", dec("12500.5")),
    ];
    for (input, expected) in cases {
        assert_eq!(DecimalMath::parse(input), Some(expected), "{input}");
    }
}

#[test]
fn rejectsASeparatorThatDoesNotGroupThousands() {
    for input in [
        "1,2.3",
        "1.2,3",
        "12,34.5",
        "1,2345.6",
        "12,34,567.89",
        "1,250,00",
        "1,25,000",
        ",250,000",
        "1,,250",
        "1.250.000,5,0",
    ] {
        assert_eq!(DecimalMath::parse(input), None, "{input}");
    }
}

#[test]
fn aLoneSeparatorIsDecimal() {
    assert_eq!(DecimalMath::parse("1,250"), Some(dec("1.25")));
    assert_eq!(DecimalMath::parse("1.250"), Some(dec("1.25")));
    assert_eq!(DecimalMath::parse("1,25"), Some(dec("1.25")));
    assert_eq!(DecimalMath::parse("83,125"), Some(dec("83.125")));
}

#[test]
fn rejectsDigitLookalikesFoundationWouldTruncate() {
    for input in ["1\u{00B2}", "2\u{0662}", "\u{00BD}", "\u{0665}", "1\u{2070}"] {
        assert_eq!(DecimalMath::parse(input), None, "{input}");
    }
}

#[test]
fn splitHandsTheRemainingUnitsToTheFirstShares() {
    let raws = |shares: Vec<AmountE4>| shares.into_iter().map(|s| s.raw).collect::<Vec<_>>();
    assert_eq!(raws(raw(10).split(3)), vec![4, 3, 3]);
    assert_eq!(raws(raw(-10).split(3)), vec![-4, -3, -3]);
    assert_eq!(raws(raw(2).split(5)), vec![1, 1, 0, 0, 0]);
    assert_eq!(raws(AmountE4::ZERO.split(3)), vec![0, 0, 0]);
}

#[test]
fn proportionalSharesAddUpAndTheLastTakesTheRest() {
    let rubles = raw(8_143_210);
    let weights: Vec<AmountE4> = [33_300, 33_300, 33_400].into_iter().map(raw).collect();
    let shares = rubles.allocated(&weights, raw(100_000));
    assert_eq!(shares.iter().map(|s| s.raw).collect::<Vec<_>>(), vec![2_711_689, 2_711_689, 2_719_832]);
    for count in 1..=7i64 {
        let uneven: Vec<AmountE4> = (1..=count).map(|i| raw(i * 7 + 3)).collect();
        let whole_amount = AmountE4::sum(uneven.clone());
        for amount in [raw(1_000_003), raw(-999_997), AmountE4::ZERO] {
            assert_eq!(AmountE4::sum(amount.allocated(&uneven, whole_amount)), amount);
        }
    }
}

#[test]
fn aShareBeyondTheRangeStopsAtTheEdgeInsteadOfBecomingZero() {
    let amount = raw(4_000_000_000_000_000_000);
    let weights = [raw(3), raw(-2)];
    let shares = amount.allocated(&weights, raw(1));
    assert_eq!(shares.first(), Some(&raw(i64::MAX)));
    assert_eq!(AmountE4::sum(shares), amount);
    let negative = raw(-4_000_000_000_000_000_000);
    let negative_shares = negative.allocated(&weights, raw(1));
    assert_eq!(negative_shares.first(), Some(&raw(i64::MIN)));
    assert_eq!(AmountE4::sum(negative_shares), negative);
}

#[test]
fn proportionalSharesOfNothingAreZero() {
    let weights = [raw(1), raw(2)];
    assert_eq!(raw(5).allocated(&weights, AmountE4::ZERO), vec![AmountE4::ZERO, AmountE4::ZERO]);
    assert!(raw(5).allocated(&[], raw(3)).is_empty());
    assert_eq!(raw(5).allocated(&[raw(3)], raw(3)), vec![raw(5)]);
}

#[test]
fn amountsOutsideTheInt64RangeAreRefused() {
    // Swift writes 1e30; a Rust decimal holds up to 7.9e28, so the same refusal is shown on 1e28.
    let big = dec("10000000000000000000000000000");
    assert_eq!(AmountE4::from_decimal(big), Err(CoreError::AmountOutOfRange));
    assert_eq!(AmountE4::from_decimal(-big), Err(CoreError::AmountOutOfRange));
    assert_eq!(raw(i64::MAX).adding(raw(1)), None);
    assert_eq!(raw(i64::MAX).adding(AmountE4::ZERO), Some(raw(i64::MAX)));
}

#[test]
fn sumsStopAtTheEdgeOfTheRangeInsteadOfTrapping() {
    assert_eq!(raw(i64::MAX) + raw(1), raw(i64::MAX));
    assert_eq!(raw(i64::MAX) - raw(-1), raw(i64::MAX));
    assert_eq!(raw(i64::MIN) + raw(-1), raw(i64::MIN));
    assert_eq!(raw(i64::MIN) - raw(1), raw(i64::MIN));
    assert_eq!(-raw(i64::MIN), raw(i64::MAX));
    let mut total = raw(i64::MAX - 1);
    total += raw(2);
    assert_eq!(total, raw(i64::MAX));
    let huge = raw(6_000_000_000_000_000_000);
    assert_eq!(AmountE4::sum([huge, huge]), raw(i64::MAX));
    assert_eq!(AmountE4::sum([-huge, -huge]), raw(i64::MIN));
    assert_eq!(raw(5) - raw(7), raw(-2));
}

#[test]
fn theInputLimitLeavesRoomForSums() {
    assert_eq!(AmountE4::INPUT_LIMIT.decimal(), Decimal::from(1_000_000_000_000i64));
    let many = vec![AmountE4::INPUT_LIMIT; 900];
    assert_eq!(AmountE4::sum(many).decimal(), Decimal::from(900) * AmountE4::INPUT_LIMIT.decimal());
}
