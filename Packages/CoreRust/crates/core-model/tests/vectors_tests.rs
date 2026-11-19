//! The shared vectors of CoreModel (`Fixtures/vectors/CoreModel/*.json`, written by the Swift core):
//! for every topic file the Rust core works out each case from its input, the whole document is
//! written the way the Swift side writes it and compared byte for byte — the features, every
//! prediction in basis points, the model file (whole, or by its SHA-256), the fingerprints, the
//! measurements and the report text.
//!
//! A topic file this reader has no handler for fails, so a vector is never taken for checked when
//! it was not.
#![allow(non_snake_case)]

#[path = "../../../shared-tests/vectors.rs"]
mod vectors;

use std::collections::BTreeMap;

use core_kit::model::{CategoryKind, CategorySource, SystemRole};
use core_kit::{CalendarContext, DateOnly, Instant, Uuid, Zone};
use core_model::category_model_file::{self, Refusal};
use core_model::category_model_options::recency;
use core_model::category_training::{self, Row};
use core_model::csv_export_reader::CsvExportReader;
use core_model::evaluation_report;
use core_model::prequential_evaluation::{self, Metrics};
use core_model::{
    CategoryExample, CategoryModel, CategoryModelOptions, CategoryModelReadiness, CategoryPrediction, CategoryQuery,
    Summary, category_features,
};
use serde_json::{Value, json};

const HANDLERS: &[(&str, vectors::Handler)] = &[
    ("evaluation", evaluation),
    ("features", features),
    ("file", file),
    ("model", model),
    ("reader", reader),
    ("recency", recency_topic),
    ("training", training),
];

#[test]
fn theCoreModelVectorsAgreeByteForByte() {
    let folder = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CoreModel");
    match vectors::check_folder(folder, HANDLERS) {
        Ok(count) => println!("CoreModel vectors: {count} topics, byte for byte"),
        Err(problems) => panic!("{problems}"),
    }
}

// MARK: Reading the input

fn text<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key].as_str().ok_or_else(|| format!("input has no text «{key}»"))
}

fn int(input: &Value, key: &str) -> Result<i64, String> {
    input[key].as_i64().ok_or_else(|| format!("input has no number «{key}»"))
}

fn parsed(input: &Value, key: &str) -> Result<i64, String> {
    text(input, key)?.parse().map_err(|_| format!("«{key}» is no integer"))
}

fn array<'a>(input: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    input[key].as_array().ok_or_else(|| format!("input has no list «{key}»"))
}

fn uuid(value: &Value) -> Result<Option<Uuid>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(text) => Uuid::parse(text).map(Some).ok_or_else(|| format!("bad id {text}")),
        _ => Err("an id is text or null".into()),
    }
}

fn day(input: &Value, key: &str) -> Result<DateOnly, String> {
    DateOnly::from_iso(text(input, key)?).ok_or_else(|| format!("bad day «{key}»"))
}

fn base64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut buffer, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return Err("not base64".into()),
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Ok(out)
}

fn query(value: &Value) -> Result<CategoryQuery, String> {
    Ok(CategoryQuery {
        day: day(value, "day")?,
        weekday: int(value, "weekday")?,
        kind: CategoryKind::from_raw_value(text(value, "kind")?).ok_or("bad kind")?,
        text: text(value, "text")?.to_string(),
        place_id: uuid(&value["place"])?,
        payment_method_id: uuid(&value["payment_method"])?,
        for_whom: text(value, "for_whom")?.to_string(),
        for_person_id: uuid(&value["for_person"])?,
        amount_whole: parsed(value, "amount")?,
    })
}

fn example(value: &Value) -> Result<CategoryExample, String> {
    Ok(CategoryExample {
        query: query(&value["query"])?,
        part_id: uuid(&value["part"])?.ok_or("no part")?,
        category_id: uuid(&value["category"])?.ok_or("no category")?,
    })
}

fn examples(input: &Value, key: &str) -> Result<Vec<CategoryExample>, String> {
    array(input, key)?.iter().map(example).collect()
}

