//! Exact fractions of a formula.
#![allow(non_snake_case)]

use core_parse::ExactFraction;

fn f(numerator: i128, denominator: i128) -> Option<ExactFraction> {
    ExactFraction::new(numerator, denominator)
}

fn gcd(first: u128, second: u128) -> u128 {
    let (mut a, mut b) = (first, second);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn rounded_units(numerator: i128, denominator: i128, digits: usize) -> i128 {
    let divisor = denominator.unsigned_abs();
    let mut result = numerator.unsigned_abs() / divisor;
    let mut rest = numerator.unsigned_abs() % divisor;
    for _ in 0..digits {
        let mut digit: u128 = 0;
        let mut accumulated: u128 = 0;
        for _ in 0..10 {
            accumulated += rest;
            if accumulated >= divisor {
                accumulated -= divisor;
                digit += 1;
            }
        }
        rest = accumulated;
        result = result * 10 + digit;
    }
    if rest * 2 >= divisor {
        result += 1;
    }
    if numerator < 0 { -(result as i128) } else { result as i128 }
}

struct FractionDice {
    state: u64,
}

impl FractionDice {
    fn new(seed: u64) -> Self {
        FractionDice { state: seed }
    }
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
    fn below(&mut self, bound: i128) -> i128 {
        i128::from(self.next() % (bound as u64))
    }
    fn signed(&mut self, bound: i128) -> i128 {
        if self.below(20) == 0 {
            return 0;
        }
        let magnitude = self.below(bound);
        if self.below(2) == 0 { -magnitude } else { magnitude }
    }
}

#[test]
fn lowestTerms() {
    let mut random = FractionDice::new(1);
    for _ in 0..20_000 {
        let numerator = random.signed(1_000_000_000);
        let denominator = random.signed(1_000_000_000);
        if denominator == 0 {
            assert_eq!(f(numerator, denominator), None);
            continue;
        }
        let fraction = f(numerator, denominator).unwrap();
        assert!(fraction.denominator > 0);
        assert_eq!(gcd(fraction.numerator.unsigned_abs(), fraction.denominator.unsigned_abs()), 1);
        assert_eq!(fraction.numerator * denominator, numerator * fraction.denominator);
    }
    assert_eq!(f(0, -5), f(0, 1));
    assert_eq!(f(6, -4), f(-3, 2));
    assert_eq!(f(i128::MIN, 1), None);
    assert_eq!(f(1, i128::MIN), None);
    assert_eq!(f(1, 0), None);
}

#[test]
fn theFourOperationsAreExact() {
    let mut random = FractionDice::new(2);
    for _ in 0..20_000 {
        let a = random.signed(1_000_000);
        let b = 1 + random.below(1_000_000);
        let c = random.signed(1_000_000);
        let d = 1 + random.below(1_000_000);
        let left = f(a, b).unwrap();
        let right = f(c, d).unwrap();
        let sum = left.adding(&right).unwrap();
        assert_eq!(sum.numerator * (b * d), (a * d + c * b) * sum.denominator);
        let difference = left.subtracting(&right).unwrap();
        assert_eq!(difference.numerator * (b * d), (a * d - c * b) * difference.denominator);
        let product = left.multiplied(&right).unwrap();
        assert_eq!(product.numerator * (b * d), (a * c) * product.denominator);
        if c == 0 {
            assert_eq!(left.divided(&right), None);
        } else {
            let quotient = left.divided(&right).unwrap();
            assert_eq!(quotient.numerator * (b * c), (a * d) * quotient.denominator);
            assert!(quotient.denominator > 0);
        }
        assert_eq!(left.negated(), f(-a, b));
        assert_eq!(left.is_zero(), a == 0);
    }
}

#[test]
fn aStepPastTheEdgeGivesNone() {
    let huge = f(i128::MAX, 1).unwrap();
    let one = f(1, 1).unwrap();
    let third = f(1, 3).unwrap();
    let tiny = f(1, i128::MAX).unwrap();
    assert_eq!(huge.adding(&one), None);
    assert_eq!(huge.negated().and_then(|h| h.subtracting(&one)), None);
    assert_eq!(huge.multiplied(&f(2, 1).unwrap()), None);
    assert_eq!(tiny.multiplied(&third), None);
    assert_eq!(tiny.divided(&f(3, 1).unwrap()), None);
    assert_eq!(third.adding(&tiny), None);
    assert_eq!(huge.multiplied(&tiny), Some(one));
    assert_eq!(huge.divided(&huge), Some(one));
    assert_eq!(ExactFraction::from_digits(&"9".repeat(39), "", 1), None);
    assert_eq!(ExactFraction::from_digits("0", &"1".repeat(39), 1), None);
    assert_eq!(ExactFraction::from_digits("1", "25", 1_000), f(1_250, 1));
    assert_eq!(ExactFraction::from_digits("0", "005", 1), f(1, 200));
}

#[test]
fn unitsAreRoundedHalfAwayFromZero() {
    let mut random = FractionDice::new(3);
    for index in 0..20_000 {
        let (numerator, denominator) = if index % 2 == 0 {
            let numerator = random.signed(10_000_000_000);
            (numerator, 1 + random.below(10_000_000))
        } else {
            let denominator = i128::MAX / (1 + random.below(1_000_000_000));
            let sign: i128 = if random.below(2) == 0 { 1 } else { -1 };
            let numerator = denominator / (1 + random.below(1_000)) * sign + random.signed(1_000);
            (numerator, denominator)
        };
        let Some(fraction) = f(numerator, denominator) else { continue };
        let expected = rounded_units(fraction.numerator, fraction.denominator, 4);
        assert_eq!(fraction.units(4), i64::try_from(expected).ok(), "{numerator}/{denominator}");
    }
    for (numerator, denominator, units) in [
        (1, 20_000, 1),
        (-1, 20_000, -1),
        (1, 20_001, 0),
        (3, 2, 15_000),
        (-1, 32, -313),
        (1, 3, 3_333),
        (2, 3, 6_667),
        (-2, 3, -6_667),
        (0, 7, 0),
    ] {
        assert_eq!(f(numerator, denominator).and_then(|x| x.units(4)), Some(units));
    }
    assert_eq!(f(i128::from(i64::MAX) + 1, 10_000).and_then(|x| x.units(4)), None);
    assert_eq!(f(i128::from(i64::MAX), 10_000).and_then(|x| x.units(4)), Some(i64::MAX));
}

#[test]
fn belowALimit() {
    let limit: i128 = 1_000;
    assert!(f(999_999, 1_000).unwrap().is_below(limit));
    assert!(!f(1_000, 1).unwrap().is_below(limit));
    assert!(!f(-1_000, 1).unwrap().is_below(limit));
    assert!(f(-2_999_999, 3_000).unwrap().is_below(limit));
    assert!(!f(3_000_001, 3_000).unwrap().is_below(limit));
    assert!(f(1, i128::MAX).unwrap().is_below(limit));
}
