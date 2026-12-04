//! Port of CoreSyncTests/CoreSyncTests.swift. Synthetic data only.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_sync::*;

// MARK: - Journal format

#[test]
fn roundTripKeepsEverything() {
    let (f, name, data) =
        file("dev-a", 3, vec![entry_full("u1", SyncOp::Created, "кофе", 5, None, "transactions", -12_345_678)]);
    let back = JournalCoder::decode(&data, &IdentityCodec).unwrap();
    assert_eq!(back, f);
    assert_eq!(name, "journal-dev-a-0000000003.json");
    assert_eq!(SyncFormat::parse_file_name(&name), Some(("dev-a".to_string(), 3)));
    assert!(String::from_utf8(data).unwrap().ends_with('}'));
}

#[test]
fn namesThatAreNotJournalsAreIgnored() {
    for n in [
        ".writing-journal-a-0000000001.json",
        "journal-a-1.json",
        "notes.txt",
        "journal--0000000001.json",
        "journal-a-000000000x.json",
    ] {
        assert_eq!(SyncFormat::parse_file_name(n), None, "{n}");
    }
}

#[test]
fn newerFormatVersionIsARefusalNotACrash() {
    let json = r#"{"formatVersion":99,"somethingNew":[1,2,3]}"#;
    assert_eq!(
        JournalCoder::decode(json.as_bytes(), &IdentityCodec),
        Err(SyncError::UnsupportedFormatVersion { found: 99, supported: 1 })
    );
}

#[test]
fn damagedContentIsMalformed() {
    let cases = [
        "",
        "not json",
        "{}",
        r#"{"formatVersion":0}"#,
        r#"{"formatVersion":1,"deviceId":"a","deviceName":"n","sequence":0,"entries":[{"table":"t","uuid":"u","op":"created","fields":{"a":1.5},"updatedAt":"2026-10-21T10:00:00Z"}]}"#,
        r#"{"formatVersion":1,"deviceId":"a","deviceName":"n","sequence":0,"entries":[{"table":"t","uuid":"u","op":"created","fields":{},"updatedAt":"yesterday"}]}"#,
        r#"{"formatVersion":1,"deviceId":"a b","deviceName":"n","sequence":0,"entries":[]}"#,
        r#"{"formatVersion":1,"deviceId":"a","deviceName":"n","sequence":0,"entries":[{"table":"T!","uuid":"u","op":"created","fields":{},"updatedAt":"2026-10-21T10:00:00Z"}]}"#,
    ];
    for c in cases {
        assert_eq!(JournalCoder::decode(c.as_bytes(), &IdentityCodec), Err(SyncError::Malformed), "{c}");
    }
}

#[test]
fn instantsAreFixedWidthUTC() {
    assert!(SyncInstant::new("2026-10-21T10:00:00Z").is_some());
    assert!(SyncInstant::new("2026-10-21T10:00:00+03:00").is_none());
    assert!(SyncInstant::new("2026-10-21 10:00:00Z").is_none());
    assert!(at(59) < at(60));
}

#[test]
fn codecIsTheExtensionPoint() {
    struct Reverse;
    impl PayloadCodec for Reverse {
        fn encode(&self, d: &[u8]) -> Result<Vec<u8>, SeamError> {
            Ok(d.iter().rev().copied().collect())
        }
        fn decode(&self, d: &[u8]) -> Result<Vec<u8>, SeamError> {
            Ok(d.iter().rev().copied().collect())
        }
    }
    let f = JournalFile::new("a", "n", 0, vec![entry("u", SyncOp::Created, "x", 1)]);
    let stored = JournalCoder::encode(&f, &Reverse).unwrap();
    assert_eq!(JournalCoder::decode(&stored, &Reverse).unwrap(), f);
    assert_eq!(JournalCoder::decode(&stored, &IdentityCodec), Err(SyncError::Malformed));
}

// MARK: - Torn files

#[test]
fn everyProperPrefixIsRefused() {
    let (_, _, data) =
        file("dev-a", 0, vec![entry("u1", SyncOp::Created, "a", 1), entry("u2", SyncOp::Deleted, "b", 2)]);
    for cut in 0..data.len() {
        assert!(JournalCoder::decode(&data[..cut], &IdentityCodec).is_err(), "cut {cut}");
    }
    assert!(JournalCoder::decode(&data, &IdentityCodec).is_ok());
}