fn options(value: &Value) -> Result<CategoryModelOptions, String> {
    Ok(CategoryModelOptions {
        minimum_examples: int(value, "minimum_examples")?,
        minimum_per_class: int(value, "minimum_per_class")?,
        confidence_threshold_bp: int(value, "confidence_threshold_bp")?,
        suggestion_floor_bp: int(value, "suggestion_floor_bp")?,
        half_life_days: int(value, "half_life_days")?,
        feature_smoothing_milli: int(value, "feature_smoothing_milli")?,
        prior_smoothing_milli: int(value, "prior_smoothing_milli")?,
        exact_minimum_observations: int(value, "exact_minimum_observations")?,
        top_k: int(value, "top_k")?,
    })
}

fn uuid_pairs(value: &Value) -> Result<BTreeMap<Uuid, i64>, String> {
    let mut map = BTreeMap::new();
    for pair in value.as_array().ok_or("no pairs")? {
        map.insert(uuid(&pair[0])?.ok_or("no id")?, pair[1].as_i64().ok_or("no count")?);
    }
    Ok(map)
}

// MARK: Writing the expected

fn nullable(value: Option<String>) -> Value {
    value.map(Value::String).unwrap_or(Value::Null)
}

fn query_json(query: &CategoryQuery) -> Value {
    json!({
        "amount": query.amount_whole.to_string(), "day": query.day.iso(),
        "for_person": nullable(query.for_person_id.map(|id| id.uuid_string())),
        "for_whom": query.for_whom, "kind": query.kind.raw_value(),
        "payment_method": nullable(query.payment_method_id.map(|id| id.uuid_string())),
        "place": nullable(query.place_id.map(|id| id.uuid_string())), "text": query.text,
        "weekday": query.weekday,
    })
}

fn readiness_json(readiness: CategoryModelReadiness) -> Value {
    match readiness {
        CategoryModelReadiness::On { classes } => json!({ "name": "on", "classes": classes }),
        CategoryModelReadiness::TooFewExamples { have, needed } => {
            json!({ "name": "too_few_examples", "have": have, "needed": needed })
        }
        CategoryModelReadiness::NoClassReady { needed } => json!({ "name": "no_class_ready", "needed": needed }),
    }
}

fn prediction_json(prediction: &CategoryPrediction) -> Value {
    json!({
        "applies_top": prediction.applies_top,
        "readiness": readiness_json(prediction.readiness),
        "suggestions": prediction.suggestions.iter()
            .map(|s| json!([s.category_id.uuid_string(), s.confidence_bp, s.reason.raw_value()]))
            .collect::<Vec<_>>(),
    })
}

fn summary_json(summary: &Summary) -> Value {
    json!({
        "anchor": summary.anchor_day.iso(), "classes": summary.classes, "classes_ready": summary.classes_ready,
        "examples": summary.examples, "exact_keys": summary.exact_keys, "features": summary.features,
    })
}

fn pairs_json(map: &BTreeMap<Uuid, i64>) -> Value {
    Value::Array(map.iter().map(|(id, count)| json!([id.uuid_string(), count])).collect())
}

fn metrics_json(metrics: &Metrics) -> Value {
    json!({
        "asked": metrics.asked, "baseline_last_same_text_bp": metrics.baseline_last_same_text_bp,
        "baseline_most_frequent_bp": metrics.baseline_most_frequent_bp, "classes": metrics.classes,
        "classes_ready": metrics.classes_ready, "coverage_bp": metrics.coverage_bp,
        "examples": metrics.examples, "macro_f1_bp": metrics.macro_f1_bp,
        "precision_bp": metrics.precision_bp, "recall_by_class": pairs_json(&metrics.recall_by_class),
        "support_by_class": pairs_json(&metrics.support_by_class), "top1_bp": metrics.top1_bp,
        "top3_bp": metrics.top3_bp,
    })
}

fn trained_at() -> Instant {
    Instant::from_seconds(1_789_000_000)
}

fn file_text(model: &CategoryModel) -> Result<String, String> {
    String::from_utf8(category_model_file::data(model, trained_at())).map_err(|_| "file not UTF-8".into())
}

fn file_digest(model: &CategoryModel) -> String {
    category_model_file::checksum(&category_model_file::data(model, trained_at()))
}

