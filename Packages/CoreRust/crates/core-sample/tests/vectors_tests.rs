//! The shared vectors of CoreSample (`Fixtures/vectors/CoreSample/*.json`, written by the Swift
//! core): the demo set made again from its seed, its last day and the moment it was made, row for
//! row, and the large set as the SHA-256 of the same document and the counts of its rows.
#![allow(non_snake_case)]

#[path = "../../../shared-tests/vectors.rs"]
mod vectors;

mod shape;

use core_archive::sha256;
use core_kit::{CalendarContext, DateOnly, Instant};
use core_sample::{SampleDataGenerator, SampleDataSet};
use serde_json::{Map, Value, json};
use shape::{first_difference, parse_instant, written};

/// What one case says to make: the set and the calendar it was made in.
fn made(input: &Value) -> Result<SampleDataSet, String> {
    let seed: u64 = input["seed"].as_str().and_then(|s| s.parse().ok()).ok_or("no seed")?;
    let months = input["history_months"].as_i64().ok_or("no history_months")?;
    let density = input["density"].as_i64().ok_or("no density")?;
    let today = DateOnly::from_iso(input["today"].as_str().ok_or("no today")?).ok_or("bad today")?;
    let now = Instant::from_millis(parse_instant(input["now"].as_str().ok_or("no now")?).ok_or("bad now")?);
    let language = input["language"].as_str().ok_or("no language")?;
    let demo = input["demo"].as_bool().ok_or("no demo")?;
    if input["time_zone"] != "Europe/Moscow" {
        return Err("only sets made in Moscow are recorded".into());
    }
    let calendar = CalendarContext::moscow();
    Ok(SampleDataGenerator::new(seed)
        .generate(months, today, Some(now), &calendar, language, density)
        .with_every_feature(seed, &calendar, language, Some(now), demo)
        .assigning_accounts()
        .assigning_banks())
}

fn money(amount: core_kit::AmountE4) -> Value {
    Value::String(amount.decimal().normalize().to_string())
}

/// The document of a set, as `CoreSampleVectors.contents(of:)` writes it.
fn contents(set: &SampleDataSet) -> Value {
    let planning = set.planning();
    let pairs = |map: &std::collections::BTreeMap<core_kit::Uuid, core_kit::AmountE4>| -> Value {
        let mut rows: Vec<_> = map.iter().map(|(k, v)| (k.uuid_string(), *v)).collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Array(rows.into_iter().map(|(k, v)| json!([k, money(v)])).collect())
    };
    let known: Vec<Value> = set
        .expectations
        .month_keys()
        .into_iter()
        .map(|month| {
            let known = set.expectations.month(month);
            let others = &known.for_others;
            let mut roots: Vec<_> =
                known.by_root_category.iter().map(|(k, v)| (k.map(|id| id.uuid_string()), *v)).collect();
            roots.sort_by_key(|a| a.0.clone().unwrap_or_default());
            let mut qualities: Vec<_> = known.by_quality.iter().map(|(k, v)| (k.raw_value(), *v)).collect();
            qualities.sort_by(|a, b| a.0.cmp(b.0));
            json!({
                "month_start": month.first_day().iso(),
                "my_expenses": money(known.my_expenses),
                "by_root_category": roots.into_iter().map(|(k, v)| json!([k, money(v)])).collect::<Vec<_>>(),
                "by_quality": qualities.into_iter().map(|(k, v)| json!([k, money(v)])).collect::<Vec<_>>(),
                "for_others": {
                    "paid": money(others.paid), "returned": money(others.returned),
                    "written_off": money(others.written_off), "waiting": money(others.waiting),
                    "shortfall": money(others.shortfall),
                },
                "income": money(known.income),
                "surplus": money(known.surplus),
                "cashback_by_method": pairs(&known.cashback_by_method),
            })
        })
        .collect();
    let settings: Vec<Value> = set.settings.iter().map(|(k, v)| json!([k, v])).collect();
    let mut ends: Vec<_> = set.account_expectations.iter().collect();
    ends.sort_by(|a, b| {
        (a.0.account_id.uuid_string(), a.0.currency.code.clone())
            .cmp(&(b.0.account_id.uuid_string(), b.0.currency.code.clone()))
    });
    let ends: Vec<Value> =
        ends.into_iter().map(|(k, v)| json!([k.account_id.uuid_string(), k.currency.code, money(*v)])).collect();
    let mut document = Map::new();
    let mut put = |key: &str, value: Value| {
        document.insert(key.to_string(), value);
    };
    put("categories", written(&set.categories));
    put("people", written(&set.people));
    put("places", written(&set.places));
    put("accounts", written(&set.payment_methods));
    put("events", written(&set.events));
    put("templates", written(&set.templates));
    put("goals", written(&set.goals));
    put("debts", written(&set.debts));
    put("debt_entries", written(&set.debt_entries));
    put("entries", written(&set.entries));
    put("links", written(&set.links));
    put("cashback_category_id", Value::String(set.cashback_category_id.uuid_string()));
    put("first_day", Value::String(set.first_day.iso()));
    put("last_day", Value::String(set.last_day.iso()));
    put("account_groups", written(&set.account_groups));
    put("transfers", written(&set.transfers));
    put("reconciliations", written(&set.reconciliations));
    put("reconciled_balances", written(&set.reconciled_balances));
    put("settings", Value::Array(settings));
    put("one_off_payments", written(&set.one_off_payments));
    put("cards", written(&set.cards));
    put("cashback_rules", written(&set.cashback_rules));
    put("banks", written(&set.banks));
    put("added_expected_income", written(&set.added_expected_income));
    put("assets", written(&set.assets));
    put("asset_valuations", written(&set.asset_valuations));
    put("debt_costs", written(&set.debt_costs));
    put("debt_instalments", written(&set.debt_instalments));
    put("allocation_rules", written(&set.allocation_rules));
    put("custom_currencies", written(&set.custom_currencies));
    put("rates", written(&set.rates));
    put(
        "planning",
        json!({
            "scheduled": written(&planning.scheduled),
            "prices": written(&planning.prices),
            "expected": written(&planning.expected),
            "expected_links": written(&planning.expected_links),
            "budgets": written(&planning.budgets),
        }),
    );
    put("known_answers", Value::Array(known));
    put("account_expectations", Value::Array(ends));
    Value::Object(document)
}

