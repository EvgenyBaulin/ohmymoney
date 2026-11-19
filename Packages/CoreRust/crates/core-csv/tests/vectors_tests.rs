//! The shared vectors of CoreCSV (`Fixtures/vectors/CoreCSV/*.json`, written by the Swift core):
//! for every topic file the Rust core works out each case from its input, the whole document is
//! written the way the Swift side writes it (`JSONSerialization` with `.prettyPrinted`,
//! `.sortedKeys`, `.withoutEscapingSlashes`, then one LF) and compared byte for byte.
//!
//! A topic file this reader has no handler for fails, so a vector is never taken for checked when
//! it was not.
#![allow(non_snake_case)]

mod common;

use std::path::PathBuf;

use core_csv::csv_reader::{self, CsvError};
use core_csv::csv_value;
use core_csv::csv_writer::CsvWriter;
use core_csv::export_tables::ALL;
use core_csv::migration::migration_amounts;
use core_csv::migration::migration_columns;
use core_csv::migration::migration_dates::{self, Order};
use core_csv::migration::migration_rows;
use core_csv::migration::migration_table::{self, MigrationFileReading};
use core_csv::paste_table::{Cell, PasteTable};
use core_csv::statements::statement_model::{ImportedOperation, StatementMoment, StatementOutcome};
use core_csv::statements::statement_parsers;
use core_csv::statements::statement_profile::{self, Layout};
use core_csv::statements::statement_text;
use core_kit::kit::decimal_math;
use core_kit::{AmountE4, DateOnly, Instant};
use core_regex::Regex;
use serde_json::{Map, Value, json};

type Handler = fn(&Value) -> Result<Value, String>;

const HANDLERS: &[(&str, Handler)] = &[
    ("migration", migration),
    ("paste", paste),
    ("profiles", profiles),
    ("reader", reader),
    ("regex", regex),
    ("statements", statements),
    ("tables", tables),
    ("values", values),
    ("writer", writer),
];

fn vectors_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../Fixtures/vectors/CoreCSV")
}

