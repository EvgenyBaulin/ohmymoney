//! The name of a file is the digest of its content; retention: the week, the trash and the
//! files nothing names; files with several rows are kept once; the attachments in a transfer
//! archive.
#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};

use core_archive::archive_opener::{self, OpenedArchive};
use core_archive::attachments::attachment_retention::{self, Action, Availability};
use core_archive::attachments::{attachment_archive, attachment_hash, attachment_references};
use core_archive::{ArchiveBuilder, Metadata, archive_paths};
use core_kit::model::{
    AttachedFile, AttachmentKind, AttachmentOwnerKind, AttachmentSettings, Transaction, TransactionKind,
};
use core_kit::{AmountE4, CalendarContext, DateOnly, Instant, Uuid};

const DAY: i64 = 86_400;
const T0: Instant = Instant::from_seconds(1_800_000_000);

/// A row of an attachment; days are given in tenths, so 6.9 days is 69.
struct Row {
    kind: AttachmentKind,
    hash: String,
    added_tenths_ago: i64,
    trashed_days_ago: Option<i64>,
    keep_forever: bool,
    size: i64,
}

impl Default for Row {
    fn default() -> Self {
        Row {
            kind: AttachmentKind::Receipt,
            hash: "a".repeat(64),
            added_tenths_ago: 0,
            trashed_days_ago: None,
            keep_forever: false,
            size: 10,
        }
    }
}

fn attachment(row: Row) -> AttachedFile {
    AttachedFile {
        owner_kind: AttachmentOwnerKind::Transaction,
        owner_id: Uuid::new_v4(),
        content_hash: row.hash,
        file_name: "x.jpg".into(),
        byte_size: row.size,
        kind: row.kind,
        added_at: T0.adding_seconds(-row.added_tenths_ago * DAY / 10),
        trashed_at: row.trashed_days_ago.map(|days| T0.adding_seconds(-days * DAY)),
        keep_forever: row.keep_forever,
        ..AttachedFile::default()
    }
}

fn days_ago(days: i64) -> AttachedFile {
    attachment(Row { added_tenths_ago: days * 10, ..Row::default() })
}

fn keeping(keep_receipts_forever: bool) -> AttachmentSettings {
    AttachmentSettings { keep_receipts_forever, ..AttachmentSettings::default() }
}

fn purchase(id: Uuid, warranty_until: Option<DateOnly>, return_until: Option<DateOnly>) -> Transaction {
    Transaction {
        id,
        kind: TransactionKind::Expense,
        occurred_at: T0,
        amount_e4: AmountE4::whole(10),
        amount_rub_e4: AmountE4::whole(10),
        warranty_until,
        return_until,
        ..Transaction::default()
    }
}

fn actions(
    rows: &[AttachedFile],
    settings: &AttachmentSettings,
    now: Instant,
    transactions: &[Transaction],
) -> Vec<Action> {
    attachment_retention::actions(rows, settings, now, transactions, &CalendarContext::utc())
}

// MARK: The name of a file is the digest of its content

