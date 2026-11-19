//! Port of CoreSyncTests/CoreSyncConflictTests.swift. Synthetic data only.
#![allow(non_snake_case)]

mod common;

use common::note;
use core_kit::Instant;
use core_sync::*;

const DAY: &str = "2026-10-22";

fn at(s: i64) -> SyncInstant {
    common::at_on(DAY, s)
}

fn stamp(time: i64, device: &str) -> VersionStamp {
    common::stamp_on(DAY, time, device)
}

fn entry(
    note_text: &str,
    time: i64,
    op: SyncOp,
    base: Option<VersionStamp>,
    resolves: Option<Vec<VersionStamp>>,
) -> SyncEntry {
    let mut e = SyncEntry::new("transactions", "u1", op, fields([("note", note(note_text))]), at(time));
    e.base = base;
    e.resolves = resolves;
    e
}

fn edit(note_text: &str, time: i64) -> SyncEntry {
    entry(note_text, time, SyncOp::Updated, None, None)
}

fn edit_on(note_text: &str, time: i64, base: VersionStamp) -> SyncEntry {
    entry(note_text, time, SyncOp::Updated, Some(base), None)
}

fn ingest(state: &mut SyncState, device: &str, sequence: i64, e: SyncEntry) {
    let file = JournalFile::new(device, device, sequence, vec![e]);
    let bytes = JournalCoder::encode(&file, &IdentityCodec).unwrap();
    state.ingest(&file, &file.name(), &bytes).unwrap();
}

fn key() -> RecordKey {
    RecordKey::new("transactions", "u1")
}

#[test]
fn aVersionBuiltOnMineIsTheNextVersionNotAConflict() {
    let mut s = SyncState::new();
    ingest(&mut s, "mac", 0, edit("coffee", 1));
    ingest(&mut s, "phone", 0, edit_on("tea", 2, stamp(1, "mac")));
    let r = s.resolve(&key()).unwrap();
    assert_eq!(r.disposition("mac"), SyncDisposition::ApplyWinner);
    assert!(s.open_conflicts("mac").is_empty());
}

#[test]
fn twoVersionsMadeApartAreAConflictOnBothDevices() {
    let mut s = SyncState::new();
    ingest(&mut s, "mac", 0, edit_on("coffee 250", 5, stamp(1, "x")));
    ingest(&mut s, "phone", 0, edit_on("coffee 300", 6, stamp(1, "x")));
    // The phone's version is the later, so core would pick it; for me it must wait.
    assert_eq!(s.resolve(&key()).unwrap().winner.stamp.device_id, "phone");
    assert_eq!(s.resolve(&key()).unwrap().disposition("mac"), SyncDisposition::Conflict);
    assert_eq!(s.resolve(&key()).unwrap().disposition("phone"), SyncDisposition::Conflict);
    let mine = s.open_conflicts("mac").into_iter().next().unwrap();
    assert_eq!(mine.mine.field("note"), Some(&note("coffee 250")));
    assert_eq!(mine.theirs.field("note"), Some(&note("coffee 300")));
    assert_eq!(mine.differing_fields, vec!["note".to_string()]);
    let theirs = s.open_conflicts("phone").into_iter().next().unwrap();
    assert_eq!(theirs.mine.field("note"), Some(&note("coffee 300")));
}

#[test]
fn onlyForeignVersionsNeverConflictForMe() {
    let mut s = SyncState::new();
    ingest(&mut s, "phone", 0, edit("a", 5));
    ingest(&mut s, "tablet", 0, edit("b", 6));
    assert_eq!(s.resolve(&key()).unwrap().disposition("mac"), SyncDisposition::ApplyWinner);
    assert_eq!(s.resolve(&key()).unwrap().disposition("phone"), SyncDisposition::Conflict);
}

#[test]
fn onlyMyVersionsMeanThereIsNothingToTake() {
    let mut s = SyncState::new();
    ingest(&mut s, "mac", 0, edit("a", 5));
    ingest(&mut s, "mac", 1, edit_on("b", 6, stamp(5, "mac")));
    assert_eq!(s.resolve(&key()).unwrap().disposition("mac"), SyncDisposition::KeepLocal);
}

#[test]
fn oneEditThatResolvesBothSettlesTheConflictOnEveryDevice() {
    let mut s = SyncState::new();
    ingest(&mut s, "mac", 0, edit_on("mine", 5, stamp(1, "x")));
    ingest(&mut s, "phone", 0, edit_on("theirs", 6, stamp(1, "x")));
    assert_eq!(s.open_conflicts("mac").len(), 1);
    // Mac chooses "keep mine": a new version on top of mine that settles the phone's.
    ingest(&mut s, "mac", 1, entry("mine", 9, SyncOp::Updated, Some(stamp(5, "mac")), Some(vec![stamp(6, "phone")])));
    assert!(s.open_conflicts("mac").is_empty());
    assert!(s.open_conflicts("phone").is_empty());
    assert_eq!(s.resolve(&key()).unwrap().winner.field("note"), Some(&note("mine")));
    assert!(s.resolve(&key()).unwrap().conflicts.is_empty());
    assert_eq!(s.resolve(&key()).unwrap().disposition("phone"), SyncDisposition::ApplyWinner);
}

