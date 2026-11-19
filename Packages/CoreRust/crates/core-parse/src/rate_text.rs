//! A rate typed by hand — rubles for one unit of a currency, in the ↓ panel, the money-back
//! sheet or «Провести». A plain number reads exactly as rates always read (`decimal_math::parse`:
//! a lone separator is the decimal one, «83,125» is 83.125); a formula is worked out the way the
//! field of an amount works one out — «95,5/1,02», «1/0.0105», «(90+92)/2» —, its numbers read by
//! the same rule of rates, without the `k` of thousands. The result keeps `FRACTION_DIGITS`
//! digits: the rate of a weak currency has more of them than money has.

use core_kit::Decimal;
use core_kit::kit::{decimal_math, text};

use crate::expression::{ExpressionEvaluator, NumberRule};

pub struct RateText;

impl RateText {
    /// Fraction digits a rate worked out from a formula keeps: enough for a bank rate of a unit
    /// quoted per ten thousand (eight digits) with room to spare.
    pub const FRACTION_DIGITS: usize = 10;

    /// What `written` says as a number — of any sign —, or `None` for nothing typed, a
    /// half-typed formula or text that is no number.
    pub fn value(written: &str) -> Option<Decimal> {
        let trimmed = text::trimmed(written);
        if trimmed.is_empty() {
            return None;
        }
        if let Some(plain) = decimal_math::parse(trimmed) {
            return Some(plain);
        }
        if !Self::is_formula(trimmed) {
            return None;
        }
        ExpressionEvaluator::worked(trimmed, NumberRule::Rate, Self::FRACTION_DIGITS).ok()
    }

    /// The rate `written` says when it is one: a number above zero. A rate at or below zero, or
    /// text that does not read, is no rate.
    pub fn rate(written: &str) -> Option<Decimal> {
        Self::value(written).filter(|value| *value > Decimal::ZERO)
    }

    /// Whether the text is a formula rather than a plain number: a sign of arithmetic past a
    /// leading one, or an `x` glued to digits.
    pub fn is_formula(written: &str) -> bool {
        ExpressionEvaluator::is_formula(written)
    }
}
