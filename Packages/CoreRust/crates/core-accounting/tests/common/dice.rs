//! `MoneyDice` of `MoneyDice.swift`: the seeded dice of the property tests (SplitMix64), the same
//! numbers for a seed on both sides.
#![allow(dead_code)]

use core_kit::AmountE4;
use core_kit::Decimal;

#[derive(Clone)]
pub struct MoneyDice {
    state: u64,
}

impl MoneyDice {
    pub fn new(seed: u64) -> Self {
        MoneyDice { state: seed }
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, bound: i64) -> i64 {
        (self.next() % bound.max(1) as u64) as i64
    }

    pub fn int(&mut self, low: i64, high: i64) -> i64 {
        low + self.below(high - low + 1)
    }

    pub fn chance(&mut self, percent: i64) -> bool {
        self.below(100) < percent
    }

    pub fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as i64) as usize].clone()
    }

    pub fn amount(&mut self, whole: i64) -> AmountE4 {
        AmountE4::new(self.int(100, whole * 100) * 100)
    }

    pub fn fine_amount(&mut self, whole: i64) -> AmountE4 {
        AmountE4::new(self.int(1, whole * 10_000))
    }

    pub fn shuffled<T: Clone>(&mut self, items: &[T]) -> Vec<T> {
        let mut result = items.to_vec();
        if result.len() <= 1 {
            return result;
        }
        for index in (1..result.len()).rev() {
            let other = self.below(index as i64 + 1) as usize;
            result.swap(index, other);
        }
        result
    }

    pub fn rounded(decimal: Decimal) -> AmountE4 {
        AmountE4::from_decimal(decimal).unwrap_or_default()
    }

    pub fn share(rub: AmountE4, taken: AmountE4, whole: AmountE4) -> AmountE4 {
        if whole.is_zero() {
            return AmountE4::ZERO;
        }
        if taken >= whole {
            return rub;
        }
        Self::scaled(rub, taken, whole)
    }

    pub fn scaled(amount: AmountE4, numerator: AmountE4, denominator: AmountE4) -> AmountE4 {
        if denominator.is_zero() {
            return AmountE4::ZERO;
        }
        let top = amount.raw as i128 * numerator.raw as i128;
        let bottom = denominator.raw as i128;
        let magnitude = (top.abs() * 2 + bottom.abs()) / (bottom.abs() * 2);
        AmountE4::new(if (top < 0) != (bottom < 0) { -magnitude } else { magnitude } as i64)
    }
}
