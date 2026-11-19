//! Recording policy, read-only mode, the storage report and the rules of the privacy journal.
#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};

use core_archive::privacy::recording_policy::{self, Capture, Reason, Signals};
use core_archive::privacy::{
    PrivacyEvent, PrivacyEventKind, ReadOnlyAction, ReadOnlyMode, StorageFacts, StorageReport, StorageSection,
    StorageSize, StorageUnit, privacy_journal_rules, privacy_settings,
};
use core_kit::Instant;

// MARK: Recording policy

/// Nothing watches and nothing was pressed: amounts stay.
#[test]
fn idle() {
    let decision = recording_policy::decide(Signals::default());
    assert!(!decision.hide);
    assert_eq!(decision.reason, None);
}

/// A capture hides the amounts when the setting is on.
#[test]
fn captureHides() {
    for capture in
        [Capture::RECORDING, Capture::MIRRORING, Capture::SHARING, Capture::RECORDING.union(Capture::SHARING)]
    {
        let decision = recording_policy::decide(Signals { capture, auto_hide_on_capture: true, ..Signals::default() });
        assert!(decision.hide);
        assert_eq!(decision.reason, Some(Reason::Capture));
    }
}

/// A capture does nothing when the setting is off.
#[test]
fn captureIgnoredWhenOff() {
    let decision = recording_policy::decide(Signals {
        capture: Capture::RECORDING,
        auto_hide_on_capture: false,
        ..Signals::default()
    });
    assert!(!decision.hide);
}

/// The owner's own press always hides and is named first.
#[test]
fn manualWins() {
    let alone =
        recording_policy::decide(Signals { auto_hide_on_capture: false, manually_hidden: true, ..Signals::default() });
    assert!(alone.hide && alone.reason == Some(Reason::Manual));
    let both = recording_policy::decide(Signals {
        capture: Capture::RECORDING,
        auto_hide_on_capture: true,
        manually_hidden: true,
    });
    assert_eq!(both.reason, Some(Reason::Manual));
}

/// Reasons are tokens and the default is on.
#[test]
fn tokens() {
    assert!(Reason::ALL.iter().all(|r| r.raw_value().starts_with("privacy.hide.")));
    const { assert!(privacy_settings::AUTO_HIDE_ON_CAPTURE_DEFAULT) };
    assert_eq!(privacy_settings::AUTO_HIDE_ON_CAPTURE_KEY, "privacy.autoHideOnCapture");
}

// MARK: Read-only mode

/// Off allows every action.
#[test]
fn off() {
    let mode = ReadOnlyMode::default();
    for action in ReadOnlyAction::ALL {
        assert!(mode.allows(action));
    }
    assert!(mode.forbidden().is_empty());
}

/// On forbids writing, editing, deleting, undo, import, restore and moving data.
#[test]
fn on() {
    let mode = ReadOnlyMode::default().turned_on();
    for action in ReadOnlyAction::ALL {
        assert!(!mode.allows(action));
    }
    let forbidden: BTreeSet<&str> = mode.forbidden().iter().map(|a| a.raw_value()).collect();
    let expected: BTreeSet<&str> = ["write", "edit", "delete", "undo", "importData", "restore", "moveData"].into();
    assert_eq!(forbidden, expected);
}

/// Leaving needs a confirmation from Touch ID or the password of the Mac.
#[test]
fn leaving() {
    let on = ReadOnlyMode::new(true);
    assert!(on.leaving(false).is_on);
    assert!(!on.leaving(true).is_on);
    assert!(!ReadOnlyMode::default().leaving(false).is_on);
}

/// An unconfirmed attempt does not unlock any action.
#[test]
fn attemptDoesNotUnlock() {
    let after = ReadOnlyMode::new(true).leaving(false);
    for action in ReadOnlyAction::ALL {
        assert!(!after.allows(action));
    }
}

// MARK: Storage report