#[test]
fn aSettlingEditWinsEvenWhenItsStampIsEarlierThanWhatItSettles() {
    let mut s = SyncState::new();
    ingest(&mut s, "mac", 0, edit_on("mine", 5, stamp(1, "x")));
    ingest(&mut s, "phone", 0, edit_on("theirs", 9, stamp(1, "x")));
    ingest(&mut s, "mac", 1, entry("mine", 7, SyncOp::Updated, Some(stamp(5, "mac")), Some(vec![stamp(9, "phone")])));
    let r = s.resolve(&key()).unwrap();
    assert_eq!(r.winner.stamp, stamp(7, "mac"));
    assert!(r.conflicts.is_empty());
    assert_eq!(r.disposition("phone"), SyncDisposition::ApplyWinner);
}

#[test]
fn theOrderOfFilesDoesNotChangeWhoseConflictItIs() {
    let files: Vec<(&str, i64, SyncEntry)> = vec![
        ("mac", 0, edit_on("mine", 5, stamp(1, "x"))),
        ("phone", 0, edit_on("theirs", 6, stamp(1, "x"))),
        ("mac", 1, entry("mine", 9, SyncOp::Updated, Some(stamp(5, "mac")), Some(vec![stamp(6, "phone")]))),
    ];
    let mut results = std::collections::BTreeSet::new();
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0], [2, 0, 1]] {
        let mut s = SyncState::new();
        for i in order {
            ingest(&mut s, files[i].0, files[i].1, files[i].2.clone());
        }
        results.insert(s.open_conflicts("mac").len().to_string());
    }
    assert_eq!(results.into_iter().collect::<Vec<_>>(), vec!["0".to_string()]);
}

/// A delete against an edit made apart is decided by time, not by the owner: the later
/// delete stands on both devices, and nothing waits in the list.
#[test]
fn aLaterDeleteAgainstAnEditIsNoConflict() {
    let mut s = SyncState::new();
    ingest(&mut s, "mac", 0, edit_on("kept", 5, stamp(1, "x")));
    ingest(&mut s, "phone", 0, entry("kept", 6, SyncOp::Deleted, Some(stamp(1, "x")), None));
    assert!(s.open_conflicts("mac").is_empty());
    assert!(s.open_conflicts("phone").is_empty());
    assert_eq!(s.resolve(&key()).unwrap().disposition("mac"), SyncDisposition::ApplyWinner);
    assert_eq!(s.resolve(&key()).unwrap().disposition("phone"), SyncDisposition::KeepLocal);
    assert!(s.resolve(&key()).unwrap().is_deleted());
}

#[test]
fn aFileWithoutResolvesStillReadsAndNilIsNotWritten() {
    let file = JournalFile::new("mac", "Mac", 0, vec![edit("a", 1)]);
    let data = JournalCoder::encode(&file, &IdentityCodec).unwrap();
    assert!(!String::from_utf8(data.clone()).unwrap().contains("resolves"));
    assert_eq!(JournalCoder::decode(&data, &IdentityCodec).unwrap().entries[0].resolves, None);
}

#[test]
fn resolvesRoundTrips() {
    let e = entry("a", 3, SyncOp::Updated, Some(stamp(1, "mac")), Some(vec![stamp(2, "phone")]));
    let file = JournalFile::new("mac", "Mac", 4, vec![e]);
    let data = JournalCoder::encode(&file, &IdentityCodec).unwrap();
    assert_eq!(JournalCoder::decode(&data, &IdentityCodec).unwrap(), file);
}

#[test]
fn aStateSavedBeforeResolvesExistedStillLoads() {
    let mut s = SyncState::new();
    ingest(&mut s, "mac", 0, edit("a", 1));
    let text = s.encoded();
    assert!(!text.contains("resolves"));
    assert_eq!(SyncState::decoded(text.as_bytes()), Some(s));
}

#[test]
fn aDateBecomesTheStoredText() {
    let instant = SyncInstant::from_date(Instant::from_seconds(1_790_000_000));
    assert!(SyncInstant::new(&instant.text).is_some());
    assert_eq!(instant.text, "2026-09-21T14:13:20Z");
}

#[test]
fn addingSecondsKeepsTheShapeAndOrder() {
    let a = at(59);
    let b = a.adding(1);
    assert_eq!(b.text, "2026-10-22T10:01:00Z");
    assert!(a < b);
    assert!(SyncInstant::new(&b.text).is_some());
}
