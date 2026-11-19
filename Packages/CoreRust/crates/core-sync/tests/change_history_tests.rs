//! Port of CoreSyncTests/ChangeHistoryTests.swift. Synthetic data only.
#![allow(non_snake_case)]

use core_sync::*;

fn at(s: i64) -> SyncInstant {
    SyncInstant::new(&format!("2026-11-01T12:{:02}:{:02}Z", s / 60, s % 60)).unwrap()
}

#[allow(clippy::too_many_arguments)]
fn line_on(
    seq: i64,
    table: &str,
    uuid: &str,
    op: SyncOp,
    time: i64,
    device: &str,
    name: &str,
    fields: Fields,
) -> ChangeRecord {
    ChangeRecord {
        seq,
        key: RecordKey::new(table, uuid),
        op,
        at: at(time),
        device_id: device.to_string(),
        device_name: name.to_string(),
        fields,
    }
}

fn line(seq: i64, table: &str, uuid: &str, op: SyncOp, time: i64, fields: Fields) -> ChangeRecord {
    line_on(seq, table, uuid, op, time, "mac", "MacBook", fields)
}

fn op_fields(description: &str, deleted: bool) -> Fields {
    let mut f = fields([
        ("description", SyncValue::string(description)),
        ("updated_at", SyncValue::String(format!("t{description}"))),
    ]);
    f.insert(
        Text::from("deleted_at"),
        if deleted { SyncValue::string("2026-11-01T12:00:00Z") } else { SyncValue::Null },
    );
    f
}

fn op(description: &str) -> Fields {
    op_fields(description, false)
}

fn part_of(amount: i64, owner: &str, category: &str) -> Fields {
    fields([
        ("transaction_id", SyncValue::string(owner)),
        ("amount_e4", SyncValue::Int(amount)),
        ("category_id", SyncValue::string(category)),
    ])
}

fn part(amount: i64) -> Fields {
    part_of(amount, "op", "food")
}

#[test]
fn aNewOperationIsOneEventWithoutFieldNoise() {
    let records = [
        line(1, "transaction_parts", "p1", SyncOp::Created, 1, part(2_500_000)),
        line(2, "transactions", "op", SyncOp::Created, 1, op("coffee")),
    ];
    let events = ChangeHistory::events("op", &records);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, HistoryEventKind::Created);
    assert!(events[0].changes.is_empty());
    assert_eq!(events[0].device_name, "MacBook");
}

#[test]
fn anEditOnAnotherDeviceNamesTheDeviceAndTheFields() {
    let records = [
        line(1, "transactions", "op", SyncOp::Created, 1, op("coffee")),
        line(2, "transaction_parts", "p1", SyncOp::Created, 1, part(2_500_000)),
        line_on(3, "transactions", "op", SyncOp::Updated, 30, "phone", "iPhone", op("latte")),
        line_on(4, "transaction_parts", "p1", SyncOp::Updated, 30, "phone", "iPhone", part(3_000_000)),
    ];
    let events = ChangeHistory::events("op", &records);
    assert_eq!(
        events.iter().map(|e| e.kind).collect::<Vec<_>>(),
        vec![HistoryEventKind::Edited, HistoryEventKind::Created]
    );
    let edit = &events[0];
    assert_eq!(edit.device_id, "phone");
    assert_eq!(edit.device_name, "iPhone");
    assert!(edit.changes.contains(&FieldChange {
        scope: FieldChangeScope::Operation,
        field: "description".into(),
        change: Change::Value { before: SyncValue::string("coffee"), after: SyncValue::string("latte") },
    }));
    assert!(edit.changes.contains(&FieldChange {
        scope: FieldChangeScope::Part("p1".into()),
        field: "amount_e4".into(),
        change: Change::Value { before: SyncValue::Int(2_500_000), after: SyncValue::Int(3_000_000) },
    }));
    // `updated_at` changes with every write and is never shown.
    assert!(!edit.changes.iter().any(|c| c.field == "updated_at"));
}

#[test]
fn aSplitShowsTheNewPartAndTheRemovedOne() {
    let records = [
        line(1, "transactions", "op", SyncOp::Created, 1, op("shop")),
        line(2, "transaction_parts", "p1", SyncOp::Created, 1, part(3_000_000)),
        line(3, "transaction_parts", "p1", SyncOp::Deleted, 9, Fields::new()),
        line(4, "transaction_parts", "p2", SyncOp::Created, 9, part(2_000_000)),
        line(5, "transaction_parts", "p3", SyncOp::Created, 9, part_of(1_000_000, "op", "home")),
    ];
    let events = ChangeHistory::events("op", &records);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind, HistoryEventKind::Edited);
    assert_eq!(
        events[0].changes.iter().map(|c| c.change.clone()).collect::<Vec<_>>(),
        vec![Change::PartRemoved, Change::PartAdded, Change::PartAdded]
    );
}

