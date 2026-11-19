//! A transfer archive survives the round trip and refuses anything else.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeMap;

use common::{counts, metadata, sample_builder, sample_builder_with};
use core_archive::archive_manifest::{CURRENT_FORMAT_VERSION, Problem, Unreadable};
use core_archive::archive_opener::{self, count_csv_rows};
use core_archive::json::{self, JsonValue};
use core_archive::{
    ArchiveBuilder, ArchiveError, ArchiveManifest, ZipWriter, ZipWriterError, archive_paths, sha256, zip_reader,
};
use core_kit::{ArchiveProblem, CoreError, DateOnly};

const SUPPORTED: i64 = 7;

fn refused(reason: ArchiveProblem) -> ArchiveError {
    ArchiveError::Core(CoreError::InvalidArchive { reason })
}

fn unreadable(field: &str, problem: Problem) -> Unreadable {
    Unreadable { field: field.into(), problem }
}

#[test]
fn manifestKeysAreSortedAndStable() {
    let manifest = sample_builder().manifest();
    let text = String::from_utf8(manifest.encoded()).unwrap();
    let order = ["appVersion", "checksums", "createdAt", "formatVersion", "platform", "rowCounts", "schemaVersion"];
    let mut previous = 0;
    for key in order {
        let position = text.find(&format!("\"{key}\"")).unwrap();
        assert!(position >= previous);
        previous = position;
    }
    assert_eq!(manifest.encoded(), manifest.encoded());
    // Paths keep their slashes instead of turning into \/ escapes.
    assert!(text.contains("data/csv/transactions.csv"));
}

#[test]
fn manifestDecodesWhatItEncoded() {
    let manifest = sample_builder().manifest();
    assert_eq!(ArchiveManifest::decode(&manifest.encoded()).unwrap(), manifest);
    assert_eq!(manifest.format_version, CURRENT_FORMAT_VERSION);
    assert_eq!(manifest.created_at, DateOnly::new(2026, 9, 18));
    assert_eq!(manifest.platform, "macOS");
    assert_eq!(manifest.row_counts, counts(&[("transactions", 2), ("people", 1)]));
}

#[test]
fn builtArchiveHasTheLayoutTheFormatPrescribes() {
    let container = sample_builder().build().unwrap();
    let entries = zip_reader::entries(&container).unwrap();
    assert_eq!(entries[0].path, archive_paths::MANIFEST);
    let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        paths,
        ["manifest.json", "data/csv/people.csv", "data/csv/transactions.csv", "data/database.sqlite", "settings.json"]
    );
}

#[test]
fn buildingTwiceProducesTheSameBytes() {
    assert_eq!(sample_builder().build().unwrap(), sample_builder().build().unwrap());
}

#[test]
fn openingReturnsEveryFileUnchanged() {
    let builder = sample_builder();
    let archive = archive_opener::open(&builder.build().unwrap(), SUPPORTED).unwrap();
    assert_eq!(archive.manifest, builder.manifest());
    assert_eq!(archive.files.len(), 4);
    assert!(!archive.files.contains_key(archive_paths::MANIFEST));
    assert_eq!(archive.database(), Some(&vec![0x53, 0x51, 0x4C, 0x69, 0x74, 0x65]));
    assert_eq!(archive.settings(), Some(&b"{\"language\":\"ru\"}".to_vec()));
    assert_eq!(archive.csv_tables(), ["people", "transactions"]);
    assert_eq!(
        archive.csv("transactions"),
        Some(&b"id,date,amount\n1,2026-09-17,250.0000\n2,2026-09-18,-120.0000\n".to_vec())
    );
}

#[test]
fn everyChecksumInTheManifestIsTheSha256OfItsFile() {
    let archive = archive_opener::open(&sample_builder().build().unwrap(), SUPPORTED).unwrap();
    assert_eq!(archive.manifest.checksums.len(), archive.files.len());
    for (path, data) in &archive.files {
        assert_eq!(archive.manifest.checksums.get(path), Some(&sha256::hex_digest(data)));
    }
}

#[test]
fn theManifestCannotBeSuppliedByHand() {
    let mut builder = sample_builder();
    assert_eq!(
        builder.add_text(archive_paths::MANIFEST, "{}"),
        Err(ZipWriterError::InvalidPath(archive_paths::MANIFEST.into()))
    );
}

#[test]
fn aChangedFileBreaksTheManifestChecksum() {
    // The entry is rewritten with a correct CRC-32, so only the digest in the manifest can
    // notice: this is the check that survives an attacker with a zip tool.
    let original = zip_reader::entries(&sample_builder().build().unwrap()).unwrap();
    let mut writer = ZipWriter::default();
    for entry in original {
        let mut data = entry.data;
        if entry.path == archive_paths::DATABASE {
            data[0] ^= 0x01;
        }
        writer.add(&entry.path, data).unwrap();
    }
    assert_eq!(
        archive_opener::open(&writer.finish().unwrap(), SUPPORTED),
        Err(refused(ArchiveProblem::ChecksumMismatch))
    );
}

