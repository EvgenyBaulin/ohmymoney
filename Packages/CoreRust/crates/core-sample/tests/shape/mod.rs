//! The Rust model written in the shape the Swift vectors write the app's Codable rows in, and
//! the first place two such documents differ. Included by the tests that make the inputs of the
//! shared vectors again (`mod shape;`).
#![allow(dead_code)]

use core_kit::kit::date_only::civil;
use core_kit::{DateOnly, Instant};
use serde::Serialize;
use serde_json::{Map, Value};

/// The keys under which the Swift side wrote a moment: as ISO 8601 with milliseconds, where the
/// Rust model keeps milliseconds since 1970.
pub const INSTANT_KEYS: &[&str] = &["occurredAt", "createdAt", "updatedAt", "deletedAt", "reconciledAt", "arrivedAt"];

/// The keys under which the Rust model keeps a `Decimal`, which it writes as text and the Swift side
/// as a number.
pub const DECIMAL_KEYS: &[&str] = &[
    "amount",
    "cashFeePercent",
    "cashRate",
    "individualsCut",
    "individualsRate",
    "interestRate",
    "minPercent",
    "nextRate",
    "organizationsCut",
    "organizationsRate",
    "psk",
    "purchaseRate",
    "rate",
    "ratePercent",
    "rubPerUnit",
    "share",
];

/// `2026-04-01T11:32:00.000Z` → milliseconds since 1970.
pub fn parse_instant(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() != 24 || bytes[10] != b'T' || bytes[23] != b'Z' {
        return None;
    }
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let day = civil::day_number(DateOnly::new(number(0..4)?, number(5..7)?, number(8..10)?));
    let seconds = day * 86_400 + number(11..13)? * 3600 + number(14..16)? * 60 + number(17..19)?;
    Some(seconds * 1000 + number(20..23)?)
}

/// A number the way `JSONSerialization` writes a `Decimal` it read as a `Double`: seventeen
/// significant digits (`%.17g`), trailing zeros dropped — `0.2` becomes `0.20000000000000001`.
#[allow(clippy::float_arithmetic)]
pub fn as_double_text(text: &str) -> String {
    let Ok(value) = text.parse::<f64>() else { return text.to_string() };
    let scientific = format!("{value:.16e}");
    let Some((mantissa, exponent)) = scientific.split_once('e') else { return text.to_string() };
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    if !(-4..17).contains(&exponent) {
        return text.to_string();
    }
    let mut out = String::new();
    if exponent < 0 {
        out.push_str("0.");
        out.push_str(&"0".repeat((-exponent - 1) as usize));
        out.push_str(&digits);
    } else {
        let split = (exponent + 1) as usize;
        out.push_str(&digits[..split.min(digits.len())]);
        if split < digits.len() {
            out.push('.');
            out.push_str(&digits[split..]);
        }
    }
    if out.contains('.') {
        out = out.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if negative { format!("-{out}") } else { out }
}

/// The Rust shape of a value, written as the Swift vectors write it: moments as ISO 8601, months
/// as the first day of the month, decimal fractions as `JSONSerialization` writes a `Double`.
pub fn swift_shape(value: &Value, key: Option<&str>) -> Value {
    match value {
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), swift_shape(v, Some(k)))).collect::<Map<_, _>>())
        }
        Value::Array(items) => Value::Array(items.iter().map(|v| swift_shape(v, key)).collect()),
        Value::Number(number) => {
            let text = number.to_string();
            if key.is_some_and(|k| INSTANT_KEYS.contains(&k))
                && let Ok(millis) = text.parse::<i64>()
            {
                return Value::String(Instant::from_millis(millis).to_string());
            }
            if text.contains('.') || text.contains('e') {
                return serde_json::from_str(&as_double_text(&text)).unwrap_or(value.clone());
            }
            value.clone()
        }
        Value::String(text) if key.is_some_and(|k| DECIMAL_KEYS.contains(&k)) => {
            serde_json::from_str(&as_double_text(text)).unwrap_or(value.clone())
        }
        Value::String(text) => {
            let bytes = text.as_bytes();
            if bytes.len() == 7
                && bytes[4] == b'-'
                && bytes.iter().enumerate().all(|(i, b)| i == 4 || b.is_ascii_digit())
            {
                return Value::String(format!("{text}-01"));
            }
            value.clone()
        }
        other => other.clone(),
    }
}