#[test]
fn aTornFileIsNeverAppliedNorRemembered() {
    let (f, name, data) = file("dev-a", 0, vec![entry("u1", SyncOp::Created, "a", 1)]);
    let folder = InMemoryFolder::new();
    let applier = InMemoryApplier::new();
    let store = InMemoryStateStore::new();
    let run = SyncRun::new("dev-me");
    for cut in 0..data.len() {
        folder.plant(&name, &data[..cut]);
        let report = run.run(&folder, &applier, &store).unwrap();
        assert_eq!(report.files_applied, 0);
        assert!(report.files_refused.contains_key(&name));
        assert!(applier.records().is_empty());
        assert!(store.load().unwrap().applied_file_names().is_empty());
    }
    // The writer finishes: the next run picks the file up.
    folder.plant(&name, &data);
    let report = run.run(&folder, &applier, &store).unwrap();
    assert_eq!(report.files_applied, 1);
    assert!(applier.records().contains_key(&f.entries[0].key()));
}

#[test]
fn theWriterKeepsAHalfFileUnderATemporaryName() {
    struct CrashingFolder {
        inner: InMemoryFolder,
    }
    impl JournalFolder for CrashingFolder {
        fn list_names(&self) -> Result<Vec<String>, SeamError> {
            self.inner.list_names()
        }
        fn read(&self, name: &str) -> Result<Vec<u8>, SeamError> {
            self.inner.read(name)
        }
        fn put(&self, temporary_name: &str, data: &[u8]) -> Result<(), SeamError> {
            self.inner.put(temporary_name, &data[..data.len() / 2])
        }
        fn rename(&self, _: &str, _: &str) -> Result<(), SeamError> {
            Err(Box::new(SyncError::Malformed))
        }
    }
    let folder = CrashingFolder { inner: InMemoryFolder::new() };
    let writer = JournalWriter::new("dev-a", "A");
    let error = writer.write(&[entry("u", SyncOp::Created, "x", 1)], &folder).unwrap_err();
    assert_eq!(sync_error(error), SyncError::Malformed);
    let applier = InMemoryApplier::new();
    let report = SyncRun::new("me").run(&folder, &applier, &InMemoryStateStore::new()).unwrap();
    assert!(report.files_applied == 0 && report.files_refused.is_empty());
    assert!(applier.records().is_empty());
}

// MARK: - Idempotence

#[test]
fn applyingTwiceIsApplyingOnce() {
    let files = vec![
        file("dev-a", 0, vec![entry("u1", SyncOp::Created, "a", 1)]),
        file("dev-b", 0, vec![entry_on("u1", SyncOp::Updated, "b", 2, stamp(1, "dev-a"))]),
    ];
    let once = state(&files).unwrap();
    let mut twice = once.clone();
    for (f, n, d) in &files {
        let changed = twice.ingest(f, n, d).unwrap();
        assert!(changed.is_empty());
    }
    assert_eq!(twice, once);
}

#[test]
fn theSameNameWithOtherBytesIsRefused() {
    let (f, n, d) = file("dev-a", 0, vec![entry("u1", SyncOp::Created, "a", 1)]);
    let mut s = SyncState::new();
    s.ingest(&f, &n, &d).unwrap();
    let mut longer = d.clone();
    longer.push(b' ');
    assert_eq!(s.ingest(&f, &n, &longer), Err(SyncError::FileChanged { name: n.clone() }));
}

#[test]
fn aFileWhoseNameLiesIsRefused() {
    let (f, _, d) = file("dev-a", 0, vec![entry("u1", SyncOp::Created, "a", 1)]);
    let mut s = SyncState::new();
    assert_eq!(s.ingest(&f, "journal-dev-b-0000000000.json", &d), Err(SyncError::NameMismatch));
    assert!(s.applied_file_names().is_empty());
}

