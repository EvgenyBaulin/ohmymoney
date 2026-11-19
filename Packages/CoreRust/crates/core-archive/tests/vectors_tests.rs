//! The shared vectors of CoreArchive (`Fixtures/vectors/CoreArchive/*.json`, written by the Swift
//! core): for every topic file the Rust core works out each case from its input, the whole
//! document is written the way the Swift side writes it and compared byte for byte. The sealed
//! archives use the stand-in cipher of the tests on both sides; AES-256-GCM is checked apart
//! (`aes_gcm_tests.rs`).
//!
//! A topic file this reader has no handler for fails, so a vector is never taken for checked when
//! it was not.
#![allow(non_snake_case)]

mod common;

#[path = "../../../shared-tests/vectors.rs"]
mod vectors;

use std::collections::BTreeMap;

use common::{SplitMix64, TestCipher, base64_decode, base64_encode, drawn_bytes};
use core_archive::archive_opener::{self, OpenedArchive};
use core_archive::archive_peek::{self, PeekResult};
use core_archive::attachments::{attachment_archive, attachment_hash};
use core_archive::backups::{BackupCalendar, BackupEntry, BackupKind, backup_space, backup_thinning};
use core_archive::encryption_header::{self, EncryptionHeader};
use core_archive::privacy::{StorageSize, privacy_journal_rules};
use core_archive::sha256::hex_string;
use core_archive::sync_key::{Purpose, SyncKey, recovery_code};
use core_archive::{
    ArchiveBuilder, ArchiveError, ArchiveManifest, Metadata, ZipWriter, ZipWriterError, crc32, hkdf, hmac_sha256,
    pbkdf2, sha256, zip_reader,
};
use core_kit::model::{AttachedFile, AttachmentKind, AttachmentOwnerKind};
use core_kit::{CoreError, DateOnly, Instant, Uuid, Zone};
use serde_json::{Value, json};

const HANDLERS: &[(&str, vectors::Handler)] = &[
    ("archives", archives),
    ("backups", backups),
    ("digests", digests),
    ("header", header),
    ("manifest", manifest),
    ("peek", peek),
    ("recovery", recovery),
    ("rules", rules),
    ("zip", zip),
];

#[test]
fn theCoreArchiveVectorsAgreeByteForByte() {
    let folder = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CoreArchive");
    match vectors::check_folder(folder, HANDLERS) {
        Ok(count) => println!("CoreArchive vectors: {count} topics, byte for byte"),
        Err(problems) => panic!("{problems}"),
    }
}

// MARK: Reading the input

fn text<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key].as_str().ok_or_else(|| format!("input has no text «{key}»"))
}

fn int(input: &Value, key: &str) -> Result<i64, String> {
    input[key].as_i64().ok_or_else(|| format!("input has no number «{key}»"))
}

fn parsed(input: &Value, key: &str) -> Result<i64, String> {
    text(input, key)?.parse().map_err(|_| format!("«{key}» is no integer"))
}

fn data(input: &Value, key: &str) -> Result<Vec<u8>, String> {
    base64_decode(text(input, key)?).ok_or_else(|| format!("«{key}» is no base64"))
}

fn nullable(value: Option<String>) -> Value {
    value.map(Value::String).unwrap_or(Value::Null)
}

// MARK: Errors and results

fn core_error(error: &CoreError) -> Value {
    match error {
        CoreError::InvalidArchive { reason } => json!({ "name": "invalid_archive", "reason": reason.raw_value() }),
        CoreError::UnsupportedSchemaVersion { found, supported } => {
            json!({ "name": "unsupported_schema_version", "found": found, "supported": supported })
        }
        _ => json!({ "name": "other" }),
    }
}