#[test]
fn aFileNobodyVouchedForIsRejected() {
    let original = zip_reader::entries(&sample_builder().build().unwrap()).unwrap();
    let mut writer = ZipWriter::default();
    for entry in original {
        writer.add(&entry.path, entry.data).unwrap();
    }
    writer.add_text("data/csv/extra.csv", "id\n1\n").unwrap();
    assert_eq!(
        archive_opener::open(&writer.finish().unwrap(), SUPPORTED),
        Err(refused(ArchiveProblem::ChecksumMismatch))
    );
}

#[test]
fn aMissingFileIsRejected() {
    let original = zip_reader::entries(&sample_builder().build().unwrap()).unwrap();
    let mut writer = ZipWriter::default();
    for entry in original.into_iter().filter(|e| e.path != archive_paths::SETTINGS) {
        writer.add(&entry.path, entry.data).unwrap();
    }
    assert_eq!(
        archive_opener::open(&writer.finish().unwrap(), SUPPORTED),
        Err(refused(ArchiveProblem::ChecksumMismatch))
    );
}

#[test]
fn aContainerWithoutAManifestIsRejected() {
    let mut writer = ZipWriter::default();
    writer.add_text(archive_paths::SETTINGS, "{}").unwrap();
    assert_eq!(
        archive_opener::open(&writer.finish().unwrap(), SUPPORTED),
        Err(refused(ArchiveProblem::ManifestMissing))
    );
}

#[test]
fn anUnreadableManifestIsRejected() {
    let mut writer = ZipWriter::default();
    writer.add_text(archive_paths::MANIFEST, "{ not json at all").unwrap();
    assert_eq!(
        archive_opener::open(&writer.finish().unwrap(), SUPPORTED),
        Err(ArchiveError::Manifest(unreadable("manifest", Problem::NotJson)))
    );
}

/// The JSON error was swallowed into one word, so the journal of a refused archive could not
/// say which field of the manifest was wrong — the one thing another writer needs to know.
#[test]
fn anUnreadableManifestSaysWhichFieldAndWhatIsWrongWithIt() {
    let JsonValue::Object(fields) = json::parse(&sample_builder().manifest().encoded()).unwrap() else {
        panic!("the manifest is an object")
    };
    let cases: Vec<(&str, Option<JsonValue>, Unreadable)> = vec![
        ("schemaVersion", Some(JsonValue::string("three")), unreadable("schemaVersion", Problem::WrongType)),
        ("platform", None, unreadable("platform", Problem::Missing)),
        ("appVersion", Some(JsonValue::Null), unreadable("appVersion", Problem::Null)),
        ("createdAt", Some(JsonValue::string("18.09.2026")), unreadable("createdAt", Problem::Malformed)),
        (
            "rowCounts",
            Some(JsonValue::object(vec![("transactions", JsonValue::string("two"))])),
            unreadable("rowCounts", Problem::WrongType),
        ),
    ];
    for (field, value, expected) in cases {
        let mut edited: Vec<(String, JsonValue)> = fields.iter().filter(|(k, _)| k != field).cloned().collect();
        if let Some(value) = value {
            edited.push((field.to_string(), value));
        }
        let data = json::compact(&JsonValue::Object(edited)).into_bytes();
        assert_eq!(ArchiveManifest::decode(&data), Err(expected), "{field}");
    }
    assert_eq!(ArchiveManifest::decode(b"[1, 2]"), Err(unreadable("manifest", Problem::NotJson)));
}

#[test]
fn rowCountsAreCheckedAgainstTheCsvFiles() {
    let mut builder = ArchiveBuilder::new(metadata(1, DateOnly::new(2026, 9, 18), &[("transactions", 3)]));
    builder.add_text(&archive_paths::csv("transactions"), "id,amount\n1,10\n2,20\n").unwrap();
    assert_eq!(
        archive_opener::open(&builder.build().unwrap(), SUPPORTED),
        Err(refused(ArchiveProblem::RowCountMismatch))
    );
}

#[test]
fn rowCountingUnderstandsQuotedLineBreaks() {
    assert_eq!(count_csv_rows(b"id,note\n1,a\n2,b\n"), 2);
    assert_eq!(count_csv_rows(b"id,note\n1,a\n2,b"), 2);
    assert_eq!(count_csv_rows(b"id,note\r\n1,a\r\n2,b\r\n"), 2);
    assert_eq!(count_csv_rows(b"id,note\n1,\"line one\nline two\"\n2,b\n"), 2);
    assert_eq!(count_csv_rows(b"id,note\n1,\"say \"\"hi\"\"\"\n"), 1);
    assert_eq!(count_csv_rows(b"id,note\n"), 0);
    assert_eq!(count_csv_rows(b""), 0);
}