fn row_json(row: &Row) -> Value {
    json!({
        "category": nullable(row.category_id.map(|id| id.uuid_string())),
        "deleted": row.is_deleted, "external_id": nullable(row.external_id.clone()),
        "part": row.part_id.uuid_string(), "query": query_json(&row.query),
        "source": row.category_source.raw_value(),
        "system_role": nullable(row.system_role.map(|role| role.raw_value().to_string())),
    })
}

// MARK: Handlers

fn features(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "text" => {
            let note = text(input, "text")?;
            Ok(json!({
                "grams": category_features::grams(note),
                "normalized": category_features::normalize(note),
                "words": category_features::words(note),
            }))
        }
        "query" => {
            let query = query(&input["query"])?;
            Ok(json!({ "exact_key": nullable(query.exact_key()), "keys": query.feature_keys() }))
        }
        "bucket" => Ok(json!({ "bucket": category_features::amount_bucket(parsed(input, "amount")?) })),
        other => Err(format!("unknown kind {other}")),
    }
}

fn recency_topic(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "weight" => {
            let half_life = int(input, "half_life")?;
            let weights: Result<Vec<String>, String> = array(input, "deltas")?
                .iter()
                .map(|delta| {
                    let delta = delta.as_i64().ok_or("delta")?;
                    Ok(recency::weight(delta, half_life).to_string())
                })
                .collect();
            Ok(json!({ "weights": weights? }))
        }
        "day_number" => {
            let parts = array(input, "day")?;
            let at = |index: usize| parts.get(index).and_then(Value::as_i64).ok_or("day part");
            Ok(json!({ "number": recency::day_number(DateOnly::new(at(0)?, at(1)?, at(2)?)) }))
        }
        other => Err(format!("unknown kind {other}")),
    }
}

fn model(input: &Value) -> Result<Value, String> {
    let name = text(input, "kind")?;
    let options = options(&input["options"])?;
    let anchor = day(input, "anchor")?;
    let examples = examples(input, "examples")?;
    let mut model = CategoryModel::train(&examples, anchor, options);
    let mut predictions = Vec::new();
    for asked in array(input, "queries")? {
        let candidates: Result<Vec<Uuid>, String> = asked["candidates"]
            .as_array()
            .ok_or("no candidates")?
            .iter()
            .map(|id| uuid(id)?.ok_or_else(|| "null candidate".to_string()))
            .collect();
        predictions.push(prediction_json(&model.predict(&query(&asked["query"])?, &candidates?)));
    }
    let file = if name == "standard" { file_text(&model)? } else { file_digest(&model) };
    let summary = summary_json(&model.summary());
    let corrections = examples_list(array(input, "corrections")?)?;
    let originals: Vec<&CategoryExample> = examples.iter().step_by(10).collect();
    if originals.len() != corrections.len() {
        return Err("corrections do not line up".into());
    }
    for (original, right) in originals.iter().zip(&corrections) {
        model.unlearn(original);
        model.learn(right);
    }
    for example in examples.iter().take(int(input, "taken_back")? as usize) {
        model.unlearn(example);
    }
    Ok(json!({
        "corrected_file": file_digest(&model),
        "file": file,
        "predictions": predictions,
        "summary": summary,
    }))
}

fn examples_list(values: &[Value]) -> Result<Vec<CategoryExample>, String> {
    values.iter().map(example).collect()
}

fn file(input: &Value) -> Result<Value, String> {
    let data = base64(text(input, "data")?)?;
    if input["kind"].as_str() == Some("checksum") {
        return Ok(json!({ "checksum": category_model_file::checksum(&data) }));
    }
    Ok(match category_model_file::model(&data, &options(&input["expecting"])?) {
        Ok(read) => json!({ "file": file_digest(&read), "summary": summary_json(&read.summary()) }),
        Err(refusal) => json!({ "refusal": Refusal::raw_value(refusal) }),
    })
}