fn zip_error(error: &ZipWriterError) -> Value {
    match error {
        ZipWriterError::EntryTooLarge { path } => json!({ "name": "entry_too_large", "path": path }),
        ZipWriterError::ContainerTooLarge => json!({ "name": "container_too_large" }),
        ZipWriterError::TooManyEntries => json!({ "name": "too_many_entries" }),
        ZipWriterError::DuplicatePath(path) => json!({ "name": "duplicate_path", "path": path }),
        ZipWriterError::InvalidPath(path) => json!({ "name": "invalid_path", "path": path }),
    }
}

fn archive_error(error: &ArchiveError) -> Value {
    match error {
        ArchiveError::Core(error) => core_error(error),
        ArchiveError::Zip(error) => zip_error(error),
        ArchiveError::Manifest(unreadable) => json!({
            "name": "manifest_unreadable", "field": unreadable.field, "problem": unreadable.problem.raw_value(),
        }),
        ArchiveError::Cipher(_) => json!({ "name": "other" }),
    }
}

fn manifest_json(manifest: &ArchiveManifest) -> Value {
    json!({
        "app_version": manifest.app_version,
        "checksums": manifest.checksums.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "created_at": manifest.created_at.iso(),
        "format_version": manifest.format_version,
        "platform": manifest.platform,
        "row_counts": manifest.row_counts.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "schema_version": manifest.schema_version,
    })
}

fn opened_json(archive: &OpenedArchive) -> Value {
    json!({
        "attachment_hashes": archive.attachment_hashes(),
        "csv_tables": archive.csv_tables(),
        "files": archive.files.iter().map(|(k, v)| json!([k, base64_encode(v)])).collect::<Vec<_>>(),
        "manifest": manifest_json(&archive.manifest),
    })
}

/// A builder from the metadata of a case: the files in the order given.
fn builder(input: &Value) -> Result<Result<ArchiveBuilder, ArchiveError>, String> {
    let mut row_counts = BTreeMap::new();
    for pair in input["row_counts"].as_array().ok_or("no row counts")? {
        row_counts.insert(pair[0].as_str().ok_or("row name")?.to_string(), pair[1].as_i64().ok_or("row count")?);
    }
    let mut builder = ArchiveBuilder::new(Metadata {
        app_version: text(input, "app_version")?.into(),
        schema_version: int(input, "schema_version")?,
        created_at: DateOnly::from_iso(text(input, "created_at")?).ok_or("bad day")?,
        platform: text(input, "platform")?.into(),
        row_counts,
    });
    for pair in input["files"].as_array().ok_or("no files")? {
        let path = pair[0].as_str().ok_or("file path")?;
        let bytes = base64_decode(pair[1].as_str().ok_or("file data")?).ok_or("file base64")?;
        if let Err(error) = builder.add(path, bytes) {
            return Ok(Err(error.into()));
        }
    }
    Ok(Ok(builder))
}

// MARK: Handlers

fn digests(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "sha_crc" => {
            let message = data(input, "message")?;
            Ok(json!({ "crc": crc32::checksum(&message).to_string(), "sha": sha256::hex_digest(&message) }))
        }
        "hmac" => Ok(json!({ "code": hex_string(&hmac_sha256::code(&data(input, "key")?, &data(input, "message")?)) })),
        "pbkdf" => {
            let key = pbkdf2::derive_key(
                &data(input, "password")?,
                &data(input, "salt")?,
                int(input, "iterations")? as u32,
                int(input, "length")? as usize,
            )
            .ok_or("no key")?;
            Ok(json!({ "key": hex_string(&key) }))
        }
        "hkdf" => {
            let key = hkdf::derive_key(
                &data(input, "key_material")?,
                &data(input, "salt")?,
                &data(input, "info")?,
                int(input, "length")?,
            );
            Ok(json!({ "key": nullable(key.map(|k| hex_string(&k))) }))
        }
        other => Err(format!("unknown kind {other}")),
    }
}

