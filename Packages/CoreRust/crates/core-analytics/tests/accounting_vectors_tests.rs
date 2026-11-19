//! The shared vectors of CoreAccounting (`Fixtures/vectors/CoreAccounting/*.json`, written by the
//! Swift core): six synthetic histories, each worked out into the rows of the `Ledger`, the
//! income and my expenses of every month and the balance of every account and currency, the
//! whole document written the way the Swift side writes it and compared byte for byte.
//!
//! The `Ledger` lives in the analytics, as it does in Swift, so the vectors of the accounting are
//! read here: the rows are the accounting rules applied, the balances are `AccountBalances`.
#![allow(non_snake_case)]

#[path = "../../../shared-tests/vectors.rs"]
mod vectors;

use std::collections::BTreeSet;

use core_accounting::accounts::account_balances::AccountBalances;
use core_analytics::period::{DayRange, MonthArithmetic, Period};
use core_analytics::{AnalyticsSettings, Dataset, Ledger};
use core_kit::kit::date_only::civil;
use core_kit::kit::decimal_math;
use core_kit::model::{
    Category, Debt, DebtEntry, PaymentMethod, ReconciledBalance, Reconciliation, ReimbursementLink, TransactionEntry,
    Transfer,
};
use core_kit::{AmountE4, CalendarContext, DateOnly, Instant, MonthKey, Uuid};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

type Handler = fn(&Value) -> Result<Value, String>;

const HANDLERS: &[(&str, Handler)] = &[
    ("ledger-20260918-24", ledger),
    ("ledger-20260918-6", ledger),
    ("ledger-42-24", ledger),
    ("ledger-42-6", ledger),
    ("ledger-7-24", ledger),
    ("ledger-7-6", ledger),
];

/// `NSDecimalNumber(decimal:).stringValue`: the plain decimal, no trailing zeros.
fn money(value: AmountE4) -> Value {
    Value::String(decimal_math::plain_description(value.decimal()))
}

fn instant_text(value: Instant) -> Value {
    Value::String(value.to_string())
}

/// `2026-04-01T11:32:00.000Z` → milliseconds since 1970.
fn parse_instant(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() != 24 || bytes[10] != b'T' || bytes[23] != b'Z' {
        return None;
    }
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let day = civil::day_number(DateOnly::new(number(0..4)?, number(5..7)?, number(8..10)?));
    let seconds = day * 86_400 + number(11..13)? * 3600 + number(14..16)? * 60 + number(17..19)?;
    Some(seconds * 1000 + number(20..23)?)
}

/// The input as the Swift side wrote it, in the shape the Rust model reads: moments as
/// milliseconds, the month an income is for as `YYYY-MM`.
fn rust_shape(value: &Value, key: Option<&str>) -> Value {
    match value {
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), rust_shape(v, Some(k)))).collect::<Map<_, _>>())
        }
        Value::Array(items) => Value::Array(items.iter().map(|v| rust_shape(v, key)).collect()),
        Value::String(text) => {
            if key == Some("periodMonth") && text.len() == 10 && text.ends_with("-01") {
                return Value::String(text[..7].to_string());
            }
            match parse_instant(text) {
                Some(millis) => json!(millis),
                None => value.clone(),
            }
        }
        other => other.clone(),
    }
}

fn read<T: DeserializeOwned>(input: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(rust_shape(&input[key], Some(key))).map_err(|e| format!("input «{key}»: {e}"))
}