pub fn written<T: Serialize>(value: &T) -> Value {
    swift_shape(&swift_enums(&serde_json::to_value(value).unwrap_or(Value::Null), None), None)
}

/// `pay_days` → `payDays`.
fn camel(key: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for character in key.chars() {
        if character == '_' {
            upper = true;
        } else if upper {
            out.extend(character.to_uppercase());
            upper = false;
        } else {
            out.push(character);
        }
    }
    out
}

/// A text that is a decimal number and nothing else.
fn is_decimal_text(text: &str) -> bool {
    !text.is_empty()
        && text.chars().any(|c| c.is_ascii_digit())
        && text.chars().enumerate().all(|(i, c)| c.is_ascii_digit() || c == '.' || (i == 0 && c == '-'))
}

/// An enum with values the way Swift's synthesized `Codable` writes it, where serde writes the
/// variant by its Rust name: `{"Statement": {"day": 5, "pay_days": 25}}` becomes
/// `{"statement": {"day": 5, "payDays": 25}}`, a variant of one value `{"goal": {"_0": …}}`, of
/// none `{"cushion": {}}`, and the variants without values of a grace payment
/// (`"Programme"`) `{"programme": {}}`. A decimal as the value of a variant is the number Swift
/// writes.
pub fn swift_enums(value: &Value, key: Option<&str>) -> Value {
    match value {
        Value::Object(map)
            if map.len() == 1 && map.keys().next().is_some_and(|k| k.starts_with(|c: char| c.is_ascii_uppercase())) =>
        {
            let (variant, content) = map.iter().next().expect("one entry");
            let mut name = variant.clone();
            name[..1].make_ascii_lowercase();
            let inner = match content {
                Value::Object(fields) => {
                    fields.iter().map(|(k, v)| (camel(k), swift_enums(v, Some(k)))).collect::<Map<_, _>>()
                }
                Value::Array(items) => items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| (format!("_{index}"), swift_enums(item, None)))
                    .collect::<Map<_, _>>(),
                Value::Null => Map::new(),
                Value::String(text) if is_decimal_text(text) => {
                    let number = serde_json::from_str(&as_double_text(text)).unwrap_or(content.clone());
                    Map::from_iter([("_0".to_string(), number)])
                }
                other => Map::from_iter([("_0".to_string(), swift_enums(other, None))]),
            };
            Value::Object(Map::from_iter([(name, Value::Object(inner))]))
        }
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), swift_enums(v, Some(k)))).collect::<Map<_, _>>())
        }
        Value::Array(items) => Value::Array(items.iter().map(|v| swift_enums(v, key)).collect()),
        Value::String(text) if key == Some("payment") && (text == "Interest" || text == "Programme") => {
            Value::Object(Map::from_iter([(text.to_lowercase(), Value::Object(Map::new()))]))
        }
        other => other.clone(),
    }
}

/// The first place two values differ, as a path.
pub fn first_difference(expected: &Value, actual: &Value, path: &str) -> Option<String> {
    match (expected, actual) {
        (Value::Object(left), Value::Object(right)) => {
            for key in left.keys().chain(right.keys()) {
                let here = format!("{path}.{key}");
                match (left.get(key), right.get(key)) {
                    (Some(l), Some(r)) => {
                        if let Some(found) = first_difference(l, r, &here) {
                            return Some(found);
                        }
                    }
                    (l, r) => return Some(format!("{here}: expected {l:?}, got {r:?}")),
                }
            }
            None
        }
        (Value::Array(left), Value::Array(right)) => {
            for (index, (l, r)) in left.iter().zip(right).enumerate() {
                if let Some(found) = first_difference(l, r, &format!("{path}[{index}]")) {
                    return Some(found);
                }
            }
            (left.len() != right.len()).then(|| format!("{path}: {} items expected, {} made", left.len(), right.len()))
        }
        (l, r) => (l != r).then(|| format!("{path}: expected {l}, got {r}")),
    }
}
