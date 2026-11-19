//! Reader for the daily XML of the Bank of Russia
//! (`https://www.cbr.ru/scripts/XML_daily.asp?date_req=dd/MM/yyyy`).
//!
//! The document is a flat list of `Valute` elements inside a `ValCurs` root whose `Date`
//! attribute carries the publication day in `dd.MM.yyyy`, read in the Moscow time zone where
//! the bank publishes. Values use a decimal comma and are quoted per `Nominal` units — 1, 10 or
//! 100 — which is why `Rate` keeps `rub_per_unit` and `nominal` exactly as written and divides
//! only in `Rate::per_unit`.
//!
//! A document that is broken as a whole — not XML, another root, no date — fails. One currency
//! that is broken in it — a value or a nominal that cannot be read, a unit rate that
//! contradicts them — is left out of the day and named in `Reading::rejected`, for the
//! journal: a past day's document never changes, and refusing all of it would leave every
//! currency of that day without a rate for good. A document with nothing usable fails.

use std::collections::BTreeMap;

use core_kit::kit::date_only::civil;
use core_kit::kit::{decimal_math, text};
use core_kit::model::{Rate, RateSnapshot, RateSource};
use core_kit::{CoreError, CurrencyCode, DateOnly, Decimal};

use crate::cp1251::CP1251;
use crate::trimmed;
use crate::xml_tag_scanner::{XMLEvent, XMLTagScanner};

fn malformed(position: usize) -> CoreError {
    CoreError::MalformedExpression { position: i64::try_from(position).unwrap_or(i64::MAX) }
}

/// What one document gave: the rates it holds, and the currencies left out as broken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub snapshot: RateSnapshot,
    pub rejected: Vec<CurrencyCode>,
}

pub struct CBRDocumentParser;

impl CBRDocumentParser {
    pub const ROOT_ELEMENT: &'static str = "ValCurs";

    pub fn parse(data: &[u8], source: RateSource) -> Result<RateSnapshot, CoreError> {
        Self::read(data, source).map(|reading| reading.snapshot)
    }

    pub fn parse_text(text: &str, source: RateSource) -> Result<RateSnapshot, CoreError> {
        Self::read_text(text, source).map(|reading| reading.snapshot)
    }

    pub fn read(data: &[u8], source: RateSource) -> Result<Reading, CoreError> {
        Self::read_text(&Self::decode(data), source)
    }

    pub fn read_text(text: &str, source: RateSource) -> Result<Reading, CoreError> {
        let mut scanner = XMLTagScanner::new(text);
        let mut stack: Vec<String> = Vec::new();
        let mut day: Option<DateOnly> = None;
        let mut rates: BTreeMap<CurrencyCode, Rate> = BTreeMap::new();
        let mut rejected: Vec<CurrencyCode> = Vec::new();
        let mut record = ValuteRecord::default();
        let mut field: Option<String> = None;
        let mut buffer = String::new();

        while let Some(event) = scanner.next()? {
            match event {
                XMLEvent::Start { name, attributes, is_self_closing } => {
                    if stack.is_empty() {
                        if name != Self::ROOT_ELEMENT {
                            return Err(malformed(scanner.position()));
                        }
                        let Some(written) = attributes.get("Date") else { return Err(CoreError::InvalidDate) };
                        day = Some(Self::document_day(written)?);
                    } else if name == "Valute" {
                        record = ValuteRecord::default();
                    } else if stack.len() >= 2 {
                        field = Some(name.clone());
                        buffer.clear();
                    }
                    if is_self_closing {
                        if field.as_deref() == Some(name.as_str()) {
                            record.set(&name, "");
                            field = None;
                        }
                    } else {
                        stack.push(name);
                    }
                }
                XMLEvent::Text(chunk) => {
                    if field.is_some() {
                        buffer.push_str(&chunk);
                    }
                }
                XMLEvent::End { name } => {
                    match stack.pop() {
                        Some(open) if open == name => {}
                        _ => return Err(malformed(scanner.position())),
                    }
                    if field.as_deref() == Some(name.as_str()) {
                        record.set(&name, trimmed(&buffer));
                        field = None;
                        buffer.clear();
                    } else if name == "Valute" {
                        let Some(publication_day) = day else { return Err(CoreError::InvalidDate) };
                        match record.rate(publication_day, source, scanner.position()) {
                            Ok(Some(rate)) => {
                                rates.insert(rate.currency.clone(), rate);
                            }
                            Ok(None) => {}
                            Err(_) => rejected.push(CurrencyCode::new(record.char_code.as_deref().unwrap_or(""))),
                        }
                        record = ValuteRecord::default();
                    }
                }
            }
        }

        if !stack.is_empty() {
            return Err(malformed(scanner.position()));
        }
        let Some(publication_day) = day else { return Err(CoreError::InvalidDate) };
        if rates.is_empty() && !rejected.is_empty() {
            return Err(malformed(scanner.position()));
        }
        Ok(Reading { snapshot: RateSnapshot { date: publication_day, rates, source }, rejected })
    }