fn zip(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "write" => {
            let mut writer = ZipWriter::new(DateOnly::from_iso(text(input, "modified")?).ok_or("bad day")?);
            for pair in input["files"].as_array().ok_or("no files")? {
                let path = pair[0].as_str().ok_or("path")?;
                let bytes = base64_decode(pair[1].as_str().ok_or("data")?).ok_or("base64")?;
                if let Err(error) = writer.add(path, bytes) {
                    return Ok(json!({ "error": zip_error(&error) }));
                }
            }
            Ok(match writer.finish() {
                Ok(container) => json!({ "container": base64_encode(&container) }),
                Err(error) => json!({ "error": zip_error(&error) }),
            })
        }
        "read" => {
            let container = data(input, "container")?;
            Ok(match zip_reader::entries(&container) {
                Ok(entries) => {
                    let mut expected = json!({
                        "entries": entries.iter().map(|e| json!({
                            "checksum": e.checksum.to_string(), "data": base64_encode(&e.data), "path": e.path,
                        })).collect::<Vec<_>>(),
                    });
                    match zip_reader::files(&container) {
                        Ok(files) => expected["file_count"] = json!(files.len()),
                        Err(error) => expected["files_error"] = core_error(&error),
                    }
                    expected
                }
                Err(error) => json!({ "error": core_error(&error) }),
            })
        }
        other => Err(format!("unknown kind {other}")),
    }
}

fn manifest(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "encode" => {
            let builder = builder(&input["metadata"])?.map_err(|e| format!("{e}"))?;
            Ok(json!({ "text": String::from_utf8(builder.manifest().encoded()).map_err(|_| "not UTF-8")? }))
        }
        "decode" => Ok(match ArchiveManifest::decode(&data(input, "text")?) {
            Ok(manifest) => json!({ "manifest": manifest_json(&manifest) }),
            Err(unreadable) => json!({ "error": archive_error(&ArchiveError::Manifest(unreadable)) }),
        }),
        other => Err(format!("unknown kind {other}")),
    }
}

fn archives(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "build" => {
            let built = builder(&input["metadata"])?.and_then(|builder| {
                let plain = builder.build()?;
                let sealed = builder.build_sealed(
                    text(input, "password").unwrap_or_default(),
                    &TestCipher,
                    &base64_decode(text(input, "salt").unwrap_or_default()).unwrap_or_default(),
                    &base64_decode(text(input, "nonce").unwrap_or_default()).unwrap_or_default(),
                    int(input, "iterations").unwrap_or_default(),
                )?;
                let mut random = SplitMix64::new(parsed(input, "random_seed").unwrap_or_default() as u64);
                let sealed_random = builder.build_sealed_random(
                    text(input, "random_password").unwrap_or_default(),
                    &TestCipher,
                    &mut random,
                    int(input, "random_iterations").unwrap_or_default(),
                )?;
                Ok(json!({
                    "plain": base64_encode(&plain),
                    "sealed": base64_encode(&sealed),
                    "sealed_random": base64_encode(&sealed_random),
                }))
            });
            Ok(built.unwrap_or_else(|error| json!({ "error": archive_error(&error) })))
        }
        "open" => {
            let container = data(input, "container")?;
            let supported = int(input, "supported_schema")?;
            let opened = match input["password"].as_str() {
                Some(password) => archive_opener::open_sealed(&container, password, &TestCipher, supported),
                None => archive_opener::open(&container, supported),
            };
            Ok(match opened {
                Ok(archive) => json!({ "opened": opened_json(&archive) }),
                Err(error) => json!({ "error": archive_error(&error) }),
            })
        }
        other => Err(format!("unknown kind {other}")),
    }
}