fn text<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key].as_str().ok_or_else(|| format!("input has no text «{key}»"))
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().map(|a| a.iter().map(|v| v.as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default()
}

fn nullable(value: Option<String>) -> Value {
    value.map(Value::String).unwrap_or(Value::Null)
}

fn amount(value: Option<AmountE4>) -> Value {
    value.map(|a| Value::String(a.raw.to_string())).unwrap_or(Value::Null)
}

fn bytes_of(input: &Value) -> Result<Vec<u8>, String> {
    common::base64(text(input, "base64")?).ok_or_else(|| "bad base64".to_string())
}

fn values(input: &Value) -> Result<Value, String> {
    if let Some(raw) = input["amount_raw"].as_str() {
        let raw: i64 = raw.parse().map_err(|_| "bad raw")?;
        return Ok(json!({ "text": csv_value::amount(AmountE4::new(raw)) }));
    }
    if let Some(written) = input["decimal"].as_str() {
        let decimal = decimal_math::foundation_decimal(written).ok_or("bad decimal")?;
        return Ok(json!({ "text": csv_value::decimal(decimal) }));
    }
    if let Some(millis) = input["instant_millis"].as_str() {
        let millis: i64 = millis.parse().map_err(|_| "bad millis")?;
        return Ok(json!({ "text": csv_value::instant(Instant::from_millis(millis)) }));
    }
    if let Some(written) = input["read_instant"].as_str() {
        return Ok(json!({ "millis": nullable(csv_value::read_instant(written).map(|i| i.millis.to_string())) }));
    }
    Err("unknown value case".into())
}

fn writer(input: &Value) -> Result<Value, String> {
    let rows: Vec<Vec<String>> = input["rows"].as_array().ok_or("no rows")?.iter().map(strings).collect();
    let mut file = CsvWriter::new(&rows[0]);
    for row in &rows[1..] {
        file.append(row).map_err(|e| e.to_string())?;
    }
    Ok(json!({ "text": String::from_utf8(file.data()).map_err(|_| "not UTF-8")? }))
}

fn reader_error(error: &CsvError) -> Value {
    match error {
        CsvError::InvalidEncoding => json!({ "error": "invalid_encoding" }),
        CsvError::ColumnCountMismatch { expected, found, row } => {
            json!({ "error": "column_count_mismatch", "expected": expected, "found": found, "row": row })
        }
        CsvError::DuplicateColumn { name } => json!({ "error": "duplicate_column", "name": name }),
    }
}

fn reader(input: &Value) -> Result<Value, String> {
    let data = bytes_of(input)?;
    let rows = match csv_reader::rows(&data) {
        Ok(rows) => json!(rows),
        Err(error) => reader_error(&error),
    };
    let maps = match csv_reader::dictionaries(&data) {
        Ok(maps) => {
            let header = csv_reader::rows(&data).ok().and_then(|r| r.first().cloned()).unwrap_or_default();
            json!(
                maps.iter()
                    .map(|map| header
                        .iter()
                        .map(|h| json!([h, map.get(h).cloned().unwrap_or_default()]))
                        .collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            )
        }
        Err(error) => reader_error(&error),
    };
    Ok(json!({ "dictionaries": maps, "rows": rows }))
}

fn tables(input: &Value) -> Result<Value, String> {
    let position = input["position"].as_u64().ok_or("no position")? as usize;
    let table = ALL.get(position).ok_or("no such table")?;
    Ok(json!({ "columns": table.columns, "file_name": table.file_name }))
}

fn paste(input: &Value) -> Result<Value, String> {
    let rows: Vec<Vec<Cell>> = input["rows"]
        .as_array()
        .ok_or("no rows")?
        .iter()
        .map(|row| {
            row.as_array()
                .map(|cells| {
                    cells
                        .iter()
                        .map(|cell| {
                            if let Some(text) = cell["text"].as_str() {
                                Cell::Text(text.to_string())
                            } else if let Some(raw) = cell["amount_raw"].as_str() {
                                Cell::Amount(AmountE4::new(raw.parse().unwrap_or(0)))
                            } else if let Some(day) = cell["day"].as_str() {
                                DateOnly::from_iso(day).map(Cell::Day).unwrap_or(Cell::Empty)
                            } else {
                                Cell::Empty
                            }
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    let table = PasteTable::new(strings(&input["columns"]), rows);
    Ok(json!({ "html": table.html(), "tab_separated": table.tab_separated() }))
}

fn regex(input: &Value) -> Result<Value, String> {
    let pattern = text(input, "pattern")?;
    let subject = text(input, "text")?;
    let insensitive = input["insensitive"].as_bool().ok_or("no insensitive")?;
    let Ok(compiled) = Regex::new(pattern, insensitive) else { return Ok(json!({ "error": "invalid_pattern" })) };
    Ok(match compiled.first_match(subject) {
        None => json!({ "groups": null }),
        Some(found) => {
            json!({ "groups": (0..found.len()).map(|i| nullable(found.group(i, subject).map(String::from))).collect::<Vec<_>>() })
        }
    })
}

fn operation(operation: &ImportedOperation) -> Value {
    let cp = &operation.counterparty;
    json!({
        "account_amount": amount(operation.account_amount),
        "account_currency": nullable(operation.account_currency.as_ref().map(|c| c.code.clone())),
        "account_ref": operation.account_ref,
        "amount": operation.amount.raw.to_string(),
        "bank_category": nullable(operation.bank_category.clone()),
        "card_tail": nullable(operation.card_tail.clone()),
        "cashback_accrued": amount(operation.cashback_accrued),
        "cashback_month": operation.cashback_month,
        "comment": nullable(operation.comment.clone()),
        "counterparty": {
            "bank_name": nullable(cp.bank_name.clone()),
            "card_mask": nullable(cp.card_mask.clone()),
            "contract_ref": nullable(cp.contract_ref.clone()),
            "name": nullable(cp.name.clone()),
            "phone": nullable(cp.phone.clone()),
        },
        "currency": operation.currency.code,
        "day": operation.moment.day.iso(),
        "description": operation.description,
        "document": nullable(operation.document_id.clone()),
        "fee_amount": amount(operation.fee_amount),
        "kind": operation.kind.raw_value(),
        "mcc": nullable(operation.mcc.clone()),
        "merchant": nullable(operation.merchant.clone()),
        "message": nullable(operation.message.clone()),
        "minute": operation.moment.minute_of_day,
        "posted_on": nullable(operation.posted_on.map(|d| d.iso())),
        "profile": operation.profile_id,
        "source_index": operation.source_index,
        "status": operation.status.raw_value(),
    })
}

fn outcome(outcome: &StatementOutcome) -> Value {
    match outcome {
        StatementOutcome::Unreadable => json!({ "outcome": "unreadable" }),
        StatementOutcome::UnknownFormat { header_hint } => {
            json!({ "header_hint": header_hint, "outcome": "unknown_format" })
        }
        StatementOutcome::Parsed(result) => {
            let header = &result.header;
            json!({
                "checks": result.checks.iter().map(|c| json!({
                    "blocking": c.blocking,
                    "kind": c.kind.raw_value(),
                    "missing_expense": c.missing_expense.raw.to_string(),
                    "missing_income": c.missing_income.raw.to_string(),
                    "passed": c.passed,
                    "violations": c.violations,
                })).collect::<Vec<_>>(),
                "declined": result.declined.iter().map(operation).collect::<Vec<_>>(),
                "header": {
                    "account_number": nullable(header.account_number.clone()),
                    "balance_currency": nullable(header.balance_currency.as_ref().map(|c| c.code.clone())),
                    "closing_balance": amount(header.closing_balance),
                    "contract_number": nullable(header.contract_number.clone()),
                    "footer_expense": amount(header.footer_expense),
                    "footer_income": amount(header.footer_income),
                    "opened_on": nullable(header.opened_on.map(|d| d.iso())),
                    "period_from": nullable(header.period_from.map(|d| d.iso())),
                    "period_to": nullable(header.period_to.map(|d| d.iso())),
                    "product_name": nullable(header.product_name.clone()),
                },
                "importable": result.is_importable(),
                "legacy_encoding": result.used_legacy_encoding,
                "operations": result.operations.iter().map(operation).collect::<Vec<_>>(),
                "outcome": "parsed",
                "profile": result.profile_id,
                "unparsed": result.unparsed.iter().map(|u| json!({
                    "amount": amount(u.amount),
                    "reason": u.reason.raw_value(),
                    "source_index": u.source_index,
                })).collect::<Vec<_>>(),
            })
        }
    }
}

fn statements(input: &Value) -> Result<Value, String> {
    let profiles = statement_profile::all();
    match text(input, "format")? {
        "csv" => Ok(outcome(&statement_parsers::parse_csv(&bytes_of(input)?, &profiles))),
        "pdf" => Ok(outcome(&statement_parsers::parse_pdf_text(&strings(&input["lines"]), &profiles))),
        other => Err(format!("unknown format {other}")),
    }
}

fn profiles(input: &Value) -> Result<Value, String> {
    let position = input["position"].as_u64().ok_or("no position")? as usize;
    let profile = statement_profile::all().into_iter().nth(position).ok_or("no such profile")?;
    let layout = match &profile.layout {
        Layout::Delimited { layout } => json!({
            "amount_style": layout.amount_style.raw_value(),
            "columns": layout.columns.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "credit_words": layout.credit_words,
            "debit_words": layout.debit_words,
            "declined_markers": layout.declined_markers,
            "delimiter": layout.delimiter,
            "description_fields": layout.description_fields,
            "kind": "delimited",
            "pending_markers": layout.pending_markers,
            "required_headers": layout.required_headers,
        }),
        Layout::PdfText { layout } => json!({
            "account_pattern": layout.account_pattern,
            "contract_pattern": layout.contract_pattern,
            "footer_expense_pattern": layout.footer_expense_pattern,
            "footer_income_pattern": layout.footer_income_pattern,
            "kind": "pdf_text",
            "opened_pattern": layout.opened_pattern,
            "period_pattern": layout.period_pattern,
            "row_pattern": layout.row_pattern,
            "signature_fragments": layout.signature_fragments,
            "skip_patterns": layout.skip_patterns,
            "time_pattern": layout.time_pattern,
        }),
    };
    Ok(json!({
        "bank_name": profile.bank_name,
        "file_names_the_bank": profile.file_names_the_bank,
        "id": profile.id,
        "layout": layout,
        "rules": profile.description_rules.iter().map(|r| json!({
            "card": r.card.raw_value(),
            "direction": r.direction.raw_value(),
            "groups": r.groups,
            "id": r.id,
            "kind": r.kind.raw_value(),
            "pattern": r.pattern,
        })).collect::<Vec<_>>(),
        "time_zone": profile.time_zone_id,
    }))
}

fn moment(value: Option<StatementMoment>) -> Value {
    match value {
        None => Value::Null,
        Some(m) => json!({ "day": m.day.iso(), "minute": m.minute_of_day }),
    }
}

fn migration_file(reading: &MigrationFileReading) -> Value {
    match reading {
        MigrationFileReading::Numbers => json!({ "reading": "numbers" }),
        MigrationFileReading::LegacyExcel => json!({ "reading": "legacy_excel" }),
        MigrationFileReading::Unreadable => json!({ "reading": "unreadable" }),
        MigrationFileReading::Table { table, used_legacy_encoding } => {
            let mapping = migration_columns::guess(table);
            let parse = migration_rows::read(table, &mapping);
            json!({
                "categories": parse.categories().iter().map(|k| k.id()).collect::<Vec<_>>(),
                "date_order": mapping.date_order.raw_value(),
                "header": table.header,
                "legacy_encoding": used_legacy_encoding,
                "operations": parse.operations.iter().map(|o| json!({
                    "category": nullable(o.category.as_ref().map(|k| k.id())),
                    "operation": operation(&o.operation),
                })).collect::<Vec<_>>(),
                "reading": "table",
                "roles": (0..table.header.len()).map(|i| mapping.roles.get(&i).map(|r| json!(r.raw_value())).unwrap_or(Value::Null)).collect::<Vec<_>>(),
                "rows": table.rows,
                "signature": table.signature(),
                "skipped_above": table.skipped_above,
                "source": mapping.source.raw_value(),
                "transfers": parse.transfers,
                "unparsed": parse.unparsed.iter().map(|u| json!({
                    "amount": amount(u.amount),
                    "reason": u.reason.raw_value(),
                    "source_index": u.source_index,
                })).collect::<Vec<_>>(),
                "zero_lines": parse.zero_lines,
            })
        }
    }
}

fn migration(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "file" => Ok(migration_file(&migration_table::read(&bytes_of(input)?, text(input, "file_name")?))),
        "amount" => {
            let written = text(input, "text")?;
            let reading = migration_amounts::parse(written);
            Ok(json!({
                "amount": amount(reading.as_ref().map(|r| r.amount)),
                "currency": nullable(reading.and_then(|r| r.currency).map(|c| c.code)),
                "statement_amount": amount(statement_text::parse_amount(written)),
                "statement_repaired": amount(statement_text::parse_repairing_recognition(written)),
            }))
        }
        "date" => {
            let written = text(input, "text")?;
            Ok(json!({
                "day_first": moment(migration_dates::parse(written, Order::DayFirst)),
                "month_first": moment(migration_dates::parse(written, Order::MonthFirst)),
                "order": migration_dates::order_for(&[written.to_string()]).raw_value(),
            }))
        }
        other => Err(format!("unknown kind {other}")),
    }
}

/// `JSONSerialization` with `.prettyPrinted` and `.sortedKeys`: two spaces a level, `" : "`
/// between a key and its value, slashes as they are. The keys of these vectors sort the same by
/// bytes as by Foundation's comparison.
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

fn difference(expected: &[u8], actual: &[u8]) -> Option<String> {
    let offset = expected.iter().zip(actual).position(|(a, b)| a != b).unwrap_or(expected.len().min(actual.len()));
    if offset >= expected.len().max(actual.len()) {
        return None;
    }
    let line = expected[..offset.min(expected.len())].iter().filter(|b| **b == b'\n').count() + 1;
    let show = |bytes: &[u8]| bytes.get(offset).map(|b| b.to_string()).unwrap_or_else(|| "EOF".into());
    Some(format!("first difference at byte {offset} (line {line}): expected {}, got {}", show(expected), show(actual)))
}

/// Checks every case of a topic; all case mismatches are listed, not only the first.
fn check(topic: &str, bytes: &[u8], handler: Handler) -> Result<(), String> {
    let document: Value = serde_json::from_slice(bytes).map_err(|e| format!("not JSON ({e})"))?;
    if document["schemaVersion"] != 1 {
        return Err("schemaVersion is not 1".into());
    }
    let cases = document["cases"].as_array().ok_or("no cases")?;
    let mut worked = Vec::new();
    let mut wrong = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let expected = handler(&case["input"]).map_err(|e| format!("[{index}]: {e}"))?;
        if expected != case["expected"] {
            wrong.push(format!("[{index}] input {}: expected {}, got {}", case["input"], case["expected"], expected));
        }
        let mut written = Map::new();
        written.insert("expected".into(), expected);
        written.insert("input".into(), case["input"].clone());
        worked.push(Value::Object(written));
    }
    if !wrong.is_empty() {
        let shown: Vec<String> = wrong.iter().take(40).cloned().collect();
        return Err(format!("{} of {} cases differ:\n{}", wrong.len(), cases.len(), shown.join("\n")));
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
fn coreCSVVectorsComeOutTheSame() {
    let folder = vectors_folder();
    let listing = std::fs::read_dir(&folder).unwrap_or_else(|_| panic!("{} is missing", folder.display()));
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
    assert!(failures.is_empty(), "vectors:\n{}", failures.join("\n\n"));
    println!("CoreCSV vectors: {checked} topics, byte for byte");
}

#[test]
fn theWriterIsTheOneOfTheSwiftSide() {
    let mut out = String::new();
    // The bytes `JSONSerialization` gives for the same object (checked against Foundation): short
    // escapes for \b \f \r \t \n, `\u001b` for other controls, DEL and U+2028 as they are.
    apple_pretty(
        &json!({ "k": "a\u{08}b\u{0C}c\r\t\n\u{1B}\u{1F}\u{7F}\u{2028}\u{2029}\u{FEFF}\u{85}é\"\\/", "n": null }),
        0,
        &mut out,
    );
    assert_eq!(
        out,
        "{\n  \"k\" : \"a\\bb\\fc\\r\\t\\n\\u001b\\u001f\u{7F}\u{2028}\u{2029}\u{FEFF}\u{85}é\\\"\\\\/\",\n  \"n\" : null\n}"
    );
}

#[test]
fn base64ReadsWhatFoundationWrites() {
    assert_eq!(common::base64("").unwrap(), b"");
    assert_eq!(common::base64("Zg==").unwrap(), b"f");
    assert_eq!(common::base64("Zm9vYmFy").unwrap(), b"foobar");
    assert_eq!(common::base64("77u/").unwrap(), vec![0xEF, 0xBB, 0xBF]);
    assert!(common::base64("Zm9v*").is_none());
}