    /// Turns the response bytes into text. The feed declares `windows-1251`; the declaration
    /// itself is ASCII, so it can be read before the encoding is known. Anything else is
    /// treated as UTF-8 when the bytes are valid UTF-8, and as windows-1251 otherwise.
    pub fn decode(data: &[u8]) -> String {
        if let Some(rest) = data.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            return String::from_utf8_lossy(rest).into_owned();
        }
        if Self::declared_encoding(data).is_some_and(|declared| declared.contains("1251")) {
            return CP1251::decode(data);
        }
        match std::str::from_utf8(data) {
            Ok(text) => text.to_string(),
            Err(_) => CP1251::decode(data),
        }
    }

    /// Lowercased value of `encoding="…"` in the XML declaration, if the document has one.
    fn declared_encoding(data: &[u8]) -> Option<String> {
        let header = text::lowercased(&CP1251::decode(&data[..data.len().min(256)]));
        let marker = header.find("encoding=")?;
        let rest = &header[marker + "encoding=".len()..];
        let quote = rest.chars().next().filter(|q| *q == '"' || *q == '\'')?;
        let body = &rest[quote.len_utf8()..];
        let end = body.find(quote)?;
        Some(body[..end].to_string())
    }

    /// `dd.MM.yyyy` as published, validated against the calendar so that a day the month does
    /// not have is rejected instead of silently wrapping.
    pub fn document_day(written: &str) -> Result<DateOnly, CoreError> {
        let parts: Vec<&str> = trimmed(written).split('.').collect();
        if parts.len() != 3 || text::count(parts[0]) != 2 || text::count(parts[1]) != 2 || text::count(parts[2]) != 4 {
            return Err(CoreError::InvalidDate);
        }
        let (Ok(day), Ok(month), Ok(year)) =
            (parts[0].parse::<i64>(), parts[1].parse::<i64>(), parts[2].parse::<i64>())
        else {
            return Err(CoreError::InvalidDate);
        };
        let date = DateOnly::new(year, month, day);
        if civil::normalized(date) != date {
            return Err(CoreError::InvalidDate);
        }
        Ok(date)
    }
}

/// One `Valute` element while it is still being read.
#[derive(Debug, Default)]
struct ValuteRecord {
    char_code: Option<String>,
    nominal: Option<String>,
    value: Option<String>,
    unit_rate: Option<String>,
}

impl ValuteRecord {
    fn set(&mut self, field: &str, value: &str) {
        let value = Some(value.to_string());
        match field {
            "CharCode" => self.char_code = value,
            "Nominal" => self.nominal = value,
            "Value" => self.value = value,
            "VunitRate" => self.unit_rate = value,
            _ => {}
        }
    }

