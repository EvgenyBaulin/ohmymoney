//! The shared vectors of CoreKit (`Fixtures/vectors/CoreKit/*.json`, written by the Swift core):
//! for every topic file the Rust core works out each case from its input, the whole document is
//! written the way the Swift side writes it (`JSONSerialization` with `.prettyPrinted`,
//! `.sortedKeys`, `.withoutEscapingSlashes`, then one LF) and compared byte for byte.
//!
//! A topic file this reader has no handler for fails, so a vector is never taken for checked when
//! it was not. Until the folder exists the reader says so loudly and checks nothing.
#![allow(non_snake_case)]

use std::path::PathBuf;

use core_kit::kit::decimal_math as DecimalMath;
use core_kit::kit::number_text::{NumberStyle, NumberText};
use core_kit::{AmountE4, CalendarContext, DateOnly};
use serde_json::{Map, Value, json};

type Handler = fn(&Value) -> Result<Value, String>;

/// The topics this reader checks, by file name.
const HANDLERS: &[(&str, Handler)] =
    &[("amounts", amounts), ("dates", dates), ("rounding", rounding), ("splits", splits)];

fn vectors_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../Fixtures/vectors/CoreKit")
}

fn text<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key].as_str().ok_or_else(|| format!("input has no text «{key}»"))
}

/// `NSDecimalNumber(decimal:).stringValue` of an amount: plain digits, no trailing zeros.
fn money(amount: AmountE4) -> String {
    DecimalMath::plain_description(amount.decimal())
}

/// An amount written as a decimal string in the input, back to its stored units.
fn amount_of(written: &str) -> Result<AmountE4, String> {
    let decimal = DecimalMath::decimal_from_plain(written).ok_or_else(|| format!("«{written}» is no decimal"))?;
    AmountE4::from_decimal(decimal).map_err(|e| format!("«{written}»: {e}"))
}

fn rounding(input: &Value) -> Result<Value, String> {
    let written = text(input, "decimal")?;
    // `Decimal(string:locale:)` of the Swift side.
    let value = DecimalMath::foundation_decimal(written).ok_or_else(|| format!("«{written}» is no decimal"))?;
    let integer = match DecimalMath::int64_rounding(value) {
        Ok(rounded) => json!({ "value": rounded.to_string() }),
        Err(_) => json!({ "error": "amountOutOfRange" }),
    };
    Ok(json!({ "integer": integer, "scale4": DecimalMath::plain_description(DecimalMath::round(value, 4)) }))
}

fn splits(input: &Value) -> Result<Value, String> {
    let amount = amount_of(text(input, "amount")?)?;
    let parts = input["parts"].as_i64().ok_or("input has no «parts»")?;
    Ok(Value::Array(amount.split(parts).into_iter().map(|p| Value::String(money(p))).collect()))
}

fn amounts(input: &Value) -> Result<Value, String> {
    let written = text(input, "text")?;
    let Some(decimal) = DecimalMath::parse(written) else { return Ok(json!({ "error": "invalidDecimal" })) };
    Ok(match AmountE4::from_decimal(decimal) {
        Ok(amount) => json!({
            "amount": money(amount),
            "rawE4": amount.raw.to_string(),
            "printed": NumberText::amount_with(amount, false, "-", NumberStyle::Point),
        }),
        Err(_) => json!({ "error": "amountOutOfRange" }),
    })
}

fn dates(input: &Value) -> Result<Value, String> {
    let written = text(input, "date")?;
    let day = DateOnly::from_iso(written).ok_or_else(|| format!("«{written}» is no day"))?;
    let calendar = CalendarContext::utc();
    let month = day.month_key();
    Ok(json!({
        "date": day.iso(),
        "daysInMonth": calendar.days_in_month(month),
        "monthStart": month.first_day().iso(),
        "nextMonthStart": month.next().first_day().iso(),
        "previousMonthStart": month.previous().first_day().iso(),
        "nextDay": calendar.adding_days(1, day).iso(),
        "previousDay": calendar.adding_days(-1, day).iso(),
    }))
}

