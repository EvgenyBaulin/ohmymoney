//! The custom currencies, the answers for dues of expected incomes and the utilities in the export.
#![allow(non_snake_case)]

use std::collections::BTreeMap;

use core_csv::csv_reader;
use core_csv::csv_writer::CsvWriter;
use core_csv::export_tables::{self, ALL};
use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Instant, MonthKey, Uuid};

fn back(row: &BTreeMap<String, String>) -> Option<CustomCurrency> {
    let symbol = row.get("symbol").filter(|s| !s.is_empty()).cloned();
    Some(CustomCurrency {
        code: CurrencyCode::new(row.get("code")?),
        name: row.get("name")?.clone(),
        symbol,
        fraction_digits: row.get("fraction_digits")?.parse().ok()?,
        archived: row.get("archived").is_some_and(|a| a == "true"),
        sort: row.get("sort")?.parse().ok()?,
        ..CustomCurrency::default()
    })
}

/// Every custom currency goes out to `custom_currencies.csv` and comes back from it as it was.
#[test]
fn theRowsComeBackAsTheyWent() {
    let currencies = vec![
        CustomCurrency {
            code: CurrencyCode::new("UST"),
            name: "Tether, \"USDT\"".into(),
            symbol: Some("₮".into()),
            fraction_digits: 4,
            ..CustomCurrency::default()
        },
        CustomCurrency {
            code: CurrencyCode::new("PTS"),
            name: "баллы".into(),
            fraction_digits: 0,
            archived: true,
            sort: 1,
            ..CustomCurrency::default()
        },
    ];
    let mut writer = CsvWriter::new(export_tables::CUSTOM_CURRENCIES.columns);
    for currency in &currencies {
        writer.append(&export_tables::row(currency)).unwrap();
    }
    let rows = csv_reader::dictionaries(&writer.data()).unwrap();
    assert_eq!(rows.iter().map(back).collect::<Vec<_>>(), currencies.into_iter().map(Some).collect::<Vec<_>>());
    assert_eq!(rows[0]["archived"], "false");
    assert_eq!(rows[1]["symbol"], "");
}

/// The answers for single dues of recurring expected incomes go last, one file: the day the
/// recurrence puts the due on and the day it was moved to — empty when it is skipped.
#[test]
fn theFileComesLastAndASkippedDueHasNoDay() {
    // The last file of schema 34; the challenges of schema 36 came after it.
    assert_eq!(ALL[ALL.len() - 2], export_tables::EXPECTED_INCOME_DUES);
    assert_eq!(export_tables::EXPECTED_INCOME_DUES.columns, ["id", "expected_income_id", "due_on", "moved_to"]);
    let income = Uuid::parse("0D0D0D0D-0000-4000-8000-000000000001").unwrap();
    let skipped = ExpectedIncomeDue::new(income, DateOnly::new(2026, 9, 5), None);
    let moved = ExpectedIncomeDue::new(income, DateOnly::new(2026, 10, 5), Some(DateOnly::new(2026, 10, 12)));
    let mut writer = CsvWriter::new(export_tables::EXPECTED_INCOME_DUES.columns);
    writer.append(&export_tables::row(&skipped)).unwrap();
    writer.append(&export_tables::row(&moved)).unwrap();
    let rows = csv_reader::dictionaries(&writer.data()).unwrap();
    let column = |name: &str| rows.iter().map(|r| r[name].clone()).collect::<Vec<_>>();
    assert_eq!(column("id"), [skipped.id.uuid_string(), moved.id.uuid_string()]);
    assert_eq!(column("expected_income_id"), [income.uuid_string(), income.uuid_string()]);
    assert_eq!(column("due_on"), ["2026-09-05", "2026-10-05"]);
    assert_eq!(column("moved_to"), ["", "2026-10-12"]);
}