#[test]
fn hashesMatchTheKnownVectors() {
    assert_eq!(attachment_hash::hex_digest(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let mut stream = attachment_hash::Stream::new();
    stream.update(b"a");
    stream.update(b"bc");
    assert_eq!(stream.byte_count, 3);
    assert_eq!(stream.finalize(), attachment_hash::hex_digest(b"abc"));
}

#[test]
fn onlyAFullDigestNamesAFile() {
    let good = "ab".repeat(32);
    assert!(attachment_hash::is_valid(&good));
    assert!(attachment_hash::is_valid(&good.to_uppercase()));
    assert!(!attachment_hash::is_valid(&good[..63]));
    assert!(!attachment_hash::is_valid(&"g".repeat(64)));
    assert_eq!(attachment_hash::relative_path(&format!("../{good}")), None);
    assert_eq!(attachment_hash::relative_path(&good), Some(format!("ab/ab/{good}")));
    assert_eq!(attachment_hash::hash_for_relative_path(&format!("ab/ab/{good}")), Some(good.clone()));
    assert_eq!(attachment_hash::hash_for_relative_path(&format!("cd/ab/{good}")), None);
    assert_eq!(attachment_hash::hash_for_relative_path(&format!("../../{good}")), None);
}

// MARK: Retention

#[test]
fn receiptsAreKeptForeverByDefault() {
    assert!(actions(&[days_ago(400)], &AttachmentSettings::default(), T0, &[]).is_empty());
}

#[test]
fn aReceiptPhotoGoesToTheTrashAfterAWeekWhenNotKept() {
    let settings = keeping(false);
    let fresh = attachment(Row { added_tenths_ago: 69, ..Row::default() });
    let due = days_ago(7);
    let pinned = attachment(Row { added_tenths_ago: 1000, keep_forever: true, ..Row::default() });
    let warranty = attachment(Row { kind: AttachmentKind::Warranty, added_tenths_ago: 1000, ..Row::default() });
    let document = attachment(Row { kind: AttachmentKind::Document, added_tenths_ago: 1000, ..Row::default() });
    assert_eq!(
        actions(&[fresh, due.clone(), pinned, warranty, document], &settings, T0, &[]),
        [Action::MoveToTrash { id: due.id, at: T0 }]
    );
}

#[test]
fn theTrashIsEmptiedAfterTheDaysTheOwnerChose() {
    let settings = AttachmentSettings { trash_days: 30, ..AttachmentSettings::default() };
    let waiting = attachment(Row { trashed_days_ago: Some(29), ..Row::default() });
    let expired = attachment(Row { trashed_days_ago: Some(30), ..Row::default() });
    let pinned_but_trashed = attachment(Row { trashed_days_ago: Some(31), keep_forever: true, ..Row::default() });
    assert_eq!(
        actions(&[waiting.clone(), expired.clone(), pinned_but_trashed.clone()], &settings, T0, &[]),
        [Action::Delete { id: expired.id }, Action::Delete { id: pinned_but_trashed.id }]
    );
    assert_eq!(attachment_retention::days_left_in_trash(&waiting, &settings, T0), Some(1));
    assert_eq!(attachment_retention::days_left_in_trash(&expired, &settings, T0), Some(0));
    assert_eq!(attachment_retention::days_left_in_trash(&attachment(Row::default()), &settings, T0), None);
}

#[test]
fn aLateRunStartsTheClockOfTheTrashNow() {
    // Three months off: the photo goes to the trash today, it is not deleted without being shown.
    let old = days_ago(90);
    assert_eq!(
        actions(std::slice::from_ref(&old), &keeping(false), T0, &[]),
        [Action::MoveToTrash { id: old.id, at: T0 }]
    );
}

#[test]
fn aReceiptStaysThroughTheLastDayOfWarrantyOrReturn() {
    for use_warranty in [false, true] {
        let settings = keeping(false);
        let receipt = days_ago(100);
        let calendar = CalendarContext::utc();
        let today = calendar.day_of(T0);
        let bought = purchase(
            receipt.owner_id,
            if use_warranty { Some(today) } else { None },
            if use_warranty { None } else { Some(today) },
        );
        let end = calendar.end_of_day(today);
        assert!(actions(std::slice::from_ref(&receipt), &settings, end, std::slice::from_ref(&bought)).is_empty());
        let tomorrow = calendar.start_of_day(calendar.adding_days(1, today));
        assert_eq!(
            actions(std::slice::from_ref(&receipt), &settings, tomorrow, &[bought]),
            [Action::MoveToTrash { id: receipt.id, at: tomorrow }]
        );
    }
}

#[test]
fn theLaterTermProtectsOnlyTheReceiptsOfThatPurchase() {
    let settings = keeping(false);
    let receipt = days_ago(100);
    let other_receipt = days_ago(100);
    let mut asset_receipt = receipt.clone();
    asset_receipt.id = Uuid::new_v4();
    asset_receipt.owner_kind = AttachmentOwnerKind::Asset;
    let calendar = CalendarContext::utc();
    let today = calendar.day_of(T0);
    let mut bought =
        purchase(receipt.owner_id, Some(calendar.adding_days(-1, today)), Some(calendar.adding_days(1, today)));
    assert_eq!(
        actions(&[receipt.clone(), other_receipt.clone(), asset_receipt.clone()], &settings, T0, &[bought.clone()]),
        [Action::MoveToTrash { id: other_receipt.id, at: T0 }, Action::MoveToTrash { id: asset_receipt.id, at: T0 }]
    );
    bought.warranty_until = Some(calendar.adding_days(2, today));
    bought.return_until = Some(calendar.adding_days(-1, today));
    assert!(actions(&[receipt], &settings, T0, &[bought]).is_empty());
}

#[test]
fn aWarrantyDoesNotOverrideTheOwnersExplicitTrashAction() {
    let receipt = attachment(Row { added_tenths_ago: 1000, trashed_days_ago: Some(31), ..Row::default() });
    let calendar = CalendarContext::utc();
    let bought = purchase(receipt.owner_id, Some(calendar.adding_days(100, calendar.day_of(T0))), None);
    assert_eq!(
        actions(std::slice::from_ref(&receipt), &keeping(false), T0, &[bought]),
        [Action::Delete { id: receipt.id }]
    );
}

#[test]
fn anExpiredTermDoesNotShortenTheWeekOfANewReceipt() {
    let receipt = days_ago(6);
    let calendar = CalendarContext::utc();
    let bought = purchase(receipt.owner_id, Some(calendar.adding_days(-1, calendar.day_of(T0))), None);
    assert!(actions(&[receipt], &keeping(false), T0, &[bought]).is_empty());
}

#[test]
fn aRestoredOldCopyIsNotDamage() {
    let normal = attachment(Row::default());
    let pinned = attachment(Row { keep_forever: true, ..Row::default() });
    assert_eq!(attachment_retention::availability(&normal, true), Availability::Present);
    assert_eq!(attachment_retention::availability(&normal, false), Availability::RemovedByRule);
    assert_eq!(attachment_retention::availability(&pinned, false), Availability::Missing);
}

#[test]
fn settingsReadTheirDefaultsFromNothing() {
    let settings = AttachmentSettings::from_stored_values(&BTreeMap::new());
    assert!(settings.keep_receipts_forever);
    assert_eq!(settings.trash_days, 30);
    assert!(settings.mirror);
    assert!(settings.with_attachments_in_archive);
    let off = AttachmentSettings::from_stored_values(
        &AttachmentSettings {
            keep_receipts_forever: false,
            trash_days: 5,
            mirror: false,
            with_attachments_in_archive: false,
        }
        .stored_values(),
    );
    assert!(!off.keep_receipts_forever && off.trash_days == 5 && !off.mirror);
    assert!(!off.with_attachments_in_archive);
    let garbled: BTreeMap<String, String> = [("attachments.trashDays".to_string(), "abc".to_string())].into();
    assert_eq!(AttachmentSettings::from_stored_values(&garbled).trash_days, 30);
}

// MARK: Files with several rows are kept once

#[test]
fn aFileGoesOnlyWithItsLastRow() {
    let shared = "1".repeat(64);
    let alone = "2".repeat(64);
    let a = attachment(Row { hash: shared.clone(), ..Row::default() });
    let b = attachment(Row { hash: shared.clone(), ..Row::default() });
    let c = attachment(Row { hash: alone.clone(), ..Row::default() });
    let all = [a.clone(), b.clone(), c.clone()];
    assert_eq!(attachment_references::counts(&all), [(shared.clone(), 2), (alone.clone(), 1)].into());
    assert!(attachment_references::files_freed(&[a.id].into(), &all).is_empty());
    assert_eq!(attachment_references::files_freed(&[a.id, b.id].into(), &all), [shared].into());
    assert_eq!(attachment_references::files_freed(&[c.id].into(), &all), [alone].into());
}

#[test]
fn orphansAndAbsencesAreTheTwoSidesOfTheSame() {
    let named = "3".repeat(64);
    let stray = "4".repeat(64);
    let lost = "5".repeat(64);
    let rows = [
        attachment(Row { hash: named.clone(), ..Row::default() }),
        attachment(Row { hash: lost.clone(), ..Row::default() }),
    ];
    let stored: BTreeSet<String> = [named, stray.clone()].into();
    assert_eq!(attachment_references::orphan_files(&stored, &rows), [stray].into());
    assert_eq!(attachment_references::absent_files(&stored, &rows), [lost].into());
}

// MARK: The attachments in a transfer archive

#[test]
fn pathsRoundTripAndRefuseAnythingElse() {
    let hash = "ef".repeat(32);
    let path = attachment_archive::path_for_hash(&hash);
    assert_eq!(path, Some(format!("attachments/ef/ef/{hash}")));
    assert_eq!(path.and_then(|p| attachment_archive::hash_for_path(&p)), Some(hash.clone()));
    assert_eq!(attachment_archive::hash_for_path("data/csv/x.csv"), None);
    assert_eq!(attachment_archive::hash_for_path(&format!("attachments/../{hash}")), None);
}

#[test]
fn theSizeIsKnownBeforeAnythingIsRead() {
    let a = attachment(Row { hash: "a".repeat(64), added_tenths_ago: 30, size: 600, ..Row::default() });
    let same = attachment(Row { hash: "a".repeat(64), added_tenths_ago: 20, size: 600, ..Row::default() });
    let b = attachment(Row { hash: "b".repeat(64), added_tenths_ago: 10, size: 500, ..Row::default() });
    let big = attachment(Row { hash: "c".repeat(64), added_tenths_ago: 0, size: 5_000, ..Row::default() });
    let plan = attachment_archive::plan(&[a.clone(), same, b.clone(), big.clone()], 0, 0, 2_000, 10);
    // Newest first; the one that does not fit is named, the rest go in; equal content is one entry.
    assert_eq!(plan.included.iter().map(|e| e.hash.clone()).collect::<Vec<_>>(), [b.content_hash, a.content_hash]);
    assert_eq!(plan.skipped.iter().map(|e| e.hash.clone()).collect::<Vec<_>>(), [big.content_hash]);
    assert_eq!(plan.included_bytes(), 1_100);
    assert_eq!(plan.skipped_bytes(), 5_000);
    assert!(!plan.is_complete());
}

#[test]
fn theNumberOfEntriesIsLimitedToo() {
    let rows: Vec<AttachedFile> = (0..5)
        .map(|index| {
            attachment(Row { hash: index.to_string().repeat(64), added_tenths_ago: index * 10, ..Row::default() })
        })
        .collect();
    let plan = attachment_archive::plan(&rows, 0, 3, u32::MAX as i64, 5);
    assert!(plan.included.len() == 2 && plan.skipped.len() == 3);
}

#[test]
fn anArchiveWithFilesOpensAndOneWithoutDoesToo() {
    let content = b"receipt".to_vec();
    let hash = attachment_hash::hex_digest(&content);
    let archive = |with_files: bool| -> OpenedArchive {
        let mut builder = ArchiveBuilder::new(Metadata {
            app_version: "2.4.0".into(),
            schema_version: 17,
            created_at: DateOnly::new(2026, 10, 29),
            platform: "macOS".into(),
            row_counts: BTreeMap::new(),
        });
        builder.add(archive_paths::DATABASE, b"db".to_vec()).unwrap();
        if with_files {
            builder.add(&attachment_archive::path_for_hash(&hash).unwrap(), content.clone()).unwrap();
        }
        archive_opener::open(&builder.build().unwrap(), 18).unwrap()
    };
    let with = archive(true);
    assert_eq!(with.manifest.format_version, 1);
    assert_eq!(with.attachment_hashes(), std::slice::from_ref(&hash));
    assert_eq!(with.attachment(&hash), Some(&content));
    assert_eq!(with.database(), Some(&b"db".to_vec()));
    let without = archive(false);
    assert!(without.attachment_hashes().is_empty());
    assert_eq!(without.manifest.format_version, with.manifest.format_version);
}
