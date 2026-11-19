//! Formats the value types of the core into the plain strings a CSV export writes: decimal
//! amounts with a dot, ISO 8601 days and instants, `true`/`false` booleans, and an empty string —
//! never the word "null" — for anything absent. Nothing here produces or accepts a floating-point
//! number: money and rates stay exact decimals all the way to the file.

use core_kit::kit::decimal_math;
use core_kit::{AmountE4, DateOnly, Decimal, Instant, MonthKey, Uuid};

use crate::gregorian;

/// The empty CSV field: how every absent value is written.
pub const EMPTY: &str = "";

/// A money amount as a decimal string with a dot, no thousands separator and no exponent:
/// "1234.5678", "-3.5", "0".
pub fn amount(value: AmountE4) -> String {
    decimal(value.decimal())
}

pub fn amount_opt(value: Option<AmountE4>) -> String {
    value.map(amount).unwrap_or_default()
}

/// The same rendering for bare decimals such as exchange and interest rates
/// (`NSDecimalNumber.stringValue`: always plain notation).
pub fn decimal(value: Decimal) -> String {
    decimal_math::plain_description(value)
}

pub fn decimal_opt(value: Option<Decimal>) -> String {
    value.map(decimal).unwrap_or_default()
}

/// A calendar day as `2026-09-17`.
pub fn day(value: DateOnly) -> String {
    value.iso()
}

pub fn day_opt(value: Option<DateOnly>) -> String {
    value.map(day).unwrap_or_default()
}

/// A calendar month as `2026-09`.
pub fn month(value: MonthKey) -> String {
    value.iso()
}

pub fn month_opt(value: Option<MonthKey>) -> String {
    value.map(month).unwrap_or_default()
}

/// An instant as `2026-09-17T14:03:00Z`: always UTC, whole seconds (a fraction is dropped toward
/// the past, as a calendar reads the second it falls in).
pub fn instant(value: Instant) -> String {
    let parts = gregorian::components(value.seconds());
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        parts.year, parts.month, parts.day, parts.hour, parts.minute, parts.second
    )
}

pub fn instant_opt(value: Option<Instant>) -> String {
    value.map(instant).unwrap_or_default()
}

/// The instant `instant` wrote — `2026-09-17T14:03:00Z` — read back; `None` for anything else.
pub fn read_instant(text: &str) -> Option<Instant> {
    // Every character the checks below accept is one ASCII byte, so twenty characters are twenty
    // bytes; anything else fails one of the checks in the Swift original too.
    let bytes = text.as_bytes();
    if !text.is_ascii() || bytes.len() != 20 {
        return None;
    }
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'Z'
    {
        return None;
    }
    let number = |from: usize, to: usize| swift_int(&text[from..to]);
    let year = number(0, 4)?;
    let month = number(5, 7)?;
    let day = number(8, 10)?;
    let hour = number(11, 13)?;
    let minute = number(14, 16)?;
    let second = number(17, 19)?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=60).contains(&second)
    {
        return None;
    }
    let days = gregorian::day_number(year, month, day);
    Some(Instant::from_seconds(days * 86_400 + hour * 3600 + minute * 60 + second))
}

/// `Int(String)` of Swift: an optional sign and ASCII digits, nothing else.
pub(crate) fn swift_int(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('+').unwrap_or(text);
    let (negative, digits) = match digits.strip_prefix('-') {
        Some(rest) if !text.starts_with('+') => (true, rest),
        _ => (false, digits),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: i64 = digits.parse().ok()?;
    Some(if negative { -value } else { value })
}

/// `true` or `false` — never `1`/`0`, which `pandas.read_csv` would read back as a number.
pub fn bool(value: bool) -> String {
    if value { "true" } else { "false" }.to_string()
}

/// `true`, `false`, or the empty field when there is nothing to say.
pub fn bool_opt(value: Option<bool>) -> String {
    value.map(bool).unwrap_or_default()
}

pub fn text(value: Option<&str>) -> String {
    value.unwrap_or_default().to_string()
}

pub fn uuid(value: Option<Uuid>) -> String {
    value.map(|id| id.uuid_string()).unwrap_or_default()
}

pub fn int(value: Option<i64>) -> String {
    value.map(|n| n.to_string()).unwrap_or_default()
}

/// Joins a list the way the SQL schema stores it — newline separated — so a cell round-trips
/// through the writer's quoting without losing an entry.
pub fn joining(values: &[String]) -> String {
    values.join("\n")
}
