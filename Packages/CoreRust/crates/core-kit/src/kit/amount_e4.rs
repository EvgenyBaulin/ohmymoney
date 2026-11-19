//! Money amount stored as an integer number of 1/10000 units — the `*_e4` columns of the
//! schema. Every calculation goes through `Decimal`; floating point is never used for money.

use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::kit::core_error::CoreError;
use crate::kit::decimal_math;

/// An amount of money in units of 1/10000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AmountE4 {
    pub raw: i64,
}

impl AmountE4 {
    /// Number of stored units in one whole currency unit (one ruble, one dollar…).
    pub const UNITS_PER_WHOLE: i64 = 10_000;
    pub const ZERO: AmountE4 = AmountE4 { raw: 0 };

    /// The largest amount one operation may be typed with, either sign: a trillion whole
    /// units. No personal operation in any currency the Bank of Russia quotes comes near it,
    /// and more than nine hundred of them still add up inside what `i64` stored units can
    /// hold — so the total of a day, a month or a split of such amounts stays an exact number.
    pub const INPUT_LIMIT: AmountE4 = AmountE4 { raw: 1_000_000_000_000 * Self::UNITS_PER_WHOLE };

    pub const fn new(raw: i64) -> Self {
        AmountE4 { raw }
    }

    /// Whole units, refusing what leaves the range.
    pub fn checked_whole(whole: i64) -> Result<Self, CoreError> {
        whole.checked_mul(Self::UNITS_PER_WHOLE).map(Self::new).ok_or(CoreError::AmountOutOfRange)
    }

    /// Whole units. Where the Swift core traps on an amount out of range, this stops at the edge
    /// of the range: the core never panics. `checked_whole` refuses instead.
    pub const fn whole(whole: i64) -> Self {
        Self::new(whole.saturating_mul(Self::UNITS_PER_WHOLE))
    }

    /// Converts a decimal amount into stored units, rounding half away from zero.
    pub fn from_decimal(decimal: Decimal) -> Result<Self, CoreError> {
        let scaled = decimal.checked_mul(Decimal::from(Self::UNITS_PER_WHOLE)).ok_or(CoreError::AmountOutOfRange)?;
        decimal_math::int64_rounding(scaled).map(Self::new)
    }

    /// The amount in whole units, exactly.
    pub fn decimal(self) -> Decimal {
        Decimal::new(self.raw, 4)
    }

    pub fn is_zero(self) -> bool {
        self.raw == 0
    }

    pub fn is_negative(self) -> bool {
        self.raw < 0
    }

    /// The size of the amount; the smallest `i64` stops at the largest.
    pub fn magnitude(self) -> Self {
        Self::new(self.raw.checked_abs().unwrap_or(i64::MAX))
    }

    /// Overflow-safe addition for untrusted input (imports, archives): `None` past the range.
    pub fn adding(self, other: Self) -> Option<Self> {
        self.raw.checked_add(other.raw).map(Self::new)
    }

    /// Sums parts without losing a unit: plain integer addition, no intermediate rounding. A
    /// total that fits the range is exact whatever order the parts come in, and a total beyond
    /// the range stops at its edge, like `+`.
    pub fn sum<I: IntoIterator<Item = AmountE4>>(amounts: I) -> Self {
        // The running total wraps around like any two's-complement counter, and the laps it
        // makes are counted: the true total is the wrapped one plus that many times 2^64.
        let mut total: i64 = 0;
        let mut laps: i64 = 0;
        for amount in amounts {
            let (value, overflow) = total.overflowing_add(amount.raw);
            if overflow {
                laps += if amount.raw < 0 { -1 } else { 1 };
            }
            total = value;
        }
        match laps {
            l if l > 0 => Self::new(i64::MAX),
            l if l < 0 => Self::new(i64::MIN),
            _ => Self::new(total),
        }
    }