#[test]
fn tablesWithoutACsvFileAreLeftToTheImporter() {
    let mut builder = ArchiveBuilder::new(metadata(1, DateOnly::new(2026, 9, 18), &[("budgets", 41)]));
    builder.add(archive_paths::DATABASE, vec![0x00]).unwrap();
    let archive = archive_opener::open(&builder.build().unwrap(), SUPPORTED).unwrap();
    assert_eq!(archive.manifest.row_counts.get("budgets"), Some(&41));
}

#[test]
fn anOlderSchemaIsAcceptedBecauseMigrationHappensOutside() {
    let container = sample_builder_with(3, DateOnly::new(2026, 9, 18)).build().unwrap();
    assert_eq!(archive_opener::open(&container, SUPPORTED).unwrap().manifest.schema_version, 3);
}

#[test]
fn aNewerSchemaIsRefusedWithTheVersionsNamed() {
    let container = sample_builder_with(99, DateOnly::new(2026, 9, 18)).build().unwrap();
    assert_eq!(
        archive_opener::open(&container, SUPPORTED),
        Err(ArchiveError::Core(CoreError::UnsupportedSchemaVersion { found: 99, supported: SUPPORTED }))
    );
}

fn manifest_with_settings(format_version: i64, digest: String) -> ArchiveManifest {
    let mut manifest = ArchiveManifest::new(
        "9.0.0",
        1,
        DateOnly::new(2026, 9, 18),
        "Windows",
        BTreeMap::new(),
        [(archive_paths::SETTINGS.to_string(), digest)].into_iter().collect(),
    );
    manifest.format_version = format_version;
    manifest
}

#[test]
fn aNewerArchiveFormatIsRefused() {
    let manifest = manifest_with_settings(CURRENT_FORMAT_VERSION + 1, sha256::hex_digest(b"{}"));
    let mut writer = ZipWriter::default();
    writer.add(archive_paths::MANIFEST, manifest.encoded()).unwrap();
    writer.add_text(archive_paths::SETTINGS, "{}").unwrap();
    assert_eq!(
        archive_opener::open(&writer.finish().unwrap(), SUPPORTED),
        Err(refused(ArchiveProblem::UnsupportedFormatVersion))
    );
}

#[test]
fn aDamagedContainerNeverLooksLikeAnArchive() {
    let container = sample_builder().build().unwrap();
    let half = &container[..container.len() / 2];
    assert_eq!(archive_opener::open(half, SUPPORTED), Err(refused(ArchiveProblem::Truncated)));
}

#[test]
fn aFieldTheManifestDoesNotKnowIsIgnoredRatherThanFatal() {
    // A newer build may add a field to manifest.json without raising the format version; this
    // build has to keep reading the fields it does know.
    let text = format!(
        r#"{{
  "appVersion" : "2.0.0",
  "checksums" : {{ "settings.json" : "{}" }},
  "createdAt" : "2026-09-18",
  "formatVersion" : 1,
  "futureField" : {{ "nested" : [1, 2, 3] }},
  "platform" : "Windows",
  "rowCounts" : {{ }},
  "schemaVersion" : 1
}}"#,
        sha256::hex_digest(b"{}")
    );
    let mut writer = ZipWriter::default();
    writer.add_text(archive_paths::MANIFEST, &text).unwrap();
    writer.add_text(archive_paths::SETTINGS, "{}").unwrap();
    let archive = archive_opener::open(&writer.finish().unwrap(), SUPPORTED).unwrap();
    assert_eq!(archive.manifest.app_version, "2.0.0");
    assert_eq!(archive.manifest.platform, "Windows");
    assert_eq!(archive.settings(), Some(&b"{}".to_vec()));
}

#[test]
fn theManifestIsByteStableWhateverOrderTheFilesArrivedIn() {
    let make = |order: Vec<i64>| {
        let rows: Vec<(String, i64)> = (0..40).map(|i| (format!("t{i}"), i)).collect();
        let mut builder = ArchiveBuilder::new(core_archive::Metadata {
            app_version: "1.0.0".into(),
            schema_version: 1,
            created_at: DateOnly::new(2026, 9, 18),
            platform: "macOS".into(),
            row_counts: rows.into_iter().collect(),
        });
        for index in order {
            builder.add_text(&archive_paths::csv(&format!("t{index}")), &format!("id\n{index}\n")).unwrap();
        }
        builder
    };
    let forwards = make((0..40).collect());
    let backwards = make((0..40).rev().collect());
    assert_eq!(forwards.manifest().encoded(), backwards.manifest().encoded());
    assert_eq!(forwards.build().unwrap(), backwards.build().unwrap());
}