    /// Builds the rate, or `None` when the element carried no code. An element with a code but
    /// a broken number is an error: the document leaves that currency out and names it, never
    /// skips it quietly.
    fn rate(&self, day: DateOnly, source: RateSource, position: usize) -> Result<Option<Rate>, CoreError> {
        let Some(char_code) = self.char_code.as_deref().filter(|c| !c.is_empty()) else { return Ok(None) };
        let rub_per_nominal = self.value.as_deref().and_then(decimal_math::parse).ok_or_else(|| malformed(position))?;
        // A rate of zero or less is not a rate: taken at face value it would silently turn every
        // amount in that currency into nothing.
        if rub_per_nominal <= Decimal::ZERO {
            return Err(malformed(position));
        }
        // `Value` is quoted per `Nominal` units. A nominal that is missing or not a whole number
        // is refused like a broken value: read as 1, a rate per 100 yen would pass for a rate per
        // yen.
        let units = self.nominal.as_deref().and_then(|n| n.parse::<i64>().ok()).filter(|u| *u > 0);
        let Some(units) = units else { return Err(malformed(position)) };
        let rate = Rate {
            date: day,
            currency: CurrencyCode::new(char_code),
            rub_per_unit: rub_per_nominal,
            nominal: units,
            source,
            fetched_at: None,
        };
        if let Some(unit_rate) = &self.unit_rate {
            CBRRateCheck::verify(rate.per_unit(), unit_rate, position)?;
        }
        Ok(Some(rate))
    }
}

/// Cross-check of `Value` / `Nominal` against the `VunitRate` the feed also publishes.
pub struct CBRRateCheck;

impl CBRRateCheck {
    /// `VunitRate` is the per-unit rate rounded to however many digits the feed decided to
    /// print, so the comparison rounds to the same number of digits and tolerates one unit in
    /// the last printed place. A wider gap means the two numbers disagree and the document is
    /// not trustworthy.
    pub fn verify(per_unit: Decimal, written: &str, position: usize) -> Result<(), CoreError> {
        // A currency quoted per million comes with a per-unit rate in scientific notation
        // («4,33215E-05»): the mantissa is read as usual and the exponent moves its last digit.
        let (mantissa, exponent) = Self::split_exponent(written);
        let parsed = decimal_math::parse(&mantissa).ok_or_else(|| malformed(position))?;
        let declared = if exponent == 0 { Some(parsed) } else { power(exponent).and_then(|p| parsed.checked_mul(p)) };
        let declared = declared.ok_or_else(|| malformed(position))?;
        let scale = (Self::fraction_digits(&mantissa) - exponent).max(0);
        let rounded = decimal_math::round(per_unit, scale);
        let tolerance = power(-scale).ok_or_else(|| malformed(position))?;
        let gap = rounded.checked_sub(declared).ok_or_else(|| malformed(position))?;
        if gap.abs() > tolerance {
            return Err(malformed(position));
        }
        Ok(())
    }

    /// «4,33215E-05» → («4,33215», -5); a number without an exponent keeps exponent 0.
    pub fn split_exponent(written: &str) -> (String, i64) {
        if let Some(mark) = written.find(['E', 'e'])
            && let Ok(exponent) = written[mark + 1..].parse::<i64>()
        {
            return (written[..mark].to_string(), exponent);
        }
        (written.to_string(), 0)
    }

    pub fn fraction_digits(written: &str) -> i64 {
        let Some(separator) = written.rfind([',', '.']) else { return 0 };
        let count = text::characters(&written[separator + 1..])
            .into_iter()
            .filter(|c| core_kit::kit::character::is_number(c))
            .count();
        i64::try_from(count).unwrap_or(i64::MAX)
    }
}

/// 10^exponent, while a decimal holds it.
fn power(exponent: i64) -> Option<Decimal> {
    if exponent >= 0 {
        decimal_math::power_of_ten(u64::try_from(exponent).ok()?)
    } else {
        let scale = u32::try_from(-exponent).ok().filter(|s| *s <= 28)?;
        Some(Decimal::new(1, scale))
    }
}
