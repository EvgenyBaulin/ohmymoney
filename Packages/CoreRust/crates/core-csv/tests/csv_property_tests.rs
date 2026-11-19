//! CSV files drawn at random read back as they were written; amounts, instants and breakdowns are
//! written so that they read back exactly.
#![allow(non_snake_case)]

mod common;

use common::CsvDraws;
use core_csv::csv_reader;
use core_csv::csv_value;
use core_csv::csv_writer::CsvWriter;
use core_csv::reconciliation_breakdown;
use core_kit::kit::decimal_math;
use core_kit::model::ReconciliationAmount;
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant};

/// Tables of drawn texts: every cell comes back exactly, header included, in any shape of table.
#[test]
fn aDrawnTableReadsBackCellForCell() {
    for seed in 1..=300u64 {
        let mut draws = CsvDraws::new(seed);
        let width = draws.int(1, 12);
        let header: Vec<String> = (0..width).map(|i| format!("c{i}")).collect();
        let mut writer = CsvWriter::new(&header);
        let mut rows: Vec<Vec<String>> = Vec::new();
        for _ in 0..draws.int(0, 15) {
            let row: Vec<String> = (0..width).map(|_| draws.text()).collect();
            writer.append(&row).unwrap();
            rows.push(row);
        }
        let data = writer.data();
        let read = csv_reader::rows(&data).unwrap();
        let mut expected = vec![header.clone()];
        expected.extend(rows.clone());
        assert_eq!(read, expected, "seed {seed}");
        let maps = csv_reader::dictionaries(&data).unwrap();
        assert_eq!(maps.len(), rows.len());
        for (map, row) in maps.iter().zip(&rows) {
            let values: Vec<String> = header.iter().map(|h| map[h].clone()).collect();
            assert_eq!(&values, row);
        }
    }
}

/// Bytes that are not a CSV file never stop the reader: it gives rows or says why it cannot.
#[test]
fn anyBytesAreReadOrRefusedNeverTrapped() {
    let mut draws = CsvDraws::new(77);
    for _ in 0..2_000 {
        let count = draws.int(0, 64);
        let bytes: Vec<u8> = (0..count)
            .map(|_| {
                if draws.chance(1, 2) {
                    draws.pick(&[0x22u8, 0x2C, 0x0A, 0x0D, 0xEF, 0xBB, 0xBF])
                } else {
                    draws.next() as u8
                }
            })
            .collect();
        let _ = csv_reader::rows(&bytes);
        let _ = csv_reader::dictionaries(&bytes);
    }
}

/// Every amount the database can hold is written as a decimal that is exactly the stored units
/// over ten thousand.
#[test]
fn everyStoredAmountIsWrittenExactly() {
    let mut draws = CsvDraws::new(5);
    let mut raws: Vec<i64> = vec![0, 1, -1, 9_999, 10_000, -10_001, i64::MAX, i64::MIN + 1, 1_000_000_000_000 * 10_000];
    for _ in 0..3_000 {
        let shift = draws.int(0, 62);
        raws.push((draws.next() as i64) >> shift);
    }
    for raw in raws {
        let text = csv_value::amount(AmountE4::new(raw));
        assert!(!text.contains('e') && !text.contains('E') && !text.contains(','), "{raw} → {text}");
        let value = decimal_math::foundation_decimal(&text).unwrap();
        assert_eq!(value * Decimal::from(10_000), Decimal::from(raw), "{raw} → {text}");
        assert!(text == "0" || !text.ends_with('.') && !(text.contains('.') && text.ends_with('0')));
    }
}

/// An instant is written to the second in UTC and read back as that second: its fraction of a
/// second dropped, before 1970 as after.
#[test]
fn everyInstantReadsBackToItsSecond() {
    let mut draws = CsvDraws::new(6);
    let mut instants: Vec<i64> = vec![0, -250, 999, 1_789_000_000_500, -2_208_988_800_000, 253_402_300_799_000];
    for _ in 0..3_000 {
        let seconds = draws.int(-2_000_000_000, 4_000_000_000);
        let millis = draws.int(0, 999);
        instants.push(seconds * 1000 + millis);
    }
    for millis in instants {
        let text = csv_value::instant(Instant::from_millis(millis));
        let back = csv_value::read_instant(&text).unwrap_or_else(|| panic!("{millis} → {text}"));
        assert_eq!(back.millis, millis.div_euclid(1000) * 1000, "{millis} → {text}");
    }
}

/// A breakdown of a reconciliation is one JSON text that reads back line for line.
#[test]
fn aBreakdownReadsBackLineForLine() {
    let mut draws = CsvDraws::new(7);
    for round in 0..500 {
        let count = draws.int(1, 4);
        let lines: Vec<ReconciliationAmount> = (0..count)
            .map(|_| {
                let currency = CurrencyCode::new(draws.pick(&["RUB", "USD", "KZT", "JPY"]));
                let amount = AmountE4::new((draws.next() as i64) >> 8);
                let rate = if draws.chance(1, 4) {
                    None
                } else {
                    decimal_math::foundation_decimal(draws.pick(&["81.4321", "0.000123456789", "15", "56.2349", "1e3"]))
                };
                ReconciliationAmount {
                    currency,
                    amount_e4: amount,
                    rub_per_unit: rate,
                    rub_e4: AmountE4::new((draws.next() as i64) >> 8),
                }
            })
            .collect();
        let text = reconciliation_breakdown::json(&lines);
        assert_eq!(reconciliation_breakdown::amounts(text.as_deref()), lines, "round {round}");
        assert_eq!(reconciliation_breakdown::json(&reconciliation_breakdown::amounts(text.as_deref())), text);
    }
}