fn facts() -> StorageFacts {
    StorageFacts {
        table_rows: [("transactions", 1200), ("people", 4), ("places", 0), ("tags", 4)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        database_bytes: 12_345_678,
        attachment_count: 3,
        attachment_bytes: 4_500_000,
        backup_count: 20,
        backup_bytes: 250_000_000,
        journal_count: 2,
        journal_bytes: 900,
    }
}

/// Records add up and empty tables are left out.
#[test]
fn records() {
    let report = StorageReport::new(&facts());
    assert_eq!(report.total_records, 1208);
    assert_eq!(report.tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["transactions", "people", "tags"]);
    assert_eq!(report.line(StorageSection::Records).count, Some(1208));
    assert_eq!(report.line(StorageSection::Records).key(), "privacy.storage.records");
}

/// The lines come in the order of the sections with counts and sizes.
#[test]
fn lines() {
    let report = StorageReport::new(&facts());
    assert_eq!(report.lines.iter().map(|l| l.section).collect::<Vec<_>>(), StorageSection::ALL);
    assert_eq!(report.line(StorageSection::Attachments).count, Some(3));
    assert_eq!(report.line(StorageSection::Attachments).bytes, 4_500_000);
    assert_eq!(report.line(StorageSection::Backups).count, Some(20));
    assert_eq!(report.line(StorageSection::Journal).size.map(|s| s.unit), Some(StorageUnit::Bytes));
    assert_eq!(report.total_bytes, 12_345_678 + 4_500_000 + 250_000_000 + 900);
}

/// Sizes are decimal with one digit and a point.
#[test]
fn sizes() {
    assert_eq!(StorageSize::new(0).number(), "0");
    assert_eq!(StorageSize::new(999).number(), "999");
    assert_eq!(StorageSize::new(12_345_678).number(), "12.3");
    assert_eq!(StorageSize::new(12_345_678).unit, StorageUnit::Megabytes);
    assert_eq!(StorageSize::new(1_000).number(), "1.0");
    assert_eq!(StorageSize::new(2_560_000_000).unit, StorageUnit::Gigabytes);
    assert_eq!(StorageSize::new(-5).number(), "0");
}

/// Negative numbers are read as zero.
#[test]
fn negatives() {
    let report =
        StorageReport::new(&StorageFacts { database_bytes: -1, attachment_count: -2, ..StorageFacts::default() });
    assert_eq!(report.total_bytes, 0);
    assert_eq!(report.line(StorageSection::Attachments).count, Some(0));
}

/// Equal counts are ordered by name.
#[test]
fn order() {
    let rows: BTreeMap<String, i64> =
        [("b", 1), ("a", 1), ("c", 2)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let report = StorageReport::new(&StorageFacts { table_rows: rows, ..StorageFacts::default() });
    assert_eq!(report.tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["c", "a", "b"]);
}

// MARK: Privacy journal rules

const NOW: Instant = Instant::from_seconds(1_800_000_000);

fn event(days_ago: i64) -> PrivacyEvent {
    PrivacyEvent::new(NOW.adding_seconds(-days_ago * 86_400), PrivacyEventKind::Unlocked, None)
}

/// The term is 365 days by default and is kept inside 1…3650.
#[test]
fn term() {
    assert_eq!(privacy_journal_rules::days(None), 365);
    assert_eq!(privacy_journal_rules::days(Some(90)), 90);
    assert_eq!(privacy_journal_rules::days(Some(0)), 1);
    assert_eq!(privacy_journal_rules::days(Some(-4)), 1);
    assert_eq!(privacy_journal_rules::days(Some(100_000)), 3650);
    assert_eq!(privacy_settings::JOURNAL_DAYS_KEY, "privacy.journalDays");
}

/// Only lines older than the term are cut, the rest stays in order.
#[test]
fn retention() {
    let events = [event(400), event(366), event(365), event(1)];
    let kept = privacy_journal_rules::retained(&events, NOW, 365);
    assert_eq!(kept.iter().map(|e| e.id).collect::<Vec<_>>(), [events[2].id, events[3].id]);
    assert_eq!(privacy_journal_rules::expired_ids(&events, NOW, 365), [events[0].id, events[1].id]);
}

/// A shorter term cuts more.
#[test]
fn shorter() {
    let events = [event(40), event(10)];
    assert_eq!(privacy_journal_rules::retained(&events, NOW, 30).len(), 1);
    assert_eq!(privacy_journal_rules::retained(&events, NOW, 365).len(), 2);
}

/// A line holds a token and a counter, never a sum or a name.
#[test]
fn tokensOnly() {
    assert!(PrivacyEventKind::ALL.iter().all(|k| k.raw_value().starts_with("privacy.event.")));
    let line = PrivacyEvent::new(NOW, PrivacyEventKind::CopyExportedAnonymized, Some(1200));
    let object: serde_json::Map<String, serde_json::Value> =
        serde_json::from_value(serde_json::to_value(line).unwrap()).unwrap();
    let keys: BTreeSet<&str> = object.keys().map(String::as_str).collect();
    assert_eq!(keys, ["id", "at", "kind", "count"].into());
    assert_eq!(object["kind"], "privacy.event.copyExportedAnonymized");
}
