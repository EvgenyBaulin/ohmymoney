//! Port of EqualSplitPropertyTests.swift — splitting an amount into parts adds back to the whole.
#![allow(non_snake_case)]

use core_kit::kit::decimal_math as DecimalMath;
use core_kit::{AmountE4, Decimal};

struct SplitDice(u64);

impl SplitDice {
    fn int(&mut self, low: i64, high: i64) -> i64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        low + (z % (high - low + 1) as u64) as i64
    }
}

#[test]
fn equalPartsAddUpToTheWhole() {
    for seed in 1..=20u64 {
        let mut random = SplitDice(seed);
        for _ in 0..500 {
            let raw = random.int(-2_000_000_000, 2_000_000_000) * 1_000 + random.int(-999, 999);
            let count = random.int(1, 120);
            let amount = AmountE4::new(raw);
            let parts = amount.split(count);
            assert_eq!(parts.len() as i64, count);
            assert_eq!(parts.iter().map(|p| i128::from(p.raw)).sum::<i128>(), i128::from(raw), "{raw} / {count}");

            let weights = vec![AmountE4::new(1_000); count as usize];
            let whole = AmountE4::new(1_000 * count);
            let shares = amount.allocated(&weights, whole);
            assert_eq!(shares.len() as i64, count);
            assert_eq!(shares.iter().map(|p| i128::from(p.raw)).sum::<i128>(), i128::from(raw), "{raw} / {count}");
        }
    }
}

#[test]
fn aDecimalTotalSplitThroughDecimalMathLosesNothing() {
    for seed in 1..=20u64 {
        let mut random = SplitDice(seed.wrapping_add(77));
        for _ in 0..200 {
            let total = Decimal::from(random.int(1, 9_000_000_000)) / Decimal::from(10_000);
            let count = random.int(1, 60);
            let raw = DecimalMath::int64_rounding(total * Decimal::from(10_000)).unwrap();
            let parts = AmountE4::new(raw).split(count);
            let sum: Decimal = parts.iter().map(|p| p.decimal()).sum();
            assert_eq!(sum, DecimalMath::round(total, 4), "{total} / {count}");
        }
    }
}