/// `JSONSerialization` with `.prettyPrinted` and `.sortedKeys`: two spaces a level, `" : "`
/// between a key and its value, slashes as they are.
fn apple_pretty(value: &Value, depth: usize, out: &mut String) {
    let pad = |depth: usize| "  ".repeat(depth);
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{\n\n");
                out.push_str(&pad(depth));
                out.push('}');
                return;
            }
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push_str("{\n");
            for (index, key) in keys.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&serde_json::to_string(key).unwrap_or_default());
                out.push_str(" : ");
                apple_pretty(&map[*key], depth + 1, out);
                out.push_str(if index + 1 < keys.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[\n\n");
                out.push_str(&pad(depth));
                out.push(']');
                return;
            }
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                apple_pretty(item, depth + 1, out);
                out.push_str(if index + 1 < items.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        other => out.push_str(&serde_json::to_string(other).unwrap_or_default()),
    }
}

/// Where two byte strings first differ, as the Swift side reports it.
fn difference(expected: &[u8], actual: &[u8]) -> Option<String> {
    let offset = expected.iter().zip(actual).position(|(a, b)| a != b).unwrap_or(expected.len().min(actual.len()));
    if offset >= expected.len().max(actual.len()) {
        return None;
    }
    let line = expected[..offset.min(expected.len())].iter().filter(|b| **b == b'\n').count() + 1;
    let show = |bytes: &[u8]| bytes.get(offset).map(|b| b.to_string()).unwrap_or_else(|| "EOF".into());
    Some(format!("first difference at byte {offset} (line {line}): expected {}, got {}", show(expected), show(actual)))
}

fn check(topic: &str, bytes: &[u8], handler: Handler) -> Result<(), String> {
    let document: Value = serde_json::from_slice(bytes).map_err(|e| format!("not JSON ({e})"))?;
    if document["schemaVersion"] != 1 {
        return Err("schemaVersion is not 1".into());
    }
    let cases = document["cases"].as_array().ok_or("no cases")?;
    let mut worked = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let expected = handler(&case["input"]).map_err(|e| format!("[{index}]: {e}"))?;
        if expected != case["expected"] {
            return Err(format!("[{index}] input {}: expected {}, got {}", case["input"], case["expected"], expected));
        }
        let mut written = Map::new();
        written.insert("expected".into(), expected);
        written.insert("input".into(), case["input"].clone());
        worked.push(Value::Object(written));
    }
    let mut out = String::new();
    apple_pretty(&json!({ "cases": worked, "schemaVersion": 1 }), 0, &mut out);
    out.push('\n');
    match difference(bytes, out.as_bytes()) {
        Some(problem) => Err(format!("{topic}: {problem}")),
        None => Ok(()),
    }
}

#[test]
fn coreKitVectorsComeOutTheSame() {
    let folder = vectors_folder();
    let Ok(listing) = std::fs::read_dir(&folder) else {
        println!("SKIPPED: {} is missing — the CoreKit vectors are not checked", folder.display());
        return;
    };
    let mut files: Vec<PathBuf> = listing
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "{} holds no vectors", folder.display());
    let mut failures = Vec::new();
    let mut checked = 0;
    for file in files {
        let topic = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let bytes = std::fs::read(&file).unwrap_or_default();
        let Some((_, handler)) = HANDLERS.iter().find(|(name, _)| *name == topic) else {
            failures.push(format!("{topic}: no handler in the Rust reader — the topic is not checked"));
            continue;
        };
        match check(&topic, &bytes, *handler) {
            Ok(()) => checked += 1,
            Err(problem) => failures.push(format!("{topic}: {problem}")),
        }
    }
    assert!(failures.is_empty(), "vectors:\n{}", failures.join("\n"));
    println!("CoreKit vectors: {checked} topics, byte for byte");
}

#[test]
fn theWriterIsTheOneOfTheSwiftSide() {
    let mut out = String::new();
    // The bytes `JSONSerialization` gives for the same object (checked against Foundation).
    apple_pretty(&json!({ "b": [1, "a/b", "é\u{00A0}\n\"\u{1}"], "a": {}, "c": [] }), 0, &mut out);
    assert_eq!(
        out,
        "{\n  \"a\" : {\n\n  },\n  \"b\" : [\n    1,\n    \"a/b\",\n    \"é\u{00A0}\\n\\\"\\u0001\"\n  ],\n  \"c\" : [\n\n  ]\n}"
    );
    assert_eq!(difference(b"ab", b"ab"), None);
    assert_eq!(
        difference(b"ab\nc", b"ab\nd").as_deref(),
        Some("first difference at byte 3 (line 2): expected 99, got 100")
    );
}
