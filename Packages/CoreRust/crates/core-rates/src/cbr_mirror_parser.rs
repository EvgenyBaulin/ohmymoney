//! Reader for the fallback source `https://www.cbr-xml-daily.ru/daily_json.js`, used only when
//! the Bank of Russia itself is unreachable.
//!
//! The mirror republishes the same numbers as JSON: a timestamp with an offset, then a `Valute`
//! object keyed by ISO code. Its values are written as JSON numbers, so they are read from the
//! document text and handed straight to the decimal reader — no binary floating point ever
//! touches a rate. Rates carry `source = CbrMirror`, which ranks below `Cbr` when snapshots are
//! merged.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use core_kit::kit::character;
use core_kit::kit::date_only::civil;
use core_kit::kit::text;
use core_kit::model::{Rate, RateSnapshot, RateSource};
use core_kit::{CalendarContext, CoreError, CurrencyCode, DateOnly, Decimal, Instant, Zone};

use crate::raw_json::RawJSON;
use crate::trimmed;

fn malformed() -> CoreError {
    CoreError::MalformedExpression { position: 0 }
}

pub struct CBRMirrorParser;

impl CBRMirrorParser {
    pub fn parse(data: &[u8], source: RateSource) -> Result<RateSnapshot, CoreError> {
        let document = RawJSON::parse(data)?;
        let root = document.object_value().ok_or_else(malformed)?;
        let written = root.get("Date").and_then(RawJSON::string_value).ok_or(CoreError::InvalidDate)?;
        let day = Self::moscow_day(written)?;
        let valutes = root.get("Valute").and_then(RawJSON::object_value).ok_or_else(malformed)?;
        let mut rates = BTreeMap::new();
        for (key, entry) in valutes {
            let fields = entry.object_value().ok_or_else(malformed)?;
            let code = fields.get("CharCode").and_then(RawJSON::string_value).unwrap_or(key);
            if code.is_empty() {
                return Err(malformed());
            }
            // As in the bank's own feed, a rate of zero or less is refused rather than applied.
            let rub_per_nominal = fields
                .get("Value")
                .and_then(RawJSON::decimal_value)
                .filter(|v| *v > Decimal::ZERO)
                .ok_or_else(malformed)?;
            // The value is quoted per `Nominal` units; as in the bank's feed, a nominal that is
            // missing or not a whole number fails the document instead of passing for 1.
            let units = fields.get("Nominal").and_then(RawJSON::int_value).filter(|u| *u > 0).ok_or_else(malformed)?;
            let currency = CurrencyCode::new(code);
            rates.insert(
                currency.clone(),
                Rate { date: day, currency, rub_per_unit: rub_per_nominal, nominal: units, source, fetched_at: None },
            );
        }
        Ok(RateSnapshot { date: day, rates, source })
    }

    pub fn parse_text(text: &str, source: RateSource) -> Result<RateSnapshot, CoreError> {
        Self::parse(text.as_bytes(), source)
    }

    /// `2026-09-18T11:30:00+03:00` — the instant the mirror published, expressed as the Moscow
    /// day the Bank of Russia dated it.
    pub fn moscow_day(written: &str) -> Result<DateOnly, CoreError> {
        let characters = text::characters(trimmed(written));
        let number = |range: std::ops::Range<usize>| -> Option<i64> { characters[range].concat().parse().ok() };
        if characters.len() < 19
            || characters[4] != "-"
            || characters[7] != "-"
            || !(characters[10] == "T" || characters[10] == " ")
            || characters[13] != ":"
            || characters[16] != ":"
        {
            return Err(CoreError::InvalidDate);
        }
        let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) =
            (number(0..4), number(5..7), number(8..10), number(11..13), number(14..16), number(17..19))
        else {
            return Err(CoreError::InvalidDate);
        };
        let zone = Self::time_zone(&characters[19..])?;
        // The components are checked as a real instant of the zone: a thirteenth month, a time
        // the clocks skip, a 61st second are rejected, not rolled over.
        let date = DateOnly::new(year, month, day);
        if civil::normalized(date) != date || !(0..24).contains(&hour) || !(0..60).contains(&minute) {
            return Err(CoreError::InvalidDate);
        }
        if !(0..60).contains(&second) {
            return Err(CoreError::InvalidDate);
        }
        let local = NaiveDate::from_ymd_opt(
            i32::try_from(year).map_err(|_| CoreError::InvalidDate)?,
            u32::try_from(month).map_err(|_| CoreError::InvalidDate)?,
            u32::try_from(day).map_err(|_| CoreError::InvalidDate)?,
        )
        .and_then(|d| {
            d.and_hms_opt(u32::try_from(hour).ok()?, u32::try_from(minute).ok()?, u32::try_from(second).ok()?)
        })
        .ok_or(CoreError::InvalidDate)?;
        let utc = zone.utc_seconds(local);
        let back = utc + i64::from(zone.seconds_from_gmt(utc));
        if back != local.and_utc().timestamp() {
            return Err(CoreError::InvalidDate);
        }
        Ok(CalendarContext::moscow().day_of(Instant::from_seconds(utc)))
    }

    /// `Z`, `+03:00`, `+0300` or a missing suffix, which means the Moscow zone the feed uses.
    fn time_zone(suffix: &[&str]) -> Result<Zone, CoreError> {
        let mut rest = suffix;
        while let Some(first) = rest.first()
            && (*first == "." || character::is_number(first))
        {
            rest = &rest[1..];
        }
        if rest.is_empty() {
            return Ok(Zone::moscow());
        }
        if rest == ["Z"] || rest == ["z"] {
            return Ok(Zone::utc());
        }
        let sign = match rest[0] {
            "+" => 1,
            "-" => -1,
            _ => return Err(CoreError::InvalidDate),
        };
        let digits: Vec<&str> = rest[1..].iter().copied().filter(|c| character::is_number(c)).collect();
        if digits.len() != 4 {
            return Err(CoreError::InvalidDate);
        }
        let (Ok(hours), Ok(minutes)) = (digits[..2].concat().parse::<i32>(), digits[2..].concat().parse::<i32>())
        else {
            return Err(CoreError::InvalidDate);
        };
        if hours >= 24 || minutes >= 60 {
            return Err(CoreError::InvalidDate);
        }
        Ok(Zone::fixed(sign * (hours * 3600 + minutes * 60)))
    }
}
