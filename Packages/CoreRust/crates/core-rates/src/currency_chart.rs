//! The tile «График валюты»: a pair of currencies over a week, a month or a year, from the
//! rates of the Bank of Russia the app keeps anyway. The days asked are few — one per day of a
//! week, about every third day of a month, one a month of a year — and each is the bank's daily
//! table, cached like every other day.

use std::fmt;

use core_kit::kit::{decimal_math, text};
use core_kit::{CalendarContext, CurrencyCode, DateOnly, Decimal, string_enum};
use serde::{Deserialize, Serialize};

string_enum! {
    pub enum CurrencyChartPeriod {
        Week = "week",
        Month = "month",
        Year = "year",
    }
}

/// «USD/RUB»: how many units of `quote` one unit of `base` costs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CurrencyPair {
    pub base: CurrencyCode,
    pub quote: CurrencyCode,
}

impl CurrencyPair {
    pub fn new(base: CurrencyCode, quote: CurrencyCode) -> Self {
        CurrencyPair { base, quote }
    }

    /// «USD/RUB»; `None` for anything else or a pair of one currency.
    pub fn from_text(written: &str) -> Option<Self> {
        let codes: Vec<&str> = text::split_on(written, '/').into_iter().map(text::trimmed_spaces).collect();
        if codes.len() != 2 || text::count(codes[0]) != 3 || text::count(codes[1]) != 3 || codes[0] == codes[1] {
            return None;
        }
        Some(CurrencyPair::new(CurrencyCode::new(codes[0]), CurrencyCode::new(codes[1])))
    }
}

impl fmt::Display for CurrencyPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.base.code, self.quote.code)
    }
}

/// One point: the rate of the pair on a day, in 1/10000 of the quote.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CurrencyChartPoint {
    pub day: DateOnly,
    pub rate_e4: i64,
}

impl CurrencyChartPoint {
    pub fn id(&self) -> String {
        self.day.iso()
    }
}

pub struct CurrencyChart;

impl CurrencyChart {
    /// The pairs offered: USD/RUB and EUR/RUB, then each currency of the accounts against the
    /// default currency (and against the ruble when the default is another), in that order,
    /// each once.
    pub fn pairs(account_currencies: &[CurrencyCode], default_currency: &CurrencyCode) -> Vec<CurrencyPair> {
        let mut pairs = vec![
            CurrencyPair::new(CurrencyCode::usd(), CurrencyCode::rub()),
            CurrencyPair::new(CurrencyCode::eur(), CurrencyCode::rub()),
        ];
        for currency in account_currencies {
            for quote in [default_currency.clone(), CurrencyCode::rub()] {
                if quote == *currency {
                    continue;
                }
                let pair = CurrencyPair::new(currency.clone(), quote);
                if !pairs.contains(&pair) {
                    pairs.push(pair);
                }
            }
        }
        pairs
    }

    /// The days asked for, oldest first, `today` last.
    pub fn days(period: CurrencyChartPeriod, today: DateOnly, calendar: &CalendarContext) -> Vec<DateOnly> {
        let (count, step) = match period {
            CurrencyChartPeriod::Week => (7, 1),
            CurrencyChartPeriod::Month => (11, 3),
            CurrencyChartPeriod::Year => (13, 30),
        };
        (0..count).rev().map(|i: i64| calendar.adding_days(-i * step, today)).collect()
    }

    /// The rate of the pair from the rubles per unit of each side (a ruble side is 1); `None`
    /// when a side has no rate.
    pub fn rate_e4(pair: &CurrencyPair, base_per_rub: Option<Decimal>, quote_per_rub: Option<Decimal>) -> Option<i64> {
        let base = if pair.base == CurrencyCode::rub() { Some(Decimal::ONE) } else { base_per_rub }?;
        let quote = if pair.quote == CurrencyCode::rub() { Some(Decimal::ONE) } else { quote_per_rub }?;
        if base <= Decimal::ZERO || quote <= Decimal::ZERO {
            return None;
        }
        let value = base.checked_div(quote)?.checked_mul(Decimal::from(10_000))?;
        i64::try_from(decimal_math::round(value, 0)).ok()
    }

    /// The points of the pair on `days`, in their order. `rate` gives the rubles per unit of a
    /// currency on a day — for a day the bank published nothing, the publication that stands
    /// that day — and is never asked about the ruble. A day a side has no rate of is left out.
    /// `None` when `is_cancelled` says the work was called off on the way.
    pub fn points(
        pair: &CurrencyPair,
        days: &[DateOnly],
        mut rate: impl FnMut(&CurrencyCode, DateOnly) -> Option<Decimal>,
        is_cancelled: impl Fn() -> bool,
    ) -> Option<Vec<CurrencyChartPoint>> {
        let mut found = Vec::new();
        for day in days {
            if is_cancelled() {
                return None;
            }
            let base = if pair.base == CurrencyCode::rub() { None } else { rate(&pair.base, *day) };
            let quote = if pair.quote == CurrencyCode::rub() { None } else { rate(&pair.quote, *day) };
            if let Some(value) = Self::rate_e4(pair, base, quote) {
                found.push(CurrencyChartPoint { day: *day, rate_e4: value });
            }
        }
        Some(found)
    }

    /// The rate now and its change over the period: the last point against the first. The
    /// change in basis points of the first rate; `None` with fewer than two points.
    pub fn summary(points: &[CurrencyChartPoint]) -> Option<(i64, i64, i64)> {
        let (first, last) = (points.first()?, points.last()?);
        if points.len() < 2 || first.rate_e4 <= 0 {
            return None;
        }
        let change = last.rate_e4 - first.rate_e4;
        let bp = Decimal::from(change).checked_mul(Decimal::from(10_000))?.checked_div(Decimal::from(first.rate_e4))?;
        Some((last.rate_e4, change, i64::try_from(decimal_math::round(bp, 0)).ok()?))
    }

    /// What the tile keeps on this Mac: «USD/RUB|month».
    pub fn decode(stored: Option<&str>) -> (CurrencyPair, CurrencyChartPeriod) {
        let parts = text::split_on(stored.unwrap_or(""), '|');
        let pair = parts
            .first()
            .and_then(|p| CurrencyPair::from_text(p))
            .unwrap_or_else(|| CurrencyPair::new(CurrencyCode::usd(), CurrencyCode::rub()));
        let period =
            parts.get(1).and_then(|p| CurrencyChartPeriod::from_raw_value(p)).unwrap_or(CurrencyChartPeriod::Month);
        (pair, period)
    }

    pub fn encode(pair: &CurrencyPair, period: CurrencyChartPeriod) -> String {
        format!("{pair}|{}", period.raw_value())
    }
}