    /// Shares of this amount in proportion to `weights`, each weight measured against `whole` —
    /// the rule for the rubles of the parts of an operation: every share but the last is rounded
    /// half away from zero, and the last takes what is left, so the shares add up to the amount
    /// exactly. When the parts all lie on the side of their whole, no share lies on the other
    /// side of zero. With a zero `whole` every share is zero.
    pub fn allocated(self, weights: &[AmountE4], whole: AmountE4) -> Vec<AmountE4> {
        if weights.is_empty() {
            return Vec::new();
        }
        if whole.is_zero() {
            return vec![AmountE4::ZERO; weights.len()];
        }
        let mut shares: Vec<AmountE4> = Vec::with_capacity(weights.len());
        let mut distributed = AmountE4::ZERO;
        for weight in &weights[..weights.len() - 1] {
            // The product of two amounts needs up to 127 bits, the quotient is rounded exactly:
            // half away from zero on the true fraction.
            let share =
                AmountE4::new(rounded_quotient(i128::from(weight.raw) * i128::from(self.raw), i128::from(whole.raw)));
            shares.push(share);
            distributed += share;
        }
        let mut last = self - distributed;
        // A share before the last may round up by half a unit, and when the last is worth only a
        // unit or two itself it can end up past zero. When every part lies on the side of the
        // whole, the units come back from the shares before the last, one from each, the latest
        // first.
        let one_sided = weights.iter().all(|weight| !weight.is_zero() && (weight.raw < 0) == (whole.raw < 0));
        if one_sided && !self.is_zero() {
            let step: i64 = if self.raw < 0 { -1 } else { 1 };
            let mut index = shares.len();
            while !last.is_zero() && (last.raw < 0) != (self.raw < 0) && index > 0 {
                index -= 1;
                if !shares[index].is_zero() {
                    shares[index].raw -= step;
                    last.raw += step;
                }
            }
        }
        shares.push(last);
        shares
    }

    /// Splits an amount into `count` shares that add up exactly to the original. Remainder units
    /// are handed out one by one to the first shares.
    pub fn split(self, count: i64) -> Vec<AmountE4> {
        if count <= 0 {
            return Vec::new();
        }
        let base = self.raw / count;
        let remainder = self.raw % count;
        let step: i64 = if remainder < 0 { -1 } else { 1 };
        let mut shares = vec![AmountE4::new(base); usize::try_from(count).unwrap_or(0)];
        for share in shares.iter_mut().take(usize::try_from(remainder.unsigned_abs()).unwrap_or(0)) {
            share.raw += step;
        }
        shares
    }
}

/// `numerator / denominator` rounded half away from zero, stopping at the edges of `i64`.
fn rounded_quotient(numerator: i128, denominator: i128) -> i64 {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let rounded = if remainder.unsigned_abs() * 2 >= denominator.unsigned_abs() {
        if (numerator < 0) != (denominator < 0) { quotient - 1 } else { quotient + 1 }
    } else {
        quotient
    };
    i64::try_from(rounded).unwrap_or(if rounded < 0 { i64::MIN } else { i64::MAX })
}

// The arithmetic of money never traps. What is stored may hold any `i64` — an archive, a CSV, a
// row saved before `INPUT_LIMIT` existed — and the ledger adds it up on every open. A result
// that leaves the range stops at its edge instead; `adding` is there for input that has to be
// refused rather than clamped.

impl Add for AmountE4 {
    type Output = AmountE4;
    fn add(self, rhs: AmountE4) -> AmountE4 {
        AmountE4::new(self.raw.saturating_add(rhs.raw))
    }
}

impl Sub for AmountE4 {
    type Output = AmountE4;
    fn sub(self, rhs: AmountE4) -> AmountE4 {
        AmountE4::new(self.raw.saturating_sub(rhs.raw))
    }
}

impl Neg for AmountE4 {
    type Output = AmountE4;
    fn neg(self) -> AmountE4 {
        AmountE4::new(self.raw.checked_neg().unwrap_or(i64::MAX))
    }
}

impl AddAssign for AmountE4 {
    fn add_assign(&mut self, rhs: AmountE4) {
        *self = *self + rhs;
    }
}

impl SubAssign for AmountE4 {
    fn sub_assign(&mut self, rhs: AmountE4) {
        *self = *self - rhs;
    }
}