#[test]
fn theManifestNamesTheFieldsTheFormatDocumentPrescribes() {
    let text = String::from_utf8(sample_builder().manifest().encoded()).unwrap();
    for field in ["formatVersion", "appVersion", "schemaVersion", "createdAt", "platform", "rowCounts", "checksums"] {
        assert!(text.contains(&format!("\"{field}\"")), "manifest.json has no {field}");
    }
    // The day is an ISO string, as the archive format spells it out.
    assert!(text.contains("\"createdAt\" : \"2026-09-18\""));
    // manifest.json never lists itself.
    assert!(!text.contains("\"manifest.json\""));
    // Digests are lower-case hexadecimal.
    for digest in sample_builder().manifest().checksums.values() {
        assert_eq!(digest.len(), 64);
        assert_eq!(*digest, digest.to_lowercase());
    }
}

#[test]
fn aDigestInUpperCaseIsStillAccepted() {
    let mut manifest = manifest_with_settings(CURRENT_FORMAT_VERSION, sha256::hex_digest(b"{}").to_uppercase());
    manifest.app_version = "1.0.0".into();
    let mut writer = ZipWriter::default();
    writer.add(archive_paths::MANIFEST, manifest.encoded()).unwrap();
    writer.add_text(archive_paths::SETTINGS, "{}").unwrap();
    let archive = archive_opener::open(&writer.finish().unwrap(), SUPPORTED).unwrap();
    assert_eq!(archive.files.len(), 1);
}

#[test]
fn rowCountingMatchesTheFilesTheExportWrites() {
    // A note with a Windows line break lives inside a quoted field and must not be mistaken for
    // the end of a record.
    assert_eq!(count_csv_rows(b"id,note\n1,\"first\r\nsecond\"\n2,plain\n"), 2);
    // A lone carriage return ends a record, the way the reader treats it.
    assert_eq!(count_csv_rows(b"id,note\r1,a\r"), 1);
    // A quoted empty value is a record of its own.
    assert_eq!(count_csv_rows(b"note\n\"\"\n"), 1);
    assert_eq!(count_csv_rows(b"note\n\"\""), 1);
    // A value made of spaces is content, not an empty file.
    assert_eq!(count_csv_rows(b"note\n   \n"), 1);
    // A byte-order mark does not open a record of its own.
    assert_eq!(count_csv_rows(b"\xEF\xBB\xBFid\n1\n"), 1);
}

#[test]
fn anArchiveWithoutAnyCsvStillOpens() {
    let mut builder = ArchiveBuilder::new(metadata(1, DateOnly::new(2026, 9, 18), &[]));
    builder.add_text(archive_paths::SETTINGS, "{}").unwrap();
    let archive = archive_opener::open(&builder.build().unwrap(), SUPPORTED).unwrap();
    assert!(archive.csv_tables().is_empty());
    assert!(archive.database().is_none());
}

#[test]
fn anEmptyFileInsideTheArchiveKeepsItsPlace() {
    let mut builder = ArchiveBuilder::new(metadata(1, DateOnly::new(2026, 9, 18), &[]));
    builder.add(archive_paths::SETTINGS, Vec::new()).unwrap();
    let archive = archive_opener::open(&builder.build().unwrap(), SUPPORTED).unwrap();
    assert_eq!(archive.settings(), Some(&Vec::new()));
    assert_eq!(
        archive.manifest.checksums.get(archive_paths::SETTINGS).map(String::as_str),
        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
}

#[test]
fn archivePathsAndTableNamesAreEachOthersInverse() {
    for table in ["transactions", "debt_entries", "rates"] {
        assert_eq!(archive_paths::table_for_csv_path(&archive_paths::csv(table)).as_deref(), Some(table));
    }
    assert_eq!(archive_paths::table_for_csv_path("data/csv/.csv"), None);
    assert_eq!(archive_paths::table_for_csv_path("data/database.sqlite"), None);
    assert_eq!(archive_paths::table_for_csv_path("settings.json"), None);
}

/// A table is a name, never a path: `data/csv/../x.csv` gave the table `../x`.
#[test]
fn aCSVPathThatLeavesItsFolderNamesNoTable() {
    for path in ["data/csv/../x.csv", "data/csv/sub/x.csv", "data/csv/..\\x.csv", "data/csv/...csv", "data/csv/..csv"] {
        assert_eq!(archive_paths::table_for_csv_path(path), None, "{path}");
    }
}