fn ledger(input: &Value) -> Result<Value, String> {
    let calendar = CalendarContext::utc();
    let today = DateOnly::from_iso(input["today"].as_str().ok_or("no today")?).ok_or("bad today")?;
    let now = Instant::from_millis(parse_instant(input["now"].as_str().ok_or("no now")?).ok_or("bad now")?);
    let months = input["historyMonths"].as_i64().ok_or("no historyMonths")?;
    let entries: Vec<TransactionEntry> = read(input, "entries")?;
    let links: Vec<ReimbursementLink> = read(input, "links")?;
    let categories: Vec<Category> = read(input, "categories")?;
    let debts: Vec<Debt> = read(input, "debts")?;
    let accounts: Vec<PaymentMethod> = read(input, "accounts")?;
    let transfers: Vec<Transfer> = read(input, "transfers")?;
    let debt_entries: Vec<DebtEntry> = read(input, "debtEntries")?;
    let reconciliations: Vec<Reconciliation> = read(input, "reconciliations")?;
    let reconciled: Vec<ReconciledBalance> = read(input, "reconciledBalances")?;
    let cashback = input["cashbackCategoryId"].as_str().and_then(Uuid::parse);

    let dataset = Dataset {
        entries: entries.clone(),
        links,
        categories,
        payment_methods: accounts.clone(),
        debts,
        settings: AnalyticsSettings { cashback_category_id: cashback, ..Default::default() },
        transfers: transfers.clone(),
        ..Default::default()
    };
    let ledger = Ledger::new(dataset, calendar.clone());
    let balances = AccountBalances::build(
        &entries,
        &transfers,
        &debt_entries,
        &ledger.dataset.debts_by_id(),
        &reconciliations,
        &reconciled,
        &accounts,
        &ledger.tree,
        now,
        &calendar,
    );

    // The history starts on the first day of the month `historyMonths − 1` months before today's.
    let first_month = today.month_key().adding_months(1 - months);
    let mut month_keys: BTreeSet<MonthKey> = MonthKey::range(first_month, today.month_key()).into_iter().collect();
    month_keys.extend(ledger.rows.iter().map(|r| r.month));
    let totals: Vec<Value> = month_keys
        .into_iter()
        .map(|month| {
            let period = Period::month(month);
            json!({
                "monthStart": month.first_day().iso(),
                "income": money(ledger.income(&period)),
                "myExpenses": money(ledger.expenses(DayRange::new(period.start(), period.end()))),
            })
        })
        .collect();
    let pairs: Vec<Value> = balances
        .keys()
        .iter()
        .map(|key| {
            json!({
                "accountId": key.account_id.uuid_string(),
                "currency": key.currency.to_string(),
                "amount": balances.balance(key, now).map(money).unwrap_or(Value::Null),
            })
        })
        .collect();
    let rows: Vec<Value> = ledger
        .rows
        .iter()
        .map(|row| {
            json!({
                "amount": money(row.amount_e4),
                "amountRub": money(row.amount_rub_e4),
                "contribution": money(row.contribution),
                "date": row.day.iso(),
                "kind": row.kind.raw_value(),
                "monthStart": row.month.first_day().iso(),
                "currency": row.currency.to_string(),
                "refunded": money(row.refunded_e4),
                "refundedRub": money(row.refunded_rub_e4),
                "occurredAt": instant_text(row.occurred_at),
                "categoryId": row.category_id.map(|id| Value::String(id.uuid_string())).unwrap_or(Value::Null),
                "partId": row.part_id.uuid_string(),
                "transactionId": row.transaction_id.uuid_string(),
            })
        })
        .collect();
    Ok(json!({ "months": totals, "balances": pairs, "rows": rows }))
}

#[test]
fn coreAccountingVectorsComeOutTheSame() {
    let folder = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CoreAccounting");
    match vectors::check_folder(folder, HANDLERS) {
        Ok(checked) => println!("CoreAccounting vectors: {checked} topics, byte for byte"),
        Err(problem) => panic!("{problem}"),
    }
}

#[test]
fn instantsReadAsTheSwiftSideWritesThem() {
    assert_eq!(parse_instant("1970-01-01T00:00:00.000Z"), Some(0));
    assert_eq!(parse_instant("2026-09-18T23:59:59.999Z"), Some(1_789_775_999_999));
    assert_eq!(instant_text(Instant::from_millis(1_789_775_999_999)), json!("2026-09-18T23:59:59.999Z"));
    assert_eq!(parse_instant("2026-09-18"), None);
}