fn demo(input: &Value) -> Result<Value, String> {
    Ok(contents(&made(input)?))
}

fn large(input: &Value) -> Result<Value, String> {
    let set = made(input)?;
    let mut bytes = String::new();
    vectors::apple_pretty(&contents(&set), 0, &mut bytes);
    Ok(json!({
        "sha256": sha256::hex_digest(bytes.as_bytes()),
        "counts": {
            "entries": set.entries.len(),
            "deleted": set.entries.iter().filter(|e| e.transaction.is_deleted()).count(),
            "parts": set.entries.iter().map(|e| e.parts.len()).sum::<usize>(),
            "transfers": set.transfers.len(),
            "categories": set.categories.len(),
            "accounts": set.payment_methods.len(),
            "debts": set.debts.len(),
            "debt_entries": set.debt_entries.len(),
            "reconciliations": set.reconciliations.len(),
            "reconciled_balances": set.reconciled_balances.len(),
            "cards": set.cards.len(),
            "banks": set.banks.len(),
            "links": set.links.len(),
        },
    }))
}

fn document(topic: &str) -> Value {
    let path = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CoreSample").join(format!("{topic}.json"));
    serde_json::from_slice(&std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).expect("JSON")
}

/// Every case of the demo, made again by the Rust generator, row for row; the first difference is
/// named by its path.
#[test]
fn theDemoSetIsMadeAgainRowForRow() {
    for (index, case) in document("demo")["cases"].as_array().expect("cases").iter().enumerate() {
        let made = demo(&case["input"]).unwrap_or_else(|e| panic!("[{index}]: {e}"));
        if let Some(difference) = first_difference(&case["expected"], &made, "expected") {
            panic!("[{index}] {}: {difference}", case["input"]);
        }
    }
}

/// The large set: its counts and the digest of its document.
#[test]
fn theLargeSetHasTheSameDigest() {
    let document = document("large");
    let case = &document["cases"][0];
    let made = large(&case["input"]).expect("the large set");
    assert_eq!(made["counts"], case["expected"]["counts"]);
    assert_eq!(made["sha256"], case["expected"]["sha256"]);
}

/// Both topics, byte for byte, the way every target's vectors are checked.
#[test]
fn theSampleVectorsMatchByteForByte() {
    let folder = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CoreSample");
    let checked = vectors::check_folder(folder, &[("demo", demo), ("large", large)]);
    assert_eq!(checked, Ok(2), "CoreSample vectors");
    println!("CoreSample vectors: 2 topics");
}
