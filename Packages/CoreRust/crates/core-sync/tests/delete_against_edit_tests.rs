//! Port of CoreSyncTests/DeleteAgainstEditTests.swift. Synthetic data only.
#![allow(non_snake_case)]

mod common;

use common::SplitMix;
use core_sync::*;

fn at(s: i64) -> SyncInstant {
    SyncInstant::new(&format!("2026-11-01T09:{:02}:{:02}Z", s / 60, s % 60)).unwrap()
}

fn stamp(time: i64, device: &str) -> VersionStamp {
    VersionStamp::new(at(time), device)
}

fn entry(uuid: &str, op: SyncOp, fields: Fields, time: i64, table: &str, base: Option<VersionStamp>) -> SyncEntry {
    let mut e = SyncEntry::new(table, uuid, op, fields, at(time));
    e.base = base;
    e
}

fn op_entry(op: SyncOp, fields: Fields, time: i64, base: Option<VersionStamp>) -> SyncEntry {
    entry("op", op, fields, time, "transactions", base)
}

fn file(device: &str, sequence: i64, entries: Vec<SyncEntry>) -> JournalFile {
    JournalFile::new(device, &device.to_uppercase(), sequence, entries)
}

fn state(files: &[JournalFile]) -> SyncState {
    let mut s = SyncState::new();
    for f in files {
        s.ingest(f, &f.name(), &JournalCoder::encode(f, &IdentityCodec).unwrap()).unwrap();
    }
    s
}

fn description(text: &str) -> Fields {
    fields([("description", SyncValue::string(text))])
}

fn deleted() -> Fields {
    fields([("description", SyncValue::string("coffee")), ("deleted_at", SyncValue::string("2026-11-01T09:00:09Z"))])
}

fn key() -> RecordKey {
    RecordKey::new("transactions", "op")
}

fn created() -> JournalFile {
    file("mac", 0, vec![op_entry(SyncOp::Created, description("coffee"), 1, None)])
}

#[test]
fn aDeleteMadeAfterTheEditStandsOnBothDevices() {
    let edit = file("mac", 1, vec![op_entry(SyncOp::Updated, description("tea"), 5, Some(stamp(1, "mac")))]);
    let delete = file("phone", 0, vec![op_entry(SyncOp::Deleted, deleted(), 9, Some(stamp(1, "mac")))]);
    let s = state(&[created(), edit, delete]);
    let record = s.resolve(&key()).unwrap();
    assert!(record.is_deleted());
    assert!(record.contested().is_empty());
    assert_eq!(record.disposition("mac"), SyncDisposition::ApplyWinner);
    assert_eq!(record.disposition("phone"), SyncDisposition::KeepLocal);
    assert!(s.open_conflicts("mac").is_empty());
    assert!(s.open_conflicts("phone").is_empty());
    assert!(s.conflicts().is_empty());
    // The edit is not lost: it stays a version of the row, for the history.
    assert_eq!(record.conflicts.iter().map(|c| c.stamp.clone()).collect::<Vec<_>>(), vec![stamp(5, "mac")]);
}

#[test]
fn anEditMadeAfterTheDeleteBringsTheOperationBack() {
    let delete = file("phone", 0, vec![op_entry(SyncOp::Deleted, deleted(), 5, Some(stamp(1, "mac")))]);
    let edit = file("mac", 1, vec![op_entry(SyncOp::Updated, description("tea"), 9, Some(stamp(1, "mac")))]);
    let s = state(&[created(), delete, edit]);
    let record = s.resolve(&key()).unwrap();
    assert!(!record.is_deleted());
    assert_eq!(record.field("description"), Some(&SyncValue::string("tea")));
    assert_eq!(record.disposition("phone"), SyncDisposition::ApplyWinner);
    assert_eq!(record.disposition("mac"), SyncDisposition::KeepLocal);
    assert!(s.open_conflicts("phone").is_empty());
    assert!(s.open_conflicts("mac").is_empty());
}

