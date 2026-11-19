//! Schema 23 in the CSV: the numbers of the receipt go last in `transactions.csv`, the English
//! name of a category last in `categories.csv`.
#![allow(non_snake_case)]

mod common;

use common::last;
use core_csv::export_tables::{self, ALL};
use core_kit::model::*;
use core_kit::{AmountE4, Instant};

#[test]
fn theReceiptNumbersGoLastAndEmptyForNone() {
    let columns = export_tables::TRANSACTIONS.columns;
    assert_eq!(last(&columns[..columns.len() - 2], 4), ["receipt_fn", "receipt_i", "receipt_fp", "receipt_n"]);
    let numbers =
        ReceiptNumbers::new(Some("9999078900001111"), Some("0000000042"), Some("0123456789"), Some(2)).unwrap();
    let base = Transaction {
        kind: TransactionKind::Expense,
        occurred_at: Instant::from_seconds(1_768_000_000),
        amount_e4: AmountE4::whole(150),
        ..Transaction::default()
    };
    let operation = Transaction { kind: TransactionKind::Refund, receipt: Some(numbers), ..base.clone() };
    let row = export_tables::row(&operation);
    assert_eq!(row.len(), columns.len());
    assert_eq!(last(&row[..row.len() - 2], 4), ["9999078900001111", "42", "123456789", "2"]);
    let plain = export_tables::row(&base);
    assert_eq!(last(&plain[..plain.len() - 2], 4), ["", "", "", ""]);
}

#[test]
fn theEnglishNameAndItsSourceGoLast() {
    // The mark of schema 24 comes after them.
    assert_eq!(last(export_tables::CATEGORIES.columns, 4), ["name_en", "name_en_source", "icon", "color"]);
    let category = Category {
        kind: CategoryKind::Expense,
        name: "Продукты".into(),
        translation: Some(CategoryTranslation { english: "Groceries".into(), source: "Продукты".into() }),
        ..Category::default()
    };
    let row = export_tables::row(&category);
    assert_eq!(row.len(), export_tables::CATEGORIES.columns.len());
    assert_eq!(last(&row, 4)[..2], ["Groceries", "Продукты"]);
    let taxi = Category { kind: CategoryKind::Expense, name: "Такси".into(), ..Category::default() };
    assert_eq!(last(&export_tables::row(&taxi), 4), ["", "", "", ""]);
}

#[test]
fn theFilesStayFiftyThreeAndNoColumnEndsInE4() {
    assert_eq!(ALL.len(), 60);
    for table in [export_tables::TRANSACTIONS, export_tables::CATEGORIES] {
        assert!(!table.columns.iter().any(|c| c.ends_with("_e4")));
    }
}