fn small_set() -> Vec<NamedFile> {
    vec![
        file("dev-a", 0, vec![entry("u1", SyncOp::Created, "a1", 1), entry("u2", SyncOp::Created, "a2", 2)]),
        file("dev-a", 1, vec![entry_on("u1", SyncOp::Updated, "a3", 5, stamp(1, "dev-a"))]),
        file("dev-b", 0, vec![entry_on("u1", SyncOp::Updated, "b1", 4, stamp(1, "dev-a"))]),
        file("dev-b", 1, vec![entry_on("u2", SyncOp::Deleted, "b2", 6, stamp(2, "dev-a"))]),
        file("dev-c", 0, vec![entry_full("u3", SyncOp::Created, "c", 3, None, "places", 1_000_000)]),
    ]
}

#[test]
fn everyPermutationOfASmallSetGivesTheSameState() {
    let files = small_set();
    let reference = state(&files).unwrap();
    let mut count = 0;
    for order in permutations(&files) {
        let s = state(&order).unwrap();
        assert_eq!(s, reference);
        assert_eq!(s.all_records(), reference.all_records());
        count += 1;
    }
    assert_eq!(count, 120);
}

#[test]
fn randomOrdersOfALargeSetGiveTheSameState() {
    let mut rng = SplitMix { s: 42 };
    let mut files: Vec<NamedFile> = Vec::new();
    for device in ["dev-a", "dev-b", "dev-c"] {
        for seq in 0..20 {
            let mut entries = Vec::new();
            for _ in 0..5 {
                let row = format!("u{}", rng.next() % 12);
                let op = [SyncOp::Created, SyncOp::Updated, SyncOp::Deleted][(rng.next() % 3) as usize];
                let t = (rng.next() % 3000) as i64;
                let base = if rng.next().is_multiple_of(2) {
                    Some(stamp((rng.next() % 3000) as i64, if device == "dev-a" { "dev-b" } else { "dev-a" }))
                } else {
                    None
                };
                let note = format!("n{}", rng.next() % 100);
                entries.push(entry_full(&row, op, &note, t, base, "transactions", 1_000_000));
            }
            files.push(file(device, seq, entries));
        }
    }
    let reference = state(&files).unwrap();
    for _ in 0..40 {
        let mut order = files.clone();
        rng.shuffle(&mut order);
        let s = state(&order).unwrap();
        assert_eq!(s, reference);
    }
}

#[test]
fn deleteBeforeCreateDoesNotLoseTheRecord() {
    let create = file("dev-a", 0, vec![entry("u1", SyncOp::Created, "x", 1)]);
    let delete = file("dev-b", 0, vec![entry_on("u1", SyncOp::Deleted, "x", 9, stamp(1, "dev-a"))]);
    for order in [vec![create.clone(), delete.clone()], vec![delete.clone(), create.clone()]] {
        let s = state(&order).unwrap();
        let r = s.resolve(&RecordKey::new("transactions", "u1")).unwrap();
        assert!(r.is_deleted()); // kept as a tombstone row, not forgotten
        assert!(r.conflicts.is_empty());
    }
    // A delete that is older than a later update loses to it: the row lives.
    let late = file("dev-a", 1, vec![entry_on("u1", SyncOp::Updated, "back", 20, stamp(9, "dev-b"))]);
    let s = state(&[late, delete, create]).unwrap();
    assert!(!s.resolve(&RecordKey::new("transactions", "u1")).unwrap().is_deleted());
}

// MARK: - Conflicts

fn key() -> RecordKey {
    RecordKey::new("transactions", "u1")
}

#[test]
fn aFollowingEditIsNotAConflict() {
    let s = state(&[
        file("dev-a", 0, vec![entry("u1", SyncOp::Created, "1", 1)]),
        file("dev-b", 0, vec![entry_on("u1", SyncOp::Updated, "2", 2, stamp(1, "dev-a"))]),
        file("dev-a", 1, vec![entry_on("u1", SyncOp::Updated, "3", 3, stamp(2, "dev-b"))]),
    ])
    .unwrap();
    let r = s.resolve(&key()).unwrap();
    assert_eq!(r.field("note"), Some(&note("3")));
    assert!(r.conflicts.is_empty());
    assert!(s.conflicts().is_empty());
}