fn header(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "decode" => Ok(match EncryptionHeader::decode(&data(input, "data")?) {
            Ok(header) => json!({ "header": {
                "iterations": header.iterations, "nonce": base64_encode(&header.nonce),
                "salt": base64_encode(&header.salt), "version": header.version,
            }}),
            Err(error) => json!({ "error": core_error(&error) }),
        }),
        "encode" => {
            let salt = drawn_bytes(int(input, "salt_count")? as usize, 33);
            let nonce = drawn_bytes(int(input, "nonce_count")? as usize, 34);
            Ok(match EncryptionHeader::new(int(input, "iterations")?, &salt, &nonce) {
                Ok(header) => json!({ "encoded": base64_encode(&header.encoded()) }),
                Err(error) => json!({ "error": core_error(&error) }),
            })
        }
        "password" => {
            let password = text(input, "password")?;
            let header =
                EncryptionHeader::new(int(input, "iterations")?, &data(input, "salt")?, &data(input, "nonce")?)
                    .map_err(|e| e.to_string())?;
            Ok(json!({
                "bytes": base64_encode(&encryption_header::password_bytes(password)),
                "key": hex_string(&header.derive_key(password)),
            }))
        }
        "random" => {
            let mut source = SplitMix64::new(parsed(input, "seed")? as u64);
            let salt = EncryptionHeader::make_salt(&mut source);
            let nonce = EncryptionHeader::make_nonce(&mut source);
            Ok(json!({ "nonce": base64_encode(&nonce), "salt": base64_encode(&salt) }))
        }
        other => Err(format!("unknown kind {other}")),
    }
}

fn peek(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "peek" => Ok(match archive_peek::read(&data(input, "data")?) {
            PeekResult::Encrypted => json!({ "result": "encrypted" }),
            PeekResult::Unreadable => json!({ "result": "unreadable" }),
            PeekResult::Plain(facts) => json!({
                "app_version": facts.app_version, "created_at": facts.created_at.iso(),
                "operations": nullable(facts.operations.map(|o| o.to_string())), "result": "plain",
                "schema_version": facts.schema_version, "tables": facts.tables,
            }),
        }),
        "rows" => Ok(json!({ "rows": archive_opener::count_csv_rows(&data(input, "csv")?) })),
        other => Err(format!("unknown kind {other}")),
    }
}

fn recovery(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "key" => {
            let key = SyncKey::new(&data(input, "entropy")?).ok_or("not a key")?;
            Ok(json!({
                "fingerprint": key.fingerprint(),
                "journal": base64_encode(&key.key(Purpose::Journal)),
                "snapshot": base64_encode(&key.key(Purpose::Snapshot)),
                "words": key.recovery_words(),
            }))
        }
        "typed" => Ok(match recovery_code::entropy(text(input, "text")?) {
            Ok(entropy) => json!({ "entropy": base64_encode(&entropy) }),
            Err(recovery_code::Problem::WrongCount { found }) => json!({ "problem": "wrong_count", "value": found }),
            Err(recovery_code::Problem::UnknownWord { index }) => json!({ "problem": "unknown_word", "value": index }),
            Err(recovery_code::Problem::Checksum) => json!({ "problem": "checksum" }),
        }),
        "generate" => {
            let mut generator = SplitMix64::new(parsed(input, "seed")? as u64);
            Ok(json!({ "bytes": base64_encode(&SyncKey::generate(&mut generator).bytes) }))
        }
        other => Err(format!("unknown kind {other}")),
    }
}

fn backup_kind(name: &str) -> Result<BackupKind, String> {
    Ok(match name {
        "change" => BackupKind::Change,
        "daily" => BackupKind::Daily,
        "before_update" => BackupKind::BeforeUpdate,
        "before_restore" => BackupKind::BeforeRestore,
        "before_import" => BackupKind::BeforeImport,
        "before_repair" => BackupKind::BeforeRepair,
        other => return Err(format!("unknown backup kind {other}")),
    })
}