fn training(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "rows" => {
            let mut rows = Vec::new();
            for row in array(input, "rows")? {
                rows.push(Row {
                    part_id: uuid(&row["part"])?.ok_or("no part")?,
                    category_id: uuid(&row["category"])?,
                    system_role: match row["system_role"].as_str() {
                        Some(role) => Some(SystemRole::from_raw_value(role).ok_or("bad role")?),
                        None => None,
                    },
                    category_source: CategorySource::from_raw_value(text(row, "source")?).ok_or("bad source")?,
                    external_id: row["external_id"].as_str().map(str::to_string),
                    is_deleted: row["deleted"].as_bool().ok_or("deleted")?,
                    query: query(&row["query"])?,
                });
            }
            let examples = category_training::examples(&rows);
            Ok(json!({
                "fingerprint": category_training::fingerprint(&examples),
                "labelled": rows.iter().map(category_training::is_labelled).collect::<Vec<_>>(),
                "parts": examples.iter().map(|e| e.part_id.uuid_string()).collect::<Vec<_>>(),
            }))
        }
        "fingerprint" => Ok(json!({ "fingerprint": category_training::fingerprint(&examples(input, "examples")?) })),
        other => Err(format!("unknown kind {other}")),
    }
}

fn evaluation(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "report" => {
            let examples = examples(input, "examples")?;
            let anchor = match input["anchor"].as_str() {
                Some(iso) => Some(DateOnly::from_iso(iso).ok_or("bad anchor")?),
                None => None,
            };
            let report = prequential_evaluation::report(&examples, options(&input["options"])?, anchor);
            let months: Vec<Value> =
                report.months.iter().map(|m| json!([m.month.iso(), m.asked, m.accuracy_bp, m.history_bp])).collect();
            Ok(json!({
                "metrics": metrics_json(&report.metrics),
                "months": months,
                "text": evaluation_report::text(&report.metrics, examples.len() as i64 * 37 + 5),
            }))
        }
        "curve" => {
            let thresholds: Result<Vec<i64>, String> =
                array(input, "thresholds")?.iter().map(|t| t.as_i64().ok_or_else(|| "threshold".into())).collect();
            Ok(json!({ "text": evaluation_report::curve(&examples(input, "examples")?, &thresholds?) }))
        }
        "fraction" => {
            let points: Result<Vec<String>, String> = array(input, "points")?
                .iter()
                .map(|p| p.as_i64().map(evaluation_report::fraction).ok_or_else(|| "point".into()))
                .collect();
            Ok(json!({ "fractions": points? }))
        }
        "share" => {
            let shares: Result<Vec<i64>, String> = array(input, "pairs")?
                .iter()
                .map(|pair| match (pair[0].as_i64(), pair[1].as_i64()) {
                    (Some(part), Some(whole)) => Ok(prequential_evaluation::share(part, whole)),
                    _ => Err("pair".into()),
                })
                .collect();
            Ok(json!({ "shares": shares? }))
        }
        "macro_f1" => Ok(json!({
            "macro_f1": prequential_evaluation::macro_f1(
                &uuid_pairs(&input["hits"])?,
                &uuid_pairs(&input["support"])?,
                &uuid_pairs(&input["predicted"])?,
            )
        })),
        other => Err(format!("unknown kind {other}")),
    }
}

fn zone(identifier: &str) -> Result<Zone, String> {
    Zone::from_identifier(identifier).ok_or_else(|| format!("unknown zone {identifier}"))
}

fn reader(input: &Value) -> Result<Value, String> {
    let calendar_input = &input["calendar"];
    let unrecorded = match calendar_input["unrecorded"].as_str() {
        Some(identifier) => Some(zone(identifier)?),
        None => None,
    };
    let calendar =
        CalendarContext::new(zone(text(calendar_input, "zone")?)?, unrecorded, int(calendar_input, "first_weekday")?);
    let reader = CsvExportReader::from_data(
        text(input, "transactions")?.as_bytes(),
        text(input, "parts")?.as_bytes(),
        text(input, "categories")?.as_bytes(),
        calendar,
    )
    .map_err(|error| error.to_string())?;
    Ok(json!({
        "examples": reader.examples().iter().map(|e| e.part_id.uuid_string()).collect::<Vec<_>>(),
        "rows": reader.rows().iter().map(row_json).collect::<Vec<_>>(),
    }))
}
