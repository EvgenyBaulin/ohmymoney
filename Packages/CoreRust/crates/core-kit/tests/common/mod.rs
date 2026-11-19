//! Helpers the ported tests share: decimals and days written the way the Swift tests write them.
#![allow(dead_code)]

use core_kit::{AmountE4, DateOnly, Decimal, Instant};

/// `Decimal(string:)` of a literal the test knows is a number.
pub fn dec(text: &str) -> Decimal {
    core_kit::kit::decimal_math::decimal_from_plain(text).unwrap_or_else(|| panic!("not a decimal: {text}"))
}

pub fn day(year: i64, month: i64, day: i64) -> DateOnly {
    DateOnly::new(year, month, day)
}

pub fn raw(raw: i64) -> AmountE4 {
    AmountE4::new(raw)
}

pub fn whole(whole: i64) -> AmountE4 {
    AmountE4::whole(whole)
}

/// Seconds after an instant, as `addingTimeInterval` adds them.
pub fn plus(instant: Instant, seconds: i64) -> Instant {
    instant.adding_seconds(seconds)
}

/// A small deterministic generator for the property tests: SplitMix64, the generator the
/// Swift tests seed with a number too.
#[derive(Debug, Clone)]
pub struct Dice {
    state: u64,
}

impl Dice {
    pub fn new(seed: u64) -> Self {
        Dice { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `low..=high`.
    pub fn int(&mut self, low: i64, high: i64) -> i64 {
        let span = (high as i128 - low as i128 + 1) as u128;
        (low as i128 + (self.next_u64() as u128 % span) as i128) as i64
    }

    pub fn bool(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.int(0, items.len() as i64 - 1) as usize]
    }
}