/// The challenges of schema 36 go last, one file, with the row the Swift core writes: the lists
/// are JSON arrays without escaped slashes, a limit and a baseline decimal strings, empty for none.
#[test]
fn theChallengesComeLastWithTheShapeOfTheirHeader() {
    assert_eq!(*ALL.last().unwrap(), export_tables::CHALLENGES);
    let cafes = Uuid::parse("0E0E0E0E-0000-4000-8000-000000000001").unwrap();
    let music = Uuid::parse("0E0E0E0E-0000-4000-8000-000000000002").unwrap();
    let cap = Challenge {
        id: Uuid::parse("0E0E0E0E-0000-4000-8000-0000000000C1").unwrap(),
        title: "Кафе, \"не больше\"".into(),
        kind_text: "cap".into(),
        start: DateOnly::new(2026, 11, 1),
        end: DateOnly::new(2026, 11, 30),
        category_ids: vec![cafes],
        keywords: vec!["кофе/чай".into()],
        limit: Some(AmountE4::whole(5_000)),
        baseline: Some(AmountE4::new(82_005_000)),
        known_subscription_ids: vec![music],
        stopped_on: Some(DateOnly::new(2026, 11, 20)),
        created_on: DateOnly::new(2026, 10, 31),
    };
    let row = export_tables::challenge_row(&cap, 0);
    assert_eq!(row.len(), export_tables::CHALLENGES.columns.len());
    assert_eq!(
        row,
        [
            "0E0E0E0E-0000-4000-8000-0000000000C1".to_string(),
            "Кафе, \"не больше\"".into(),
            "cap".into(),
            "2026-11-01".into(),
            "2026-11-30".into(),
            format!("[\"{}\"]", cafes.uuid_string()),
            "[\"кофе/чай\"]".into(),
            "5000".into(),
            "8200.5".into(),
            format!("[\"{}\"]", music.uuid_string()),
            "2026-11-20".into(),
            "2026-10-31".into(),
            "0".into(),
        ]
    );
    let bare = Challenge { kind_text: "aNewerKind".into(), ..Challenge::default() };
    let row = export_tables::challenge_row(&bare, 3);
    assert_eq!(&row[5..9], ["[]", "[]", "", ""]);
    assert_eq!(row[2], "aNewerKind");
    assert_eq!(row[10], "");
    assert_eq!(row[12], "3");
}

/// The utilities go last, as four files, and their rows have the shape of their headers: a meter
/// of a kind this build does not know keeps its word.
#[test]
fn theFourFilesComeLastAndRowsMatchTheirHeaders() {
    assert_eq!(
        ALL[ALL.len() - 6..ALL.len() - 2],
        [
            export_tables::UTILITY_METERS,
            export_tables::UTILITY_READINGS,
            export_tables::UTILITY_BILLS,
            export_tables::UTILITY_CHARGES
        ]
    );
    let meter = UtilityMeter {
        name: "Свет, день".into(),
        kind_key: "solar".into(),
        unit: "kWh".into(),
        tariff_e4: Some(AmountE4::new(64_300)),
        submit_from: Some(20),
        submit_to: Some(25),
        provider: Some("Энергосбыт".into()),
        ..UtilityMeter::default()
    };
    let at = Instant::from_seconds(1_790_000_000);
    let reading = UtilityReading {
        meter_id: meter.id,
        day: DateOnly::new(2026, 11, 21),
        value_e4: AmountE4::new(12_345_600),
        restart: true,
        recorded_at: at,
        ..UtilityReading::default()
    };
    let bill = UtilityBill {
        provider: "УК".into(),
        period: MonthKey::new(2026, 11),
        total_e4: AmountE4::whole(4_400),
        pay_by: Some(DateOnly::new(2026, 12, 10)),
        recorded_at: at,
        ..UtilityBill::default()
    };
    let charge = UtilityCharge {
        bill_id: bill.id,
        service: "ХВС".into(),
        amount_e4: AmountE4::whole(-120),
        quantity_e4: Some(AmountE4::new(35_000)),
        meter_id: Some(meter.id),
        ..UtilityCharge::default()
    };
    let meter_row = export_tables::row(&meter);
    assert_eq!(meter_row.len(), export_tables::UTILITY_METERS.columns.len());
    assert!(meter_row[2] == "solar" && meter_row[4] == "6.43" && meter_row[6] == "20");
    assert_eq!(meter_row[10], "false");
    let reading_row = export_tables::row(&reading);
    assert_eq!(reading_row.len(), export_tables::UTILITY_READINGS.columns.len());
    assert!(reading_row[3] == "1234.56" && reading_row[4] == "true" && reading_row[6].is_empty());
    let bill_row = export_tables::row(&bill);
    assert_eq!(bill_row.len(), export_tables::UTILITY_BILLS.columns.len());
    assert!(bill_row[2] == "2026-11" && bill_row[3] == "4400" && bill_row[5] == "2026-12-10");
    let charge_row = export_tables::row(&charge);
    assert_eq!(charge_row.len(), export_tables::UTILITY_CHARGES.columns.len());
    assert!(charge_row[3] == "-120" && charge_row[4] == "3.5" && charge_row[5].is_empty());
}