#[test]
fn twoEditsMadeApartStillWaitBesideAnEarlierDelete() {
    let delete = file("tablet", 0, vec![op_entry(SyncOp::Deleted, deleted(), 3, Some(stamp(1, "mac")))]);
    let mine = file("mac", 1, vec![op_entry(SyncOp::Updated, description("tea"), 6, Some(stamp(1, "mac")))]);
    let theirs = file("phone", 0, vec![op_entry(SyncOp::Updated, description("juice"), 8, Some(stamp(1, "mac")))]);
    let s = state(&[created(), delete, mine, theirs]);
    let record = s.resolve(&key()).unwrap();
    assert_eq!(record.contested().iter().map(|c| c.stamp.clone()).collect::<Vec<_>>(), vec![stamp(6, "mac")]);
    assert_eq!(record.disposition("mac"), SyncDisposition::Conflict);
    let conflict = s.open_conflicts("mac").into_iter().next().unwrap();
    assert_eq!(conflict.differing_fields, vec!["description".to_string()]);
    assert!(!conflict.differing_fields.contains(&"deleted".to_string()));
}

/// An operation is the row and its parts. Deleting it marks only the operation; an edit on
/// another device made later rewrites the operation and a part. The parts the delete never
/// touched stay, so the operation comes back whole.
#[test]
fn anOperationWithPartsComesBackWholeAfterALaterEdit() {
    let part1 = fields([
        ("transaction_id", SyncValue::string("op")),
        ("amount_e4", SyncValue::Int(2_000_000)),
        ("category_id", SyncValue::string("food")),
    ]);
    let part2 = fields([
        ("transaction_id", SyncValue::string("op")),
        ("amount_e4", SyncValue::Int(1_000_000)),
        ("category_id", SyncValue::string("home")),
    ]);
    let start = file(
        "mac",
        0,
        vec![
            op_entry(SyncOp::Created, description("shop"), 1, None),
            entry("p1", SyncOp::Created, part1, 1, "transaction_parts", None),
            entry("p2", SyncOp::Created, part2.clone(), 1, "transaction_parts", None),
        ],
    );
    let delete = file(
        "mac",
        1,
        vec![op_entry(
            SyncOp::Deleted,
            fields([("description", SyncValue::string("shop")), ("deleted_at", SyncValue::string("x"))]),
            4,
            Some(stamp(1, "mac")),
        )],
    );
    let mut edited = part2;
    edited.insert(Text::from("amount_e4"), SyncValue::Int(1_500_000));
    let edit = file(
        "phone",
        0,
        vec![
            op_entry(SyncOp::Updated, description("shop!"), 7, Some(stamp(1, "mac"))),
            entry("p2", SyncOp::Updated, edited, 7, "transaction_parts", Some(stamp(1, "mac"))),
        ],
    );
    let orders = [
        vec![start.clone(), delete.clone(), edit.clone()],
        vec![edit.clone(), delete.clone(), start.clone()],
        vec![delete, edit, start],
    ];
    for order in orders {
        let s = state(&order);
        let op = s.resolve(&key()).unwrap();
        assert!(!op.is_deleted());
        assert_eq!(op.field("description"), Some(&SyncValue::string("shop!")));
        let p1 = s.resolve(&RecordKey::new("transaction_parts", "p1")).unwrap();
        let p2 = s.resolve(&RecordKey::new("transaction_parts", "p2")).unwrap();
        assert!(!p1.is_deleted() && !p2.is_deleted());
        assert_eq!(p2.field("amount_e4"), Some(&SyncValue::Int(1_500_000)));
        assert!(s.open_conflicts("mac").is_empty());
        assert!(s.open_conflicts("phone").is_empty());
    }
}

