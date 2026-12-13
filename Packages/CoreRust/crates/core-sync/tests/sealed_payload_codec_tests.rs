//! Port of CoreSyncTests/SealedPayloadCodecTests.swift. Synthetic data only.
#![allow(non_snake_case)]

mod common;

use common::{FakeCipher, fake_codec};
use core_sync::*;

fn key() -> Vec<u8> {
    (0..32u8).collect()
}

fn other_key() -> Vec<u8> {
    (0..32u8).map(|b| 255 - b).collect()
}

fn codec() -> SealedPayloadCodec {
    fake_codec(&key(), 7, true)
}

fn journal() -> JournalFile {
    JournalFile::new(
        "mac",
        "Mac",
        3,
        vec![SyncEntry::new(
            "transactions",
            "u1",
            SyncOp::Created,
            fields([("description", SyncValue::string("coffee")), ("amount_e4", SyncValue::Int(2_500_000))]),
            SyncInstant::new("2026-11-01T10:00:00Z").unwrap(),
        )],
    )
}

#[test]
fn sealedThenOpenedIsTheSameFile() {
    let file = journal();
    let sealed = JournalCoder::encode(&file, &codec()).unwrap();
    assert!(SealedPayloadCodec::is_sealed(&sealed));
    assert_eq!(&sealed[..8], b"OMMSEAL1");
    assert_eq!(&sealed[8..20], &[7u8; 12]);
    assert_eq!(JournalCoder::decode(&sealed, &codec()).unwrap(), file);
    // Nothing of the content shows through.
    assert!(!String::from_utf8_lossy(&sealed).contains("coffee"));
}

#[test]
fn aSnapshotOfAnySizeComesBackByteForByte() {
    for size in [0usize, 1, 15, 16, 17, 4096, 100_003] {
        let bytes: Vec<u8> = (0..size).map(|i| (i as u64).wrapping_mul(31).wrapping_add(5) as u8).collect();
        let sealed = codec().encode(&bytes).unwrap();
        assert_eq!(sealed.len(), size + 8 + 12 + 16);
        assert_eq!(codec().decode(&sealed).unwrap(), bytes);
    }
}

#[test]
fn aWrongKeyAndAChangedByteAreRefusedAlike() {
    let sealed = JournalCoder::encode(&journal(), &codec()).unwrap();
    assert_eq!(JournalCoder::decode(&sealed, &fake_codec(&other_key(), 7, true)), Err(SyncError::Codec));
    for index in [0, 8, 20, sealed.len() - 1] {
        let mut changed = sealed.clone();
        changed[index] ^= 0x01;
        assert!(JournalCoder::decode(&changed, &codec()).is_err());
    }
    for length in [0, 7, 8, 19, 20, 35] {
        assert!(JournalCoder::decode(&sealed[..length], &codec()).is_err());
    }
}

#[test]
fn aJournalOfBeforeSealingStillReads() {
    let plain = JournalCoder::encode(&journal(), &IdentityCodec).unwrap();
    assert!(!SealedPayloadCodec::is_sealed(&plain));
    assert_eq!(JournalCoder::decode(&plain, &codec()).unwrap(), journal());
    assert_eq!(JournalCoder::decode(&plain, &fake_codec(&key(), 7, false)), Err(SyncError::Codec));
    let error = codec().decode(b"garbage").unwrap_err();
    assert_eq!(SyncError::of(&error), Some(&SyncError::Codec));
}

#[test]
fn everyFileTakesItsOwnNonce() {
    let real = SealedPayloadCodec::new(Box::new(FakeCipher), &key(), true);
    let a = real.encode(b"same").unwrap();
    let b = real.encode(b"same").unwrap();
    assert_ne!(a, b);
    assert_eq!(real.decode(&a).unwrap(), b"same");
    assert_eq!(SealedPayloadCodec::random_nonce().len(), 12);
}

#[test]
fn aKeyOfTheWrongLengthSealsNothing() {
    let error = fake_codec(&[1u8; 16], 7, true).encode(b"x").unwrap_err();
    assert_eq!(SyncError::of(&error), Some(&SyncError::Codec));
}

#[test]
fn theExchangeRunsOnSealedFiles() {
    let folder = InMemoryFolder::new();
    let mac = JournalWriter::with_codec("mac", "Mac", Box::new(fake_codec(&key(), 1, true)));
    mac.write(&journal().entries, &folder).unwrap();
    let applier = InMemoryApplier::new();
    let report =
        SyncRun::with_codec("phone", Box::new(codec())).run(&folder, &applier, &InMemoryStateStore::new()).unwrap();
    assert_eq!(report.files_applied, 1);
    assert_eq!(applier.records().len(), 1);
    // A device with another key refuses the file and applies nothing.
    let stranger = InMemoryApplier::new();
    let refused = SyncRun::with_codec("tablet", Box::new(fake_codec(&other_key(), 7, true)))
        .run(&folder, &stranger, &InMemoryStateStore::new())
        .unwrap();
    assert_eq!(refused.files_refused.len(), 1);
    assert!(stranger.records().is_empty());
}

