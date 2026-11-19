//! Port of CoreKitTests/MoneyArithmeticPropertyTests.swift — «Money arithmetic against 128-bit
//! integers». Same seeds and the same SplitMix64 generator as the Swift suite; a shuffle uses a
//! Fisher–Yates of its own (the order is what is shuffled, not what is checked).
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::kit::currency_code::Money;
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::kit::decimal_math::{self as DecimalMath};
use core_kit::model::references::Rate;
use core_kit::{AmountE4, CoreError, CurrencyCode, DateOnly, Decimal};
use std::collections::{BTreeSet, HashMap};

fn power(exponent: i64) -> i128 {
    10i128.pow(exponent as u32)
}

fn rounded_half_away(numerator: i128, denominator: i128) -> i128 {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if remainder == 0 || remainder.unsigned_abs() * 2 < denominator.unsigned_abs() {
        return quotient;
    }
    if (numerator < 0) != (denominator < 0) { quotient - 1 } else { quotient + 1 }
}

fn clamped(value: i128) -> i64 {
    value.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

fn decimal(numerator: i64, digits: i64) -> Decimal {
    Decimal::new(numerator, digits as u32)
}

/// The generator of the Swift suite, step for step.
struct MoneyDice(Dice);

impl MoneyDice {
    fn new(seed: u64) -> Self {
        MoneyDice(Dice::new(seed))
    }
    fn next(&mut self) -> u64 {
        self.0.next_u64()
    }
    fn below(&mut self, bound: i64) -> i64 {
        (self.next() % bound as u64) as i64
    }
    fn raw_limit(&mut self, limit: i64) -> i64 {
        let magnitude = match self.below(6) {
            0 => self.below(100),
            1 => self.below(100_000_000),
            2 => (self.next() % limit as u64) as i64,
            3 => limit - self.below(3),
            4 => self.below(1_000_000) * 10_000,
            _ => (self.next() % (limit.min(100_000_000_000_000) as u64)) as i64,
        };
        if self.below(2) == 0 { -magnitude } else { magnitude }
    }
    fn raw(&mut self) -> i64 {
        self.raw_limit(i64::MAX)
    }
    fn decimal_parts(&mut self, max_digits: i64) -> (i64, i64) {
        let digits = self.below(max_digits + 1);
        let mut numerator = match self.below(4) {
            0 => self.below(1_000_000),
            1 => self.below(1_000) * 10 + 5,
            2 => self.next() as i64,
            _ => self.below(i64::MAX),
        };
        if self.below(2) == 0 {
            numerator = if numerator == i64::MIN { i64::MAX } else { -numerator };
        }
        (numerator, digits)
    }
    fn shuffle<T>(&mut self, items: &mut [T]) {
        for index in (1..items.len()).rev() {
            let other = self.below(index as i64 + 1) as usize;
            items.swap(index, other);
        }
    }
}

#[test]
fn roundingIsHalfAwayFromZero() {
    let mut random = MoneyDice::new(5);
    for _ in 0..30_000 {
        let (numerator, digits) = random.decimal_parts(8);
        let value = decimal(numerator, digits);
        let scale = random.below(5);
        let rounded = DecimalMath::round(value, scale);
        if scale >= digits {
            assert_eq!(rounded, value, "{value} to {scale}");
            continue;
        }
        let expected = rounded_half_away(numerator as i128, power(digits - scale));
        assert_eq!(rounded, decimal(expected as i64, scale), "{value} to {scale}");
    }
}

#[test]
fn tiesGoAwayFromZero() {
    let cases = [
        ("2.5", 0, "3"),
        ("-2.5", 0, "-3"),
        ("0.5", 0, "1"),
        ("-0.5", 0, "-1"),
        ("1.45", 1, "1.5"),
        ("-1.45", 1, "-1.5"),
        ("0.00005", 4, "0.0001"),
        ("-0.00005", 4, "-0.0001"),
        ("0.000049999", 4, "0"),
        ("2.4999999999", 0, "2"),
        ("999.995", 2, "1000"),
        ("-999.995", 2, "-1000"),
        ("0.125", 2, "0.13"),
        ("0.135", 2, "0.14"),
    ];
    for (value, scale, expected) in cases {
        assert_eq!(DecimalMath::round(dec(value), scale), dec(expected), "{value}");
    }
}

#[test]
fn decimalsBecomeStoredUnits() {
    let mut random = MoneyDice::new(10_000);
    for _ in 0..30_000 {
        let (numerator, digits) = random.decimal_parts(12);
        let value = decimal(numerator, digits);
        let units = if digits >= 4 {
            rounded_half_away(numerator as i128, power(digits - 4))
        } else {
            numerator as i128 * power(4 - digits)
        };
        match i64::try_from(units) {
            Ok(expected) => assert_eq!(AmountE4::from_decimal(value), Ok(raw(expected)), "{value}"),
            Err(_) => assert_eq!(AmountE4::from_decimal(value), Err(CoreError::AmountOutOfRange), "{value}"),
        }
        let whole_units = rounded_half_away(numerator as i128, power(digits));
        match i64::try_from(whole_units) {
            Ok(expected) => assert_eq!(DecimalMath::int64_rounding(value), Ok(expected), "{value}"),
            Err(_) => assert_eq!(DecimalMath::int64_rounding(value), Err(CoreError::AmountOutOfRange), "{value}"),
        }
    }
}

/// Swift checks NaN here as well; a Rust decimal has no NaN — an operation that would make one
/// is a checked one that fails instead.
#[test]
fn theEdgesOfTheRange() {
    let max = Decimal::from(i64::MAX);
    let min = Decimal::from(i64::MIN);
    assert_eq!(DecimalMath::int64_rounding(max), Ok(i64::MAX));
    assert_eq!(DecimalMath::int64_rounding(max + dec("0.4")), Ok(i64::MAX));
    assert_eq!(DecimalMath::int64_rounding(max + dec("0.5")), Err(CoreError::AmountOutOfRange));
    assert_eq!(DecimalMath::int64_rounding(min), Ok(i64::MIN));
    assert_eq!(DecimalMath::int64_rounding(min - dec("0.4")), Ok(i64::MIN));
    assert_eq!(DecimalMath::int64_rounding(min - dec("0.5")), Err(CoreError::AmountOutOfRange));
    assert_eq!(AmountE4::from_decimal(dec("922337203685477.58075")), Err(CoreError::AmountOutOfRange));
    assert_eq!(AmountE4::from_decimal(dec("922337203685477.58074")), Ok(raw(i64::MAX)));
    assert_eq!(AmountE4::from_decimal(dec("-922337203685477.58084")), Ok(raw(i64::MIN)));
}

#[test]
fn plusAndMinusClamp() {
    let mut random = MoneyDice::new(64);
    for _ in 0..40_000 {
        let left = random.raw();
        let right = random.raw();
        let (a, b) = (raw(left), raw(right));
        assert_eq!((a + b).raw, clamped(left as i128 + right as i128));
        assert_eq!((a - b).raw, clamped(left as i128 - right as i128));
        assert_eq!((-a).raw, clamped(-(left as i128)));
        let exact = i64::try_from(left as i128 + right as i128).ok();
        assert_eq!(a.adding(b).map(|s| s.raw), exact);
    }
}

#[test]
fn aSumThatFitsIsExactInEveryOrder() {
    let max = raw(i64::MAX);
    let min = raw(i64::MIN);
    let one = raw(1);
    assert_eq!(AmountE4::sum([max, one, -one]), max);
    assert_eq!(AmountE4::sum([one, max, -one]), max);
    assert_eq!(AmountE4::sum([max, max, min, min]).raw, -2);
    assert_eq!(AmountE4::sum([min, -one, one]), min);
    assert_eq!(AmountE4::sum([max, max, min]).raw, i64::MAX - 1);
    let edges_values = [i64::MIN, i64::MAX, i64::MIN + 1, i64::MAX - 1, 1, -1, 0];
    let mut edges = MoneyDice::new(127);
    for _ in 0..5_000 {
        let count = 1 + edges.below(10);
        let raws: Vec<i64> = (0..count).map(|_| edges_values[edges.below(7) as usize]).collect();
        let exact: i128 = raws.iter().map(|r| *r as i128).sum();
        let mut amounts: Vec<AmountE4> = raws.iter().map(|r| raw(*r)).collect();
        assert_eq!(AmountE4::sum(amounts.clone()).raw, clamped(exact), "{raws:?}");
        edges.shuffle(&mut amounts);
        assert_eq!(AmountE4::sum(amounts).raw, clamped(exact), "{raws:?}");
    }
    let mut random = MoneyDice::new(128);
    for _ in 0..5_000 {
        let count = 1 + random.below(8);
        let raws: Vec<i64> = (0..count).map(|_| random.raw()).collect();
        let exact: i128 = raws.iter().map(|r| *r as i128).sum();
        let amounts: Vec<AmountE4> = raws.iter().map(|r| raw(*r)).collect();
        assert_eq!(AmountE4::sum(amounts.clone()).raw, clamped(exact));
        assert_eq!(AmountE4::sum(amounts.into_iter().rev()).raw, clamped(exact));
    }
}

#[test]
fn amountsWithinTheLimitAddUpExactly() {
    let mut random = MoneyDice::new(900);
    for _ in 0..2_000 {
        let count = 1 + random.below(40);
        let raws: Vec<i64> = (0..count).map(|_| random.raw_limit(AmountE4::INPUT_LIMIT.raw)).collect();
        let exact: i128 = raws.iter().map(|r| *r as i128).sum();
        assert_eq!(AmountE4::sum(raws.iter().map(|r| raw(*r))).raw as i128, exact);
    }
}

#[test]
fn equalSplitsAddUpAndAreEven() {
    let mut random = MoneyDice::new(3);
    for _ in 0..20_000 {
        let value = random.raw();
        let count = 1 + random.below(30);
        let shares = raw(value).split(count);
        assert_eq!(shares.len() as i64, count);
        assert_eq!(shares.iter().map(|s| s.raw as i128).sum::<i128>(), value as i128);
        let magnitudes: Vec<u64> = shares.iter().map(|s| s.raw.unsigned_abs()).collect();
        assert!(magnitudes.iter().max().unwrap() - magnitudes.iter().min().unwrap() <= 1);
        let mut sorted = magnitudes.clone();
        sorted.sort_by(|a, b| b.cmp(a));
        assert_eq!(magnitudes, sorted);
        assert!(shares.iter().all(|s| s.raw == 0 || (s.raw < 0) == (value < 0)));
    }
    assert!(raw(5).split(0).is_empty());
    assert!(raw(5).split(-3).is_empty());
}

#[test]
fn proportionalSharesMatchTheModel() {
    let mut random = MoneyDice::new(8_143_210);
    let limit = AmountE4::INPUT_LIMIT.raw;
    for _ in 0..20_000 {
        let count = 1 + random.below(8);
        let negative = random.below(5) == 0;
        let weights: Vec<AmountE4> = (0..count)
            .map(|_| {
                let magnitude = 1 + random.raw_limit(limit / 16).unsigned_abs() as i64;
                raw(if negative { -magnitude } else { magnitude })
            })
            .collect();
        let all = AmountE4::sum(weights.clone());
        let amount = raw(random.raw_limit(limit));
        let shares = amount.allocated(&weights, all);
        assert_eq!(shares.len() as i64, count);
        assert_eq!(AmountE4::sum(shares.clone()).raw, amount.raw);
        let rounded: Vec<i128> = weights[..weights.len() - 1]
            .iter()
            .map(|w| rounded_half_away(w.raw as i128 * amount.raw as i128, all.raw as i128))
            .collect();
        let rest = amount.raw as i128 - rounded.iter().sum::<i128>();
        if !(rest == 0 || (rest < 0) == (amount.raw < 0)) {
            continue;
        }
        for (share, expected) in shares.iter().zip(rounded.iter()) {
            assert_eq!(share.raw as i128, *expected);
        }
    }
}

#[test]
fn noShareCrossesZero() {
    let quarter = vec![raw(1); 4];
    let shares = raw(2).allocated(&quarter, raw(4));
    assert!(shares.iter().all(|s| s.raw >= 0));
    assert_eq!(AmountE4::sum(shares), raw(2));
    let negated: Vec<AmountE4> = quarter.iter().map(|q| -*q).collect();
    let negative = raw(-2).allocated(&negated, raw(-4));
    assert!(negative.iter().all(|s| s.raw <= 0));
    assert_eq!(AmountE4::sum(negative), raw(-2));

    let mut random = MoneyDice::new(40_000);
    for _ in 0..20_000 {
        let count = 2 + random.below(9);
        let weights: Vec<AmountE4> = (0..count).map(|_| raw(1 + random.below(5))).collect();
        let all = AmountE4::sum(weights.clone());
        let sign: i64 = if random.below(2) == 0 { 1 } else { -1 };
        let amount = raw(sign * random.below(3 * count));
        let signed: Vec<AmountE4> = weights.iter().map(|w| raw(sign * w.raw)).collect();
        let shares = amount.allocated(&signed, raw(sign * all.raw));
        assert_eq!(AmountE4::sum(shares.clone()), amount);
        assert!(shares.iter().all(|s| s.raw == 0 || (s.raw < 0) == (sign < 0)));
        let rounded: Vec<i128> = signed[..signed.len() - 1]
            .iter()
            .map(|w| rounded_half_away(w.raw as i128 * amount.raw as i128, (sign * all.raw) as i128))
            .collect();
        let mut gave: Vec<usize> = Vec::new();
        for (index, expected) in rounded.iter().enumerate() {
            let share = shares[index].raw as i128;
            assert!(share == *expected || share == expected - sign as i128);
            if share != *expected {
                gave.push(index);
            }
        }
        let non_zero: Vec<usize> = (0..rounded.len()).filter(|i| rounded[*i] != 0).collect();
        assert_eq!(gave, non_zero[non_zero.len() - gave.len()..].to_vec());
    }
}

#[test]
fn equalSplitsOfTheEdges() {
    for value in [i64::MIN, i64::MIN + 1, i64::MAX, i64::MAX - 1] {
        for count in [1, 2, 3, 7, 10, 1_000] {
            let shares = raw(value).split(count);
            assert_eq!(shares.iter().map(|s| s.raw as i128).sum::<i128>(), value as i128);
            let magnitudes: Vec<u64> = shares.iter().map(|s| s.raw.unsigned_abs()).collect();
            assert!(magnitudes.iter().max().unwrap() - magnitudes.iter().min().unwrap() <= 1);
            assert!(shares.iter().all(|s| (s.raw < 0) == (value < 0)));
        }
    }
    assert_eq!(raw(i64::MIN).split(1), vec![raw(i64::MIN)]);
    assert_eq!(
        raw(i64::MIN).split(3).iter().map(|s| s.raw).collect::<Vec<_>>(),
        vec![-3_074_457_345_618_258_603, -3_074_457_345_618_258_603, -3_074_457_345_618_258_602]
    );
}

#[test]
fn sharesOfTheEdges() {
    let (one, two) = (raw(1), raw(2));
    let (min, max) = (raw(i64::MIN), raw(i64::MAX));
    let raws = |v: Vec<AmountE4>| v.into_iter().map(|s| s.raw).collect::<Vec<_>>();
    assert_eq!(raws(min.allocated(&[one, one], two)), vec![-4_611_686_018_427_387_904, -4_611_686_018_427_387_904]);
    assert_eq!(
        raws(min.allocated(&[-one, -two], raw(-3))),
        vec![-3_074_457_345_618_258_603, -6_148_914_691_236_517_205]
    );
    assert_eq!(raws(max.allocated(&[one, two], raw(3))), vec![3_074_457_345_618_258_602, 6_148_914_691_236_517_205]);
    assert_eq!(min.allocated(&[min, AmountE4::ZERO], min), vec![min, AmountE4::ZERO]);
    assert_eq!(max.allocated(&[max], max), vec![max]);
    let mut random = MoneyDice::new(9_223);
    for _ in 0..5_000 {
        let edge: i64 = if random.below(2) == 0 { i64::MIN } else { i64::MAX };
        let amount = raw(if random.below(2) == 0 { edge - edge.signum() * random.below(3) } else { random.raw() });
        let count = 1 + random.below(6);
        let negative = random.below(2) == 0;
        let weights: Vec<AmountE4> = (0..count)
            .map(|_| {
                let magnitude = 1 + random.raw_limit(i64::MAX / 8).unsigned_abs() as i64;
                raw(if negative { -magnitude } else { magnitude })
            })
            .collect();
        let all = AmountE4::sum(weights.clone());
        let shares = amount.allocated(&weights, all);
        assert_eq!(shares.len() as i64, count);
        assert_eq!(shares.iter().map(|s| s.raw as i128).sum::<i128>(), amount.raw as i128);
        assert!(shares.iter().all(|s| s.is_zero() || s.is_negative() == amount.is_negative()));
    }
}

#[test]
fn sharesOfTheWholeByItsPartsAreTheParts() {
    let mut random = MoneyDice::new(21);
    for _ in 0..5_000 {
        let count = 1 + random.below(8);
        let parts: Vec<AmountE4> =
            (0..count).map(|_| raw(1 + random.raw_limit(100_000_000_000).unsigned_abs() as i64)).collect();
        let all = AmountE4::sum(parts.clone());
        assert_eq!(all.allocated(&parts, all), parts);
    }
}

#[test]
fn rublesAtARatePerNominal() {
    let mut random = MoneyDice::new(21_490);
    for _ in 0..20_000 {
        let value = random.raw_limit(AmountE4::INPUT_LIMIT.raw);
        let quoted = 1 + random.below(2_000_000_000);
        let nominal = [1i64, 1, 1, 10, 100, 1_000, 10_000][random.below(7) as usize];
        let rate = Rate::new(day(2026, 9, 26), CurrencyCode::new("XXX"), decimal(quoted, 4), nominal);
        let exact = rounded_half_away(value as i128 * quoted as i128, 10_000 * nominal as i128);
        match i64::try_from(exact) {
            Ok(expected) => assert_eq!(rate.to_rubles(raw(value)), Ok(raw(expected))),
            Err(_) => assert_eq!(rate.to_rubles(raw(value)), Err(CoreError::AmountOutOfRange)),
        }
        assert_eq!(rate.per_unit() * Decimal::from(nominal), decimal(quoted, 4));
    }
}

#[test]
fn theRateOfADayMatchesAPlainScan() {
    let mut random = MoneyDice::new(1_609);
    let usd = CurrencyCode::usd();
    for _ in 0..500 {
        let mut days = BTreeSet::new();
        for _ in 0..(1 + random.below(20)) {
            days.insert(DateOnly::new(2026, 1 + random.below(12), 1 + random.below(28)));
        }
        let mut ordered: Vec<DateOnly> = days.into_iter().collect();
        random.shuffle(&mut ordered);
        let series: Vec<DayRate> =
            ordered.iter().map(|d| DayRate::new(*d, decimal(1 + random.below(1_000_000), 4))).collect();
        let rates = DayRates::new(HashMap::from([(usd.clone(), series.clone())]));
        for _ in 0..20 {
            let asked = DateOnly::new(2026, 1 + random.below(12), 1 + random.below(28));
            let on_or_before = series.iter().filter(|r| r.day <= asked).max_by_key(|r| r.day);
            let first = series.iter().min_by_key(|r| r.day);
            assert_eq!(rates.per_unit(&usd, asked), on_or_before.or(first).map(|r| r.per_unit), "{asked}");
        }
        assert_eq!(rates.per_unit(&CurrencyCode::rub(), day(2026, 5, 5)), Some(Decimal::ONE));
        assert_eq!(rates.per_unit(&CurrencyCode::eur(), day(2026, 5, 5)), None);
    }
}

#[test]
fn amountsEncodeAsTheirUnits() {
    let mut random = MoneyDice::new(77);
    let mut raws = vec![i64::MAX, i64::MIN, 0, 1, -1];
    raws.extend((0..500).map(|_| random.raw()));
    for value in raws {
        let data = serde_json::to_string(&[raw(value)]).unwrap();
        assert_eq!(data, format!("[{value}]"));
        assert_eq!(serde_json::from_str::<Vec<AmountE4>>(&data).unwrap(), vec![raw(value)]);
    }
    assert!(serde_json::from_str::<Vec<AmountE4>>("[1.5]").is_err());
    assert!(serde_json::from_str::<Vec<AmountE4>>("[9223372036854775808]").is_err());
}

#[test]
fn currencyCodesAreCapitals() {
    assert_eq!(CurrencyCode::new("usd"), CurrencyCode::usd());
    assert_eq!(CurrencyCode::new("Kzt").code, "KZT");
    let decoded: Vec<CurrencyCode> = serde_json::from_str("[\"eur\"]").unwrap();
    assert_eq!(decoded, vec![CurrencyCode::eur()]);
    assert_eq!(serde_json::to_string(&[CurrencyCode::new("gel")]).unwrap(), "[\"GEL\"]");
    assert_eq!(Money::rubles(dec("0.00005")).unwrap().amount, raw(1));
    assert_eq!(Money::from_decimal(dec("-1.23455"), CurrencyCode::usd()).unwrap().amount.raw, -12_346);
}
