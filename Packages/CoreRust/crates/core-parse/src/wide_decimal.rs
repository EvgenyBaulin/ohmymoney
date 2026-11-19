//! The decimal a formula falls back on once its exact fraction no longer fits: a mantissa of
//! 128 bits and a decimal exponent from −128 to 127, the shape of Foundation's `Decimal`. The
//! 28 digits of `rust_decimal` are not enough here: «1/3/7/…/113*3*7*…*113» divides down past
//! 10^−28, and the figure must still come back to 1. Every step rounds half away from zero to
//! the 128 bits of the mantissa, as Foundation's plain rounding does.

use crate::exact_fraction::{wide_divide, wide_product};
use core_kit::Decimal;

const MIN_EXPONENT: i32 = -128;
const MAX_EXPONENT: i32 = 127;

/// A 256-bit magnitude as (high, low).
type Wide = (u128, u128);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WideDecimal {
    negative: bool,
    mantissa: u128,
    exponent: i32,
}

fn wide_times_ten(value: Wide) -> Option<Wide> {
    let (carry, low) = wide_product(value.1, 10);
    let high = value.0.checked_mul(10)?.checked_add(carry)?;
    Some((high, low))
}

/// `value / 10` and the digit dropped.
fn wide_tenth(value: Wide) -> (Wide, u128) {
    let high = value.0 / 10;
    let (low, remainder) = wide_divide(value.0 % 10, value.1, 10);
    ((high, low), remainder)
}

fn wide_add(a: Wide, b: Wide) -> Wide {
    let (low, carry) = a.1.overflowing_add(b.1);
    (a.0 + b.0 + u128::from(carry), low)
}

fn wide_sub(a: Wide, b: Wide) -> Wide {
    let (low, borrow) = a.1.overflowing_sub(b.1);
    (a.0 - b.0 - u128::from(borrow), low)
}

impl WideDecimal {
    /// The digits of a typed number the way Foundation's `Decimal(string:)` takes them: digits
    /// past what 128 bits hold are dropped, a whole digit dropped raises the exponent; `None`
    /// past the largest exponent.
    pub(crate) fn from_digits(negative: bool, integer: &str, fraction: &str) -> Option<Self> {
        let mut mantissa: u128 = 0;
        let mut exponent: i32 = 0;
        let mut full = false;
        for digit in integer.bytes() {
            let value = u128::from(digit - b'0');
            match mantissa.checked_mul(10).and_then(|m| m.checked_add(value)) {
                Some(next) if !full => mantissa = next,
                _ => {
                    full = true;
                    exponent += 1;
                }
            }
        }
        if !full {
            for digit in fraction.bytes() {
                let value = u128::from(digit - b'0');
                match mantissa.checked_mul(10).and_then(|m| m.checked_add(value)) {
                    Some(next) => {
                        mantissa = next;
                        exponent -= 1;
                    }
                    None => break,
                }
            }
        }
        if exponent > MAX_EXPONENT {
            return None;
        }
        Self::fitted(negative, (0, mantissa), exponent)
    }

    pub(crate) fn from_decimal(value: Decimal) -> Self {
        let mantissa = value.mantissa();
        WideDecimal { negative: mantissa < 0, mantissa: mantissa.unsigned_abs(), exponent: -(value.scale() as i32) }
    }

    /// A 256-bit magnitude brought into 128 bits and the exponent range, the dropped digits
    /// rounded half away from zero; `None` past the largest exponent — Foundation's NaN.
    fn fitted(negative: bool, magnitude: Wide, exponent: i32) -> Option<Self> {
        let (mut magnitude, mut exponent) = (magnitude, exponent);
        let mut dropped = 0;
        let mut any_dropped = false;
        while magnitude.0 != 0 || exponent < MIN_EXPONENT {
            if magnitude == (0, 0) {
                return Some(WideDecimal { negative: false, mantissa: 0, exponent: 0 });
            }
            let (tenth, digit) = wide_tenth(magnitude);
            magnitude = tenth;
            dropped = digit;
            any_dropped = true;
            exponent += 1;
        }
        let mut mantissa = magnitude.1;
        if any_dropped && dropped >= 5 {
            match mantissa.checked_add(1) {
                Some(next) => mantissa = next,
                None => {
                    // One more than 128 bits holds: a digit less, rounded again.
                    mantissa = mantissa / 10 + u128::from(mantissa % 10 >= 5);
                    exponent += 1;
                }
            }
        }
        if exponent > MAX_EXPONENT {
            return None;
        }
        if mantissa == 0 {
            return Some(WideDecimal { negative: false, mantissa: 0, exponent: 0 });
        }
        Some(WideDecimal { negative, mantissa, exponent })
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.mantissa == 0
    }

