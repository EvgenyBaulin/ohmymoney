//! The rates of the Bank of Russia by day, for the rules that convert a figure for display or
//! prefill one — with the rates passed in, so they need no access to the cache.

use std::collections::HashMap;

use rust_decimal::Decimal;

use crate::kit::currency_code::CurrencyCode;
use crate::kit::date_only::DateOnly;

/// Rubles for one unit of a currency on one day.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DayRate {
    pub day: DateOnly,
    /// Rubles for ONE unit, the nominal already applied.
    pub per_unit: Decimal,
}

impl DayRate {
    pub fn new(day: DateOnly, per_unit: Decimal) -> Self {
        DayRate { day, per_unit }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DayRates {
    series: HashMap<CurrencyCode, Vec<DayRate>>,
}

impl DayRates {
    /// Each currency's rates are sorted by day here; the order they come in does not matter.
    pub fn new(series: HashMap<CurrencyCode, Vec<DayRate>>) -> Self {
        let series = series
            .into_iter()
            .map(|(code, mut rates)| {
                rates.sort_by_key(|rate| rate.day);
                (code, rates)
            })
            .collect();
        DayRates { series }
    }

    pub fn empty() -> Self {
        DayRates::default()
    }

    /// Rubles for one unit on `day`: 1 for the ruble; otherwise the rate of the nearest day on
    /// or before it; before every rate known, the first one; `None` when the currency has none.
    pub fn per_unit(&self, currency: &CurrencyCode, day: DateOnly) -> Option<Decimal> {
        if *currency == CurrencyCode::rub() {
            return Some(Decimal::ONE);
        }
        let rates = self.series.get(currency)?;
        let first = rates.first()?;
        let low = rates.partition_point(|rate| rate.day <= day);
        Some(if low == 0 { first.per_unit } else { rates[low - 1].per_unit })
    }
}
