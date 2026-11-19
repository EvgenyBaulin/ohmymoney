//! The export of attachments and the warranty columns of schema 17.
#![allow(non_snake_case)]

mod common;

use common::{last, round_trip};
use core_csv::export_tables::{self, ALL};
use core_kit::model::*;
use core_kit::{AmountE4, DateOnly, Instant, Uuid};

#[test]
fn anAttachmentIsOneRowWithoutItsBytes() {
    let owner = Uuid::new_v4();
    let file = AttachedFile {
        owner_kind: AttachmentOwnerKind::Debt,
        owner_id: owner,
        content_hash: "ab".repeat(32),
        file_name: "договор, «№1».pdf".into(),
        byte_size: 7_000_000_000,
        media_type: Some("application/pdf".into()),
        kind: AttachmentKind::Document,
        added_at: Instant::from_seconds(1_800_000_000),
        keep_forever: true,
        note: Some("оригинал в сейфе".into()),
        ..AttachedFile::default()
    };
    let row = round_trip(export_tables::ATTACHMENTS, export_tables::row(&file));
    assert_eq!(row["id"], file.id.uuid_string());
    assert_eq!(row["owner_kind"], "debt");
    assert_eq!(row["owner_id"], owner.uuid_string());
    assert_eq!(row["content_hash"], "ab".repeat(32));
    assert_eq!(row["file_name"], "договор, «№1».pdf");
    assert_eq!(row["byte_size"], "7000000000");
    assert_eq!(row["media_type"], "application/pdf");
    assert_eq!(row["kind"], "document");
    assert_eq!(row["trashed_at"], "");
    assert_eq!(row["keep_forever"], "true");
    assert_eq!(row["note"], "оригинал в сейфе");
    assert!(!row.contains_key("bytes") && !row.contains_key("data"));
}

#[test]
fn theWarrantyOfAnOperationGoesLastAndEmptyForNone() {
    let plain = Transaction {
        kind: TransactionKind::Expense,
        occurred_at: Instant::from_seconds(1_800_000_000),
        amount_e4: AmountE4::whole(100),
        ..Transaction::default()
    };
    let none = round_trip(export_tables::TRANSACTIONS, export_tables::row(&plain));
    assert!(none["warranty_until"].is_empty() && none["warranty_where"].is_empty());
    assert_eq!(none["return_until"], "");
    let bought = Transaction {
        warranty_until: Some(DateOnly::new(2028, 10, 29)),
        warranty_where: Some("папка «Техника», верхний ящик".into()),
        return_until: Some(DateOnly::new(2026, 11, 12)),
        ..plain
    };
    let row = round_trip(export_tables::TRANSACTIONS, export_tables::row(&bought));
    assert_eq!(row["warranty_until"], "2028-10-29");
    assert_eq!(row["warranty_where"], "папка «Техника», верхний ящик");
    assert_eq!(row["return_until"], "2026-11-12");
    let columns = export_tables::TRANSACTIONS.columns;
    assert_eq!(last(&columns[..columns.len() - 11], 3), ["warranty_until", "warranty_where", "return_until"]);
}

#[test]
fn theAnswersOfTheWeeksAreNotExported() {
    assert!(!ALL.iter().any(|t| t.file_name == "week_answers.csv"));
}