/// The real cipher of the Rust core under the format: a sealed journal opens with the same key
/// and is refused with another.
#[test]
fn theFormatSealsWithTheRealCipherToo() {
    let real = SealedPayloadCodec::new(Box::new(core_archive::Aes256GcmCipher), &key(), true);
    let sealed = JournalCoder::encode(&journal(), &real).unwrap();
    assert_eq!(JournalCoder::decode(&sealed, &real).unwrap(), journal());
    let stranger = SealedPayloadCodec::new(Box::new(core_archive::Aes256GcmCipher), &other_key(), true);
    assert_eq!(JournalCoder::decode(&sealed, &stranger), Err(SyncError::Codec));
}

// Port of NamedSealTests and PlainAfterSealedTests (SealedPayloadCodecTests.swift).

#[test]
fn aNamedSealOpensUnderItsOwnNameOnly() {
    let file = journal();
    for real in [false, true] {
        let codec =
            if real { SealedPayloadCodec::new(Box::new(core_archive::Aes256GcmCipher), &key(), true) } else { codec() };
        let sealed = JournalCoder::encode_named(&file, &codec).unwrap();
        assert_eq!(&sealed[..8], b"OMMSEAL2");
        assert_eq!(SealedPayloadCodec::envelope(&sealed), Some(2));
        assert_eq!(JournalCoder::decode_named(&sealed, &codec, &file.name()).unwrap(), file);
        assert_eq!(JournalCoder::decode(&sealed, &codec), Err(SyncError::Codec));
        for other in ["journal-mac-0000000004.json", "journal-phone-0000000003.json", ""] {
            assert_eq!(JournalCoder::decode_named(&sealed, &codec, other), Err(SyncError::Codec));
        }
        // The first envelope opens with any name or none.
        let old = JournalCoder::encode(&file, &codec).unwrap();
        assert_eq!(JournalCoder::decode_named(&old, &codec, "journal-x-0000000001.json").unwrap(), file);
        assert_eq!(JournalCoder::decode(&old, &codec).unwrap(), file);
    }
}

#[test]
fn aPlainFileAfterTheDeviceBeganSealingIsRefused() {
    let entry = |uuid: &str, second: i64| {
        SyncEntry::new(
            "transactions",
            uuid,
            SyncOp::Created,
            fields([("amount_e4", SyncValue::Int(10_000))]),
            SyncInstant::new(&format!("2026-11-01T10:00:{second:02}Z")).unwrap(),
        )
    };
    let folder = InMemoryFolder::new();
    let plain = |sequence: i64, uuid: &str| JournalFile::new("mac", "mac", sequence, vec![entry(uuid, sequence)]);
    for (file, seal) in [(plain(0, "old"), false), (plain(1, "sealed"), true), (plain(2, "planted"), false)] {
        let data = if seal {
            JournalCoder::encode(&file, &codec()).unwrap()
        } else {
            JournalCoder::encode(&file, &IdentityCodec).unwrap()
        };
        folder.plant(&file.name(), &data);
    }
    let applier = InMemoryApplier::new();
    let store = InMemoryStateStore::new();
    let report = SyncRun::with_codec("phone", Box::new(codec())).run(&folder, &applier, &store).unwrap();
    assert_eq!(report.files_applied, 2);
    assert_eq!(report.plain_refused(), 1);
    assert_eq!(report.files_refused.get("journal-mac-0000000002.json"), Some(&SyncError::PlainAfterSealed));
    let mut uuids: Vec<String> = applier.records().keys().map(|key| key.uuid.clone()).collect();
    uuids.sort();
    assert_eq!(uuids, vec!["old".to_string(), "sealed".to_string()]);
    // The stored memory keeps the rule, in the Swift core's form.
    let state = store.load().unwrap();
    assert!(state.refuses_plain("mac", 2));
    assert!(state.encoded().contains("\"sealedSince\":{\"mac\":1}"));
    assert_eq!(SyncState::decoded(state.encoded().as_bytes()), Some(state));
}

/// What a device says it opens counts only from a file that opened with the key: a planted
/// plain file saying `opensEnvelope: 2` must not switch this device to the second envelope.
#[test]
fn onlyASealedFileAnnouncesTheSecondEnvelope() {
    let announcing = |sequence: i64, uuid: &str| {
        let mut file = JournalFile::new(
            "phone",
            "phone",
            sequence,
            vec![SyncEntry::new(
                "transactions",
                uuid,
                SyncOp::Created,
                fields([("amount_e4", SyncValue::Int(10_000))]),
                SyncInstant::new(&format!("2026-11-01T10:00:{sequence:02}Z")).unwrap(),
            )],
        );
        file.opens_envelope = Some(2);
        file
    };
    let folder = InMemoryFolder::new();
    let store = InMemoryStateStore::new();
    let planted = announcing(0, "planted");
    folder.plant(&planted.name(), &JournalCoder::encode(&planted, &IdentityCodec).unwrap());
    let first = SyncRun::with_codec("mac", Box::new(codec())).run(&folder, &InMemoryApplier::new(), &store).unwrap();
    // The plain file is history the device may have written before sealing: it is taken, but
    // says nothing about what the device opens.
    assert_eq!(first.files_applied, 1);
    assert!(!store.load().unwrap().every_peer_opens(2, "mac"));
    assert!(store.load().unwrap().every_peer_opens(1, "mac"));
    let sealed = announcing(1, "sealed");
    folder.plant(&sealed.name(), &JournalCoder::encode(&sealed, &codec()).unwrap());
    SyncRun::with_codec("mac", Box::new(codec())).run(&folder, &InMemoryApplier::new(), &store).unwrap();
    assert!(store.load().unwrap().every_peer_opens(2, "mac"));
}