#[test]
fn apartEditsKeepTheLoserInTheConflictList() {
    let s = state(&[
        file("dev-a", 0, vec![entry("u1", SyncOp::Created, "0", 1)]),
        file("dev-a", 1, vec![entry_on("u1", SyncOp::Updated, "mac", 5, stamp(1, "dev-a"))]),
        file("dev-b", 0, vec![entry_on("u1", SyncOp::Updated, "phone", 8, stamp(1, "dev-a"))]),
    ])
    .unwrap();
    let r = s.resolve(&key()).unwrap();
    assert_eq!(r.field("note"), Some(&note("phone")));
    assert_eq!(r.conflicts.len(), 1);
    assert_eq!(r.conflicts[0].field("note"), Some(&note("mac")));
    assert_eq!(r.conflicts[0].stamp.device_id, "dev-a");
}

#[test]
fn equalStampsAreBrokenByDeviceId() {
    let files = vec![
        file("dev-a", 0, vec![entry("u1", SyncOp::Created, "from a", 7)]),
        file("dev-b", 0, vec![entry("u1", SyncOp::Created, "from b", 7)]),
    ];
    for order in permutations(&files) {
        let r = state(&order).unwrap().resolve(&key()).unwrap();
        assert_eq!(r.winner.stamp.device_id, "dev-b");
        assert_eq!(r.conflicts.iter().map(|c| c.stamp.device_id.as_str()).collect::<Vec<_>>(), vec!["dev-a"]);
    }
}

#[test]
fn aSlowClockLosesButIsNotLost() {
    // The phone's clock is ten minutes behind: its real later edit carries an earlier stamp.
    let s = state(&[
        file("dev-a", 0, vec![entry("u1", SyncOp::Created, "start", 600)]),
        file("dev-b", 0, vec![entry_on("u1", SyncOp::Updated, "later but stamped early", 30, stamp(600, "dev-a"))]),
    ])
    .unwrap();
    let r = s.resolve(&key()).unwrap();
    assert_eq!(r.winner.stamp.device_id, "dev-a");
    assert_eq!(r.conflicts.len(), 1);
    assert_eq!(r.conflicts[0].field("note"), Some(&note("later but stamped early")));
}

#[test]
fn theLoserOfAnEarlierRoundStaysVisibleThroughLaterEdits() {
    // b's edit was overruled by a, then a edited again on top of its own: b's is still unseen.
    let s = state(&[
        file(
            "dev-a",
            0,
            vec![entry("u1", SyncOp::Created, "0", 1), entry_on("u1", SyncOp::Updated, "a2", 6, stamp(1, "dev-a"))],
        ),
        file("dev-b", 0, vec![entry_on("u1", SyncOp::Updated, "b", 4, stamp(1, "dev-a"))]),
        file("dev-a", 1, vec![entry_on("u1", SyncOp::Updated, "a3", 9, stamp(6, "dev-a"))]),
    ])
    .unwrap();
    let r = s.resolve(&key()).unwrap();
    assert_eq!(r.field("note"), Some(&note("a3")));
    assert_eq!(r.conflicts.iter().map(|c| c.field("note").cloned()).collect::<Vec<_>>(), vec![Some(note("b"))]);
}

// MARK: - Runs

const MINE: &str = "dev-me";

#[test]
fn writerNumbersFilesAndHidesTemporaryOnes() {
    let folder = InMemoryFolder::new();
    let writer = JournalWriter::new(MINE, "Mac");
    assert_eq!(writer.write(&[], &folder).unwrap(), None);
    assert_eq!(
        writer.write(&[entry("u", SyncOp::Created, "x", 1)], &folder).unwrap().as_deref(),
        Some("journal-dev-me-0000000000.json")
    );
    assert_eq!(
        writer.write(&[entry("u", SyncOp::Updated, "y", 2)], &folder).unwrap().as_deref(),
        Some("journal-dev-me-0000000001.json")
    );
    folder.plant(".writing-journal-dev-me-0000000002.json", b"{");
    assert_eq!(
        writer.write(&[entry("u", SyncOp::Updated, "z", 3)], &folder).unwrap().as_deref(),
        Some("journal-dev-me-0000000002.json")
    );
    // The stray temporary file did not count as sequence 2's predecessor and was replaced.
    assert!(folder.list_names().unwrap().iter().all(|n| !n.starts_with(".writing-")));
}