/// Two devices, the same edits and deletes in any order of files: one and the same state,
/// and the same answer for every row on each device.
#[test]
fn anyOrderOfFilesGivesTheSameBooks() {
    let files = vec![
        created(),
        file("mac", 1, vec![op_entry(SyncOp::Updated, description("a"), 4, Some(stamp(1, "mac")))]),
        file("phone", 0, vec![op_entry(SyncOp::Deleted, deleted(), 6, Some(stamp(1, "mac")))]),
        file("phone", 1, vec![op_entry(SyncOp::Updated, description("b"), 11, Some(stamp(6, "phone")))]),
        file("mac", 2, vec![op_entry(SyncOp::Deleted, deleted(), 9, Some(stamp(4, "mac")))]),
    ];
    let reference = state(&files);
    let expected = reference.resolve(&key()).unwrap();
    let mut rng = SplitMix { s: 0x5EED };
    for _ in 0..30 {
        let mut order = files.clone();
        rng.shuffle(&mut order);
        let s = state(&order);
        assert_eq!(s, reference);
        assert_eq!(s.resolve(&key()).as_ref(), Some(&expected));
        assert_eq!(s.resolve(&key()).unwrap().disposition("mac"), expected.disposition("mac"));
    }
    // The phone's edit at 11 came after both deletes: the operation lives.
    assert!(!expected.is_deleted());
    assert_eq!(expected.field("description"), Some(&SyncValue::string("b")));
}

// MARK: - Computed rows

fn difference(amount: i64) -> Fields {
    fields([("external_id", SyncValue::string("reconcile:r1:b1")), ("amount_e4", SyncValue::Int(amount))])
}

fn diff_key() -> RecordKey {
    RecordKey::new("transactions", "diff")
}

fn diff_entry(op: SyncOp, amount: i64, time: i64, base: Option<VersionStamp>) -> SyncEntry {
    entry("diff", op, difference(amount), time, "transactions", base)
}

#[test]
fn theRoleOfARowFollowsItsExternalKey() {
    assert_eq!(SyncRowRole::of("transactions", &difference(1)), SyncRowRole::Computed);
    assert_eq!(
        SyncRowRole::of("transactions", &fields([("external_id", SyncValue::string("npd:2026-10"))])),
        SyncRowRole::Computed
    );
    assert_eq!(
        SyncRowRole::of("transactions", &fields([("external_id", SyncValue::string("sched:x:2026-10-01"))])),
        SyncRowRole::Owner
    );
    assert_eq!(SyncRowRole::of("transactions", &fields([("description", SyncValue::string("x"))])), SyncRowRole::Owner);
    assert_eq!(SyncRowRole::of("categories", &difference(1)), SyncRowRole::Owner);
}

#[test]
fn aDifferenceComputedDifferentlyOfflineWaitsForTheOwner() {
    let base = stamp(1, "mac");
    let s = state(&[
        file("mac", 0, vec![diff_entry(SyncOp::Created, -50_000, 1, None)]),
        file("mac", 1, vec![diff_entry(SyncOp::Updated, -80_000, 5, Some(base.clone()))]),
        file("phone", 0, vec![diff_entry(SyncOp::Updated, -60_000, 7, Some(base))]),
    ]);
    let conflict = s.open_conflicts("mac").into_iter().next().unwrap();
    assert_eq!(conflict.key, diff_key());
    assert_eq!(conflict.differing_fields, vec!["amount_e4".to_string()]);
    assert_eq!(SyncRowRole::of(&diff_key().table, &conflict.theirs.fields), SyncRowRole::Computed);
    // Out of the sums: neither device takes the other's figure until the owner chooses.
    assert_eq!(s.resolve(&diff_key()).unwrap().disposition("mac"), SyncDisposition::Conflict);
    assert_eq!(s.resolve(&diff_key()).unwrap().disposition("phone"), SyncDisposition::Conflict);
}

#[test]
fn aDifferenceComputedTheSameHasNoDifferingField() {
    let base = stamp(1, "mac");
    let s = state(&[
        file("mac", 0, vec![diff_entry(SyncOp::Created, -50_000, 1, None)]),
        file("mac", 1, vec![diff_entry(SyncOp::Updated, -80_000, 5, Some(base.clone()))]),
        file("phone", 0, vec![diff_entry(SyncOp::Updated, -80_000, 7, Some(base))]),
    ]);
    // The exchange answers such a pair itself (the device with the smaller id settles it).
    let conflict = s.open_conflicts("mac").into_iter().next().unwrap();
    assert!(conflict.differing_fields.is_empty());
}
