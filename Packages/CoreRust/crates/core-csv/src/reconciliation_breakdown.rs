//! A reconciliation's breakdown by currency as one JSON text — the way the
//! `reconciliations.breakdown` column keeps it and `reconciliations.csv` carries it, so the
//! database, the export and the archive spell it alike:
//!
//! `[{"amount_e4":1000000,"currency":"USD","rub_e4":81430000,"rub_per_unit":"81.43"}]`
//!
//! Keys are sorted, so the same breakdown is always the same text. The amounts are integers in
//! 1/10000, as their names say. The rate is a decimal string with a dot, never a JSON number; it
//! is `null` for rubles. No breakdown is no text.

use core_kit::kit::decimal_math;
use core_kit::model::ReconciliationAmount;
use core_kit::{AmountE4, CurrencyCode};
use serde_json::Value;

use crate::csv_value;

/// The text of a breakdown; `None` for an empty one.
pub fn json(amounts: &[ReconciliationAmount]) -> Option<String> {
    if amounts.is_empty() {
        return None;
    }
    let lines: Vec<String> = amounts
        .iter()
        .map(|amount| {
            let rate = match amount.rub_per_unit {
                Some(rate) => swift_string(&csv_value::decimal(rate)),
                None => "null".to_string(),
            };
            format!(
                "{{\"amount_e4\":{},\"currency\":{},\"rub_e4\":{},\"rub_per_unit\":{}}}",
                amount.amount_e4.raw,
                swift_string(&amount.currency.code),
                amount.rub_e4.raw,
                rate
            )
        })
        .collect();
    Some(format!("[{}]", lines.join(",")))
}

/// A JSON string as `JSONEncoder` writes it with `.withoutEscapingSlashes`.
fn swift_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}

/// The breakdown a column or a cell holds; empty for no text and for text that is not a
/// breakdown. A line whose rate does not read as a number keeps no rate.
pub fn amounts(text: Option<&str>) -> Vec<ReconciliationAmount> {
    let Some(text) = text.filter(|t| !t.is_empty()) else { return Vec::new() };
    let Ok(Value::Array(lines)) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let mut result = Vec::with_capacity(lines.len());
    for line in &lines {
        let Some(read) = read_line(line) else { return Vec::new() };
        result.push(read);
    }
    result
}

fn read_line(line: &Value) -> Option<ReconciliationAmount> {
    let object = line.as_object()?;
    let currency = object.get("currency")?.as_str()?;
    let amount = int64(object.get("amount_e4")?)?;
    let rub = int64(object.get("rub_e4")?)?;
    let rate = match object.get("rub_per_unit") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => decimal_math::foundation_decimal(text),
        Some(_) => return None,
    };
    Some(ReconciliationAmount {
        currency: CurrencyCode::new(currency),
        amount_e4: AmountE4::new(amount),
        rub_per_unit: rate,
        rub_e4: AmountE4::new(rub),
    })
}

/// An `Int64` the way `JSONDecoder` reads one: an integer, or a number with a zero fraction.
fn int64(value: &Value) -> Option<i64> {
    let number = value.as_number()?;
    if let Some(whole) = number.as_i64() {
        return Some(whole);
    }
    let decimal = decimal_math::foundation_decimal(&number.to_string())?;
    if decimal.fract().is_zero() { i64::try_from(decimal.mantissa() / 10i128.pow(decimal.scale())).ok() } else { None }
}