fn backups(input: &Value) -> Result<Value, String> {
    let calendar_input = &input["calendar"];
    let calendar = BackupCalendar::new(
        Zone::from_identifier(text(calendar_input, "zone")?).ok_or("unknown zone")?,
        int(calendar_input, "first_weekday")?,
        int(calendar_input, "minimum_days")?,
    );
    let mut entries = Vec::new();
    for entry in input["entries"].as_array().ok_or("no entries")? {
        entries.push(BackupEntry {
            id: text(entry, "id")?.into(),
            moment: Instant::from_seconds(parsed(entry, "moment")?),
            kind: backup_kind(text(entry, "kind")?)?,
            is_verified: entry["verified"].as_bool().ok_or("verified")?,
            bytes: parsed(entry, "bytes")?,
        });
    }
    let now = Instant::from_seconds(parsed(input, "now")?);
    let ids = |list: Vec<BackupEntry>| list.into_iter().map(|e| e.id).collect::<Vec<_>>();
    let plan = backup_space::free_up(&entries, parsed(input, "free_bytes")?, now, &calendar);
    let mut runs = Vec::new();
    for run in input["runs"].as_array().ok_or("no runs")? {
        let moment = Instant::from_seconds(run.as_str().ok_or("run")?.parse().map_err(|_| "run number")?);
        runs.push(backup_space::next_daily_run(moment, &calendar).seconds().to_string());
    }
    let weeks: Vec<Value> = (0..40)
        .map(|offset: i64| {
            let day = calendar.day_of(now.adding_seconds(-offset * 86_400 * 9));
            let (year, week) = calendar.week_of_year(day);
            json!([year, week])
        })
        .collect();
    Ok(json!({
        "before_update": ids(backup_space::before_update_older_than_a_year(&entries, now, &calendar)),
        "deletions": ids(backup_thinning::deletions(&entries, now, &calendar)),
        "free_up": plan.removals.iter().map(|e| e.id.clone()).collect::<Vec<_>>(),
        "next_runs": runs,
        "stays_low": plan.stays_low,
        "weeks": weeks,
    }))
}

fn rules(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "hash_path" => {
            let hash = text(input, "hash")?;
            let path = attachment_archive::path_for_hash(hash);
            Ok(json!({
                "back": nullable(path.as_deref().and_then(attachment_archive::hash_for_path)),
                "path": nullable(path),
                "valid": attachment_hash::is_valid(hash),
            }))
        }
        "path_hash" => Ok(json!({ "hash": nullable(attachment_archive::hash_for_path(text(input, "path")?)) })),
        "plan" => {
            let mut rows = Vec::new();
            for row in input["rows"].as_array().ok_or("no rows")? {
                rows.push(AttachedFile {
                    owner_kind: AttachmentOwnerKind::Transaction,
                    owner_id: Uuid::NIL,
                    content_hash: text(row, "hash")?.into(),
                    file_name: "x".into(),
                    byte_size: parsed(row, "byte_size")?,
                    kind: AttachmentKind::Receipt,
                    added_at: Instant::from_seconds(parsed(row, "added_at")?),
                    ..AttachedFile::default()
                });
            }
            let plan = attachment_archive::plan(
                &rows,
                parsed(input, "base_bytes")?,
                int(input, "base_entries")?,
                parsed(input, "maximum_bytes")?,
                int(input, "maximum_entries")?,
            );
            let pairs = |list: &[attachment_archive::Entry]| {
                list.iter().map(|e| json!([e.hash, e.byte_size.to_string()])).collect::<Vec<_>>()
            };
            Ok(json!({ "included": pairs(&plan.included), "skipped": pairs(&plan.skipped) }))
        }
        "size" => {
            let size = StorageSize::new(parsed(input, "bytes")?);
            Ok(json!({ "number": size.number(), "unit": size.unit.raw_value() }))
        }
        "journal_days" => {
            let stored = match input["stored"].as_str() {
                Some(value) => Some(value.parse::<i64>().map_err(|_| "stored")?),
                None => None,
            };
            Ok(json!({ "days": privacy_journal_rules::days(stored) }))
        }
        other => Err(format!("unknown kind {other}")),
    }
}