#[test]
fn deleteAndRestoreAreTheirOwnKinds() {
    let records = [
        line(1, "transactions", "op", SyncOp::Created, 1, op("coffee")),
        line(2, "transactions", "op", SyncOp::Deleted, 5, op_fields("coffee", true)),
        line_on(3, "transactions", "op", SyncOp::Updated, 9, "phone", "iPhone", op("tea")),
    ];
    let events = ChangeHistory::events("op", &records);
    assert_eq!(
        events.iter().map(|e| e.kind).collect::<Vec<_>>(),
        vec![HistoryEventKind::Restored, HistoryEventKind::Deleted, HistoryEventKind::Created]
    );
    assert_eq!(events[0].device_name, "iPhone");
    assert_eq!(events[0].changes.iter().map(|c| c.field.as_str()).collect::<Vec<_>>(), vec!["description"]);
}

#[test]
fn linesOfOtherRowsAreIgnored() {
    let records = [
        line(1, "transactions", "op", SyncOp::Created, 1, op("coffee")),
        line(2, "transactions", "other", SyncOp::Updated, 5, op("x")),
        line(3, "transaction_parts", "q", SyncOp::Updated, 5, part_of(1, "other", "food")),
        line(4, "categories", "op", SyncOp::Updated, 5, fields([("name", SyncValue::string("op"))])),
    ];
    assert_eq!(ChangeHistory::events("op", &records).len(), 1);
}

#[test]
fn whatTheNextLineSays() {
    let last = line(1, "transactions", "op", SyncOp::Created, 1, op("coffee"));
    assert_eq!(ChangeHistory::op(Some(&op("coffee")), None), Some(SyncOp::Created));
    assert_eq!(ChangeHistory::op(Some(&op("coffee")), Some(&last)), None);
    assert_eq!(ChangeHistory::op(Some(&op("tea")), Some(&last)), Some(SyncOp::Updated));
    assert_eq!(ChangeHistory::op(Some(&op_fields("coffee", true)), Some(&last)), Some(SyncOp::Deleted));
    assert_eq!(ChangeHistory::op(None, Some(&last)), Some(SyncOp::Deleted));
    assert_eq!(ChangeHistory::op(None, None), None);
    let gone = line(2, "transactions", "op", SyncOp::Deleted, 2, Fields::new());
    assert_eq!(ChangeHistory::op(None, Some(&gone)), None);
    assert_eq!(ChangeHistory::op(Some(&op("coffee")), Some(&gone)), Some(SyncOp::Updated));
}

#[test]
fn theExchangeMemoryBecomesJournalLinesWithDeviceNames() {
    let mut s = SyncState::new();
    let f1 = JournalFile::new(
        "mac",
        "MacBook",
        0,
        vec![SyncEntry::new("transactions", "op", SyncOp::Created, op("coffee"), at(1))],
    );
    let mut edit = SyncEntry::new("transactions", "op", SyncOp::Updated, op("tea"), at(4));
    edit.base = Some(VersionStamp::new(at(1), "mac"));
    let f2 = JournalFile::new("phone", "iPhone", 0, vec![edit]);
    for f in [&f2, &f1] {
        s.ingest(f, &f.name(), &JournalCoder::encode(f, &IdentityCodec).unwrap()).unwrap();
    }
    assert_eq!(s.device_name("phone").as_deref(), Some("iPhone"));
    assert_eq!(s.device_name("tablet"), None);
    let records = ChangeHistory::records(&s);
    assert_eq!(records.iter().map(|r| r.seq).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(records.iter().map(|r| r.device_name.as_str()).collect::<Vec<_>>(), vec!["MacBook", "iPhone"]);
    let events = ChangeHistory::events("op", &records);
    assert_eq!(
        events.iter().map(|e| e.kind).collect::<Vec<_>>(),
        vec![HistoryEventKind::Edited, HistoryEventKind::Created]
    );
}

#[test]
fn aStateSavedBeforeDeviceNamesStillLoads() {
    // The body of `sync_state` as builds before names were kept wrote it.
    let old = r#"{"files":{},"versions":[]}"#;
    let s = SyncState::decoded(old.as_bytes()).unwrap();
    assert_eq!(s.device_name("mac"), None);
    assert!(s.applied_file_names().is_empty());
}

#[test]
fn theNewestFileOfADeviceNamesIt() {
    let mut s = SyncState::new();
    for (sequence, name) in [(1, "New name"), (0, "Old name")] {
        let f = JournalFile::new(
            "mac",
            name,
            sequence,
            vec![SyncEntry::new(
                "transactions",
                &format!("op{sequence}"),
                SyncOp::Created,
                Fields::new(),
                at(sequence),
            )],
        );
        s.ingest(&f, &f.name(), &JournalCoder::encode(&f, &IdentityCodec).unwrap()).unwrap();
    }
    assert_eq!(s.device_name("mac").as_deref(), Some("New name"));
}