#[test]
fn offersOwnAndForeignWinnersToTheApplierAndDoesNotRepeatThem() {
    let folder = InMemoryFolder::new();
    JournalWriter::new("dev-phone", "Phone")
        .write(&[entry("u1", SyncOp::Created, "p", 1), entry("u2", SyncOp::Created, "q", 2)], &folder)
        .unwrap();
    JournalWriter::new(MINE, "Mac")
        .write(&[entry_on("u2", SyncOp::Updated, "m", 9, stamp(2, "dev-phone"))], &folder)
        .unwrap();
    let applier = InMemoryApplier::new();
    let store = InMemoryStateStore::new();
    let report = SyncRun::new(MINE).run(&folder, &applier, &store).unwrap();
    assert!(report.files_applied == 2 && report.records_changed == 2);
    let records = applier.records();
    assert_eq!(records.keys().map(|k| k.uuid.as_str()).collect::<Vec<_>>(), vec!["u1", "u2"]);
    let own = records.get(&RecordKey::new("transactions", "u2")).unwrap();
    assert_eq!(own.winner.stamp, stamp(9, MINE));
    assert_eq!(own.field("note"), Some(&note("m")));
    // A second run does nothing.
    let again = SyncRun::new(MINE).run(&folder, &applier, &store).unwrap();
    assert!(again.files_applied == 0 && again.files_already_applied == 2 && again.records_changed == 0);
}

#[test]
fn aFailingApplierMarksNothingAndTheRetryDoesTheWork() {
    let folder = InMemoryFolder::new();
    JournalWriter::new("dev-phone", "P").write(&[entry("u1", SyncOp::Created, "p", 1)], &folder).unwrap();
    let applier = InMemoryApplier::new();
    let store = InMemoryStateStore::new();
    applier.fail_next(1);
    let error = SyncRun::new(MINE).run(&folder, &applier, &store).unwrap_err();
    assert!(SyncError::of(&error).is_some());
    assert!(store.load().unwrap().applied_file_names().is_empty());
    let report = SyncRun::new(MINE).run(&folder, &applier, &store).unwrap();
    assert!(report.files_applied == 1 && applier.records().len() == 1);
}

#[test]
fn aNewerFileIsReportedAndTheRestStillApplies() {
    let folder = InMemoryFolder::new();
    JournalWriter::new("dev-phone", "P").write(&[entry("u1", SyncOp::Created, "p", 1)], &folder).unwrap();
    folder.plant("journal-dev-new-0000000000.json", br#"{"formatVersion":2}"#);
    let report = SyncRun::new(MINE).run(&folder, &InMemoryApplier::new(), &InMemoryStateStore::new()).unwrap();
    assert_eq!(report.files_applied, 1);
    assert_eq!(
        report.files_refused.get("journal-dev-new-0000000000.json"),
        Some(&SyncError::UnsupportedFormatVersion { found: 2, supported: 1 })
    );
}

#[test]
fn theOrderOfArrivalAcrossRunsDoesNotMatter() {
    // Run 1 sees only the delete, run 2 the create: the row ends the same as with both at once.
    let both = InMemoryFolder::new();
    let split = InMemoryFolder::new();
    let (_, cn, cd) = file("dev-a", 0, vec![entry("u1", SyncOp::Created, "x", 1)]);
    let (_, dn, dd) = file("dev-b", 0, vec![entry_on("u1", SyncOp::Deleted, "x", 5, stamp(1, "dev-a"))]);
    both.plant(&cn, &cd);
    both.plant(&dn, &dd);
    split.plant(&dn, &dd);
    let a1 = InMemoryApplier::new();
    let a2 = InMemoryApplier::new();
    let s2 = InMemoryStateStore::new();
    let run = SyncRun::new(MINE);
    run.run(&both, &a1, &InMemoryStateStore::new()).unwrap();
    run.run(&split, &a2, &s2).unwrap();
    split.plant(&cn, &cd);
    run.run(&split, &a2, &s2).unwrap();
    assert_eq!(a1.records(), a2.records());
    assert_eq!(a2.records().values().next().map(ResolvedRecord::is_deleted), Some(true));
}

#[test]
fn theReportCarriesCountsOnly() {
    let r = SyncReport { files_applied: 2, ..SyncReport::default() };
    assert_eq!(
        r.log_pairs().iter().map(|p| p.0).collect::<Vec<_>>(),
        vec!["files", "skipped", "refused", "records", "conflicts"]
    );
}