    pub(crate) fn negated(self) -> Self {
        if self.is_zero() { self } else { WideDecimal { negative: !self.negative, ..self } }
    }

    pub(crate) fn adding(self, other: Self) -> Option<Self> {
        if other.is_zero() {
            return Some(self);
        }
        if self.is_zero() {
            return Some(other);
        }
        // The figure with the larger exponent is scaled up to the other's; where 256 bits end,
        // the other one loses its last digits instead.
        let (high, low) = if self.exponent >= other.exponent { (self, other) } else { (other, self) };
        let mut big: Wide = (0, high.mantissa);
        let mut big_exponent = high.exponent;
        while big_exponent > low.exponent {
            match wide_times_ten(big).filter(|scaled| scaled.0 < u128::MAX / 20) {
                Some(scaled) => {
                    big = scaled;
                    big_exponent -= 1;
                }
                None => break,
            }
        }
        let mut small: Wide = (0, low.mantissa);
        let mut small_exponent = low.exponent;
        let mut dropped = 0;
        let mut any_dropped = false;
        while small_exponent < big_exponent {
            let (tenth, digit) = wide_tenth(small);
            small = tenth;
            dropped = digit;
            any_dropped = true;
            small_exponent += 1;
        }
        if any_dropped && dropped >= 5 {
            small = wide_add(small, (0, 1));
        }
        if high.negative == low.negative {
            return Self::fitted(high.negative, wide_add(big, small), big_exponent);
        }
        if big >= small {
            Self::fitted(high.negative, wide_sub(big, small), big_exponent)
        } else {
            Self::fitted(low.negative, wide_sub(small, big), big_exponent)
        }
    }

    pub(crate) fn subtracting(self, other: Self) -> Option<Self> {
        self.adding(other.negated())
    }

    pub(crate) fn multiplied(self, other: Self) -> Option<Self> {
        let product = wide_product(self.mantissa, other.mantissa);
        Self::fitted(self.negative != other.negative, product, self.exponent + other.exponent)
    }

    /// `None` for a zero divisor as well; the parser refuses one before it gets here.
    pub(crate) fn divided(self, other: Self) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(self);
        }
        // The dividend is widened by tens as far as 256 bits allow, so the quotient keeps every
        // digit the mantissa can hold.
        let mut dividend: Wide = (0, self.mantissa);
        let mut exponent = self.exponent - other.exponent;
        while let Some(scaled) = wide_times_ten(dividend).filter(|scaled| scaled.0 < u128::MAX / 20) {
            dividend = scaled;
            exponent -= 1;
        }
        let quotient_high = dividend.0 / other.mantissa;
        let (quotient_low, _) = wide_divide(dividend.0 % other.mantissa, dividend.1, other.mantissa);
        Self::fitted(self.negative != other.negative, (quotient_high, quotient_low), exponent)
    }

    /// Whether the magnitude is below `10^power`.
    pub(crate) fn is_below_power_of_ten(&self, power: i32) -> bool {
        if self.is_zero() {
            return true;
        }
        let digits = self.mantissa.checked_ilog10().map_or(1, |d| d as i32 + 1);
        digits + self.exponent <= power
    }

    /// The figure rounded half away from zero to `scale` fraction digits, as whole units of
    /// `10^−scale`; `None` when the units do not fit 128 bits.
    pub(crate) fn units(&self, scale: u32) -> Option<i128> {
        let shift = self.exponent + scale as i32;
        let magnitude: u128 = if shift >= 0 {
            let factor = 10u128.checked_pow(shift as u32)?;
            self.mantissa.checked_mul(factor)?
        } else {
            let mut value: Wide = (0, self.mantissa);
            let mut dropped = 0;
            for _ in 0..(-shift) {
                let (tenth, digit) = wide_tenth(value);
                value = tenth;
                dropped = digit;
                if value == (0, 0) && digit == 0 {
                    break;
                }
            }
            value.1 + u128::from(dropped >= 5)
        };
        let signed = i128::try_from(magnitude).ok()?;
        Some(if self.negative { -signed } else { signed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> WideDecimal {
        WideDecimal::from_decimal(text.parse().unwrap())
    }

    #[test]
    fn the_four_operations_keep_their_digits() {
        assert_eq!(wide("1").divided(wide("3")).unwrap().multiplied(wide("3")).unwrap().units(4), Some(10_000));
        assert_eq!(wide("2.5").adding(wide("-0.0001")).unwrap().units(4), Some(24_999));
        assert_eq!(wide("2").subtracting(wide("5")).unwrap().units(0), Some(-3));
        assert_eq!(wide("0.00015").units(4), Some(2));
        assert_eq!(wide("-0.00015").units(4), Some(-2));
        assert!(wide("999").is_below_power_of_ten(3));
        assert!(!wide("1000").is_below_power_of_ten(3));
    }
}
