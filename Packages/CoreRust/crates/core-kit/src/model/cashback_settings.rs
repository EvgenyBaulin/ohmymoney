//! Port of CoreKit/Model/CashbackSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// How the bank of an account rounds the cashback of one purchase: to what, and which way. The
/// expectation follows the account's setting, so it comes out as the bank pays it.
///
/// The magnitude is rounded and the sign kept, so a refund of no purchase takes back what the
/// purchase would have given: «down» goes toward zero, «up» away from it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashbackRounding {
    pub precision: Precision,
    pub direction: Direction,
}

impl Default for CashbackRounding {
    fn default() -> Self {
        CashbackRounding { precision: Precision::Whole, direction: Direction::Nearest }
    }
}

string_enum! {
    pub enum Precision {
        /// Whole units of the currency.
        Whole = "whole",
        /// Cents (kopecks).
        Cents = "cents",
    }
}

string_enum! {
    pub enum Direction {
        /// The nearest, a half away from zero.
        Nearest = "nearest",
        Down = "down",
        Up = "up",
    }
}

/// When the bank of an account pays the cashback out: with the purchase, or by a day of the
/// month after it. An account that has not said (`PaymentMethod.cashbackPayout == nil`) is not
/// guessed for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashbackPayout {
    pub timing: Timing,
    /// 1…31, only when `later`: the day of the next month by which the bank has paid. A month
    /// without that day ends on its last day, so 31 is «by the end of the month».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<i64>,
}

impl Default for CashbackPayout {
    fn default() -> Self {
        CashbackPayout { timing: Default::default(), day: Default::default() }
    }
}

string_enum! {
    pub enum Timing {
        /// With the purchase.
        Immediately = "immediately",
        /// By a day of the month after the purchase's.
        Later = "later",
    }
}

impl CashbackRounding {
    pub fn standard() -> Self {
        Self::default()
    }

    /// The cashback of one purchase rounded the way the bank rounds it; the sign stays.
    pub fn apply(&self, value: Decimal) -> Decimal {
        let scale = if self.precision == Precision::Whole { 0 } else { 2 };
        let magnitude = value.abs();
        let rounded = match self.direction {
            Direction::Nearest => decimal_math::round(magnitude, scale),
            Direction::Down => decimal_math::round_with(magnitude, scale, decimal_math::RoundingMode::Down),
            Direction::Up => decimal_math::round_with(magnitude, scale, decimal_math::RoundingMode::Up),
        };
        if value < Decimal::ZERO { -rounded } else { rounded }
    }
}

impl CashbackPayout {
    pub const IMMEDIATELY: CashbackPayout = CashbackPayout { timing: Timing::Immediately, day: None };

    pub fn later(day: i64) -> Option<Self> {
        (1..=31).contains(&day).then_some(CashbackPayout { timing: Timing::Later, day: Some(day) })
    }

    pub fn from_stored(timing: Timing, stored_day: Option<i64>) -> Option<Self> {
        match timing {
            Timing::Immediately => stored_day.is_none().then_some(Self::IMMEDIATELY),
            Timing::Later => Self::later(stored_day?),
        }
    }

    /// The day the cashback of a month's purchases comes, in the next month.
    pub fn due_date(&self, month: MonthKey, calendar: &CalendarContext) -> Option<DateOnly> {
        if self.timing != Timing::Later {
            return None;
        }
        let day = self.day?;
        let next = month.next();
        Some(DateOnly::new(next.year, next.month, day.min(calendar.days_in_month(next))))
    }
}
