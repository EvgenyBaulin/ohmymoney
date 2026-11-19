//! Port of CoreSample/SeededRandom.swift.

use core_kit::model::RandomSource;
use core_kit::{AmountE4, Uuid};

/// Deterministic pseudo-random source for synthetic data and tests: the same seed always produces
/// the same sequence, on every platform, and the same one the Swift core draws. Never backed by
/// the system generator, never touches floating point.
///
/// The core algorithm is SplitMix64 (Steele, Vigna & Bacik, 2014): one 64-bit state word advanced
/// by a fixed odd increment, then mixed through three multiply/xor-shift rounds. All arithmetic is
/// unsigned 64-bit with wraparound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeededRandom {
    state: u64,
}

impl SeededRandom {
    pub fn new(seed: u64) -> Self {
        SeededRandom { state: seed }
    }

    /// Advances the generator and returns the next 64-bit word.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform value in `0..bound` with no modulo bias: draws that land in the last, incomplete
    /// bucket of the 64-bit space are rejected and drawn again.
    fn uniform(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        let limit = u64::MAX - (u64::MAX % bound);
        let mut value = self.next();
        while value >= limit {
            value = self.next();
        }
        value % bound
    }

    /// Uniform integer in the closed range `low...high`, e.g. `1...31` for a day of month.
    pub fn int(&mut self, low: i64, high: i64) -> i64 {
        let span = (high.wrapping_sub(low) as u64).wrapping_add(1);
        low.wrapping_add(self.uniform(span) as i64)
    }

    /// Uniform integer in the half-open range `low..<high`; the range must not be empty.
    pub fn int_below(&mut self, low: i64, high: i64) -> i64 {
        assert!(low < high, "range must not be empty");
        self.int(low, high - 1)
    }

    /// True with probability `numerator / denominator`, e.g. `chance(1, 7)` for «about once a
    /// week», in plain integers.
    pub fn chance(&mut self, numerator: i64, denominator: i64) -> bool {
        assert!(denominator > 0 && numerator >= 0);
        self.uniform(denominator as u64) < numerator as u64
    }

    /// Picks one element uniformly at random.
    pub fn choice<T: Clone>(&mut self, items: &[T]) -> T {
        assert!(!items.is_empty(), "cannot choose from an empty collection");
        let index = self.int_below(0, items.len() as i64);
        items[index as usize].clone()
    }

    /// Picks one value with probability proportional to its (non-negative) weight.
    pub fn weighted_choice<T: Clone>(&mut self, items: &[(T, i64)]) -> T {
        assert!(!items.is_empty(), "cannot choose from an empty collection");
        let total: i64 = items.iter().map(|(_, weight)| (*weight).max(0)).sum();
        if total <= 0 {
            return items[0].0.clone();
        }
        let mut target = self.uniform(total as u64) as i64;
        for (value, weight) in items {
            let weight = (*weight).max(0);
            if target < weight {
                return value.clone();
            }
            target -= weight;
        }
        items[items.len() - 1].0.clone()
    }

    /// Amount scattered evenly within `±spread` of `center`, in the same stored units.
    pub fn amount(&mut self, center: AmountE4, spread: AmountE4) -> AmountE4 {
        let magnitude = spread.raw.unsigned_abs();
        if magnitude == 0 {
            return center;
        }
        let span = magnitude.wrapping_mul(2).wrapping_add(1);
        let offset = (self.uniform(span) as i64).wrapping_sub(magnitude as i64);
        AmountE4::new(center.raw.wrapping_add(offset))
    }

    /// A random `UUID` built from two draws, so every id of a synthetic set is reproducible from
    /// the seed alone: the bytes of the first draw, high first, then those of the second, with the
    /// version 4 and RFC 4122 variant bits set.
    pub fn next_uuid(&mut self) -> Uuid {
        let high = self.next();
        let low = self.next();
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&high.to_be_bytes());
        bytes[8..].copy_from_slice(&low.to_be_bytes());
        bytes[6] = (bytes[6] & 0x0F) | 0x40;
        bytes[8] = (bytes[8] & 0x3F) | 0x80;
        Uuid::from_bytes(bytes)
    }
}

impl RandomSource for SeededRandom {
    fn next_u64(&mut self) -> u64 {
        self.next()
    }
}
