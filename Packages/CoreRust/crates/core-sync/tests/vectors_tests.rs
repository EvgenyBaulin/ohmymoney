//! The shared vectors of CoreSync (`Fixtures/vectors/CoreSync/*.json`, written by the Swift core):
//! for every topic file the Rust core works out each case from its input, the whole document is
//! written the way the Swift side writes it and compared byte for byte — file names and moments,
//! journal files read and written again, sets of files merged in many orders (one result for
//! every order), the stored exchange memory, the history of an operation, whole runs and the
//! sealed form.
//!
//! A topic file this reader has no handler for fails, so a vector is never taken for checked when
//! it was not.
#![allow(non_snake_case)]

mod common;

#[path = "../../../shared-tests/vectors.rs"]
mod vectors;

use common::{base64_decode, base64_encode, fake_codec};
use core_kit::Instant;
use core_sync::*;
use serde_json::{Value, json};

const HANDLERS: &[(&str, vectors::Handler)] = &[
    ("coder", coder),
    ("format", format),
    ("history", history),
    ("merge", merge),
    ("run", run),
    ("sealed", sealed),
    ("sealed-named", sealed_named),
    ("state", state),
];

#[test]
fn theCoreSyncVectorsAgreeByteForByte() {
    let folder = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CoreSync");
    match vectors::check_folder(folder, HANDLERS) {
        Ok(count) => println!("CoreSync vectors: {count} topics, byte for byte"),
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

fn list<'a>(input: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    input[key].as_array().ok_or_else(|| format!("input has no list «{key}»"))
}

fn strings(input: &Value, key: &str) -> Result<Vec<String>, String> {
    list(input, key)?.iter().map(|v| v.as_str().map(str::to_string).ok_or("not text".to_string())).collect()
}

fn bytes(input: &Value, key: &str) -> Result<Vec<u8>, String> {
    base64_decode(text(input, key)?).ok_or_else(|| format!("«{key}» is no base64"))
}

/// Fields from the JSON text the Swift side wrote for them.
fn fields_of(text: &str) -> Result<Fields, String> {
    let document: Value = serde_json::from_str(text).map_err(|e| format!("fields: {e}"))?;
    let object = document.as_object().ok_or("fields: not an object")?;
    let mut out = Fields::new();
    for (name, value) in object {
        let value = match value {
            Value::Null => SyncValue::Null,
            Value::Bool(flag) => SyncValue::Bool(*flag),
            Value::Number(number) => SyncValue::Int(number.as_i64().ok_or("fields: not an integer")?),
            Value::String(text) => SyncValue::String(text.clone()),
            _ => return Err("fields: unexpected value".into()),
        };
        out.entry(Text::from(name.as_str())).or_insert(value);
    }
    Ok(out)
}

fn op_of(text: &str) -> Result<SyncOp, String> {
    SyncOp::from_raw(text).ok_or_else(|| format!("no op «{text}»"))
}

// MARK: Writing the output

/// The fields as the journal writes them: JSON with sorted keys, slashes as they are.
fn fields_text(fields: &Fields) -> String {
    use core_archive::json::{JsonValue, compact};
    let members = fields
        .iter()
        .map(|(name, value)| {
            let item = match value {
                SyncValue::Null => JsonValue::Null,
                SyncValue::Bool(flag) => JsonValue::Bool(*flag),
                SyncValue::Int(number) => JsonValue::int(*number),
                SyncValue::String(text) => JsonValue::string(text),
            };
            (name.as_str().to_string(), item)
        })
        .collect();
    compact(&JsonValue::Object(members))
}

fn instant(text: &str) -> SyncInstant {
    SyncInstant::new(text).unwrap_or(SyncInstant { text: text.into() })
}

fn stamp_text(stamp: &VersionStamp) -> String {
    format!("{}|{}", stamp.updated_at.text, stamp.device_id)
}

fn optional_stamp(stamp: &Option<VersionStamp>) -> Value {
    stamp.as_ref().map_or(Value::Null, |s| json!(stamp_text(s)))
}

fn version(v: &RecordVersion) -> Value {
    json!({
        "stamp": stamp_text(&v.stamp), "op": v.op.raw_value(), "fields": fields_text(&v.fields),
        "base": optional_stamp(&v.base),
        "resolves": v.resolves.as_ref().map_or(Value::Null, |list| json!(list.iter().map(stamp_text).collect::<Vec<_>>())),
        "sequence": v.sequence, "index": v.index,
    })
}

fn disposition_name(d: SyncDisposition) -> &'static str {
    match d {
        SyncDisposition::KeepLocal => "keepLocal",
        SyncDisposition::ApplyWinner => "applyWinner",
        SyncDisposition::Conflict => "conflict",
    }
}

fn key_text(key: &RecordKey) -> String {
    format!("{}/{}", key.table, key.uuid)
}

fn record(r: &ResolvedRecord, devices: &[String]) -> Value {
    json!({
        "key": key_text(&r.key), "winner": version(&r.winner),
        "conflicts": r.conflicts.iter().map(version).collect::<Vec<_>>(),
        "contested": r.contested().iter().map(|v| stamp_text(&v.stamp)).collect::<Vec<_>>(),
        "deleted": r.is_deleted(),
        "heads": r.heads().iter().map(|v| stamp_text(&v.stamp)).collect::<Vec<_>>(),
        "dispositions": devices.iter().map(|d| disposition_name(r.disposition(d))).collect::<Vec<_>>(),
        "role": if SyncRowRole::of(&r.key.table, r.fields()) == SyncRowRole::Computed { "computed" } else { "owner" },
    })
}

fn conflict(c: &DeviceConflict) -> Value {
    json!({
        "key": key_text(&c.key), "mine": stamp_text(&c.mine.stamp), "theirs": stamp_text(&c.theirs.stamp),
        "unsettled": c.unsettled.iter().map(stamp_text).collect::<Vec<_>>(), "differing": c.differing_fields,
    })
}

fn line(r: &ChangeRecord) -> Value {
    json!({
        "seq": r.seq, "key": key_text(&r.key), "op": r.op.raw_value(), "at": r.at.text,
        "device": r.device_id, "name": r.device_name, "fields": fields_text(&r.fields), "deleted": r.is_deleted(),
    })
}

fn value(v: &SyncValue) -> Value {
    match v {
        SyncValue::Null => json!(["null"]),
        SyncValue::Bool(b) => json!(["bool", b]),
        SyncValue::Int(i) => json!(["int", i]),
        SyncValue::String(s) => json!(["string", s]),
    }
}

fn event(e: &HistoryEvent) -> Value {
    let kind = match e.kind {
        HistoryEventKind::Created => "created",
        HistoryEventKind::Edited => "edited",
        HistoryEventKind::Deleted => "deleted",
        HistoryEventKind::Restored => "restored",
    };
    let changes: Vec<Value> = e
        .changes
        .iter()
        .map(|change| {
            let scope = match &change.scope {
                FieldChangeScope::Operation => "operation".to_string(),
                FieldChangeScope::Part(id) => format!("part:{id}"),
            };
            let what = match &change.change {
                Change::Value { before, after } => json!(["value", value(before), value(after)]),
                Change::PartAdded => json!(["partAdded"]),
                Change::PartRemoved => json!(["partRemoved"]),
            };
            json!({ "scope": scope, "field": change.field, "change": what })
        })
        .collect();
    json!({ "kind": kind, "at": e.at.text, "device": e.device_id, "name": e.device_name, "id": e.id, "changes": changes })
}

fn error_text(error: &SyncError) -> String {
    match error {
        SyncError::UnsupportedFormatVersion { found, supported } => {
            format!("unsupportedFormatVersion:{found}:{supported}")
        }
        SyncError::Malformed => "malformed".into(),
        SyncError::NameMismatch => "nameMismatch".into(),
        SyncError::FileChanged { name } => format!("fileChanged:{name}"),
        SyncError::Codec => "codec".into(),
        SyncError::PlainAfterSealed => "plainAfterSealed".into(),
    }
}

fn projection(state: &SyncState, devices: &[String], operations: &[String]) -> Value {
    let history = ChangeHistory::records(state);
    json!({
        "records": state.all_records().iter().map(|r| record(r, devices)).collect::<Vec<_>>(),
        "conflicts": state.conflicts().iter().map(|r| key_text(&r.key)).collect::<Vec<_>>(),
        "open": devices.iter().map(|d| state.open_conflicts(d).iter().map(conflict).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "names": devices.iter().map(|d| state.device_name(d).unwrap_or_default()).collect::<Vec<_>>(),
        "applied": state.applied_file_names().into_iter().collect::<Vec<_>>(),
        "history": history.iter().map(line).collect::<Vec<_>>(),
        "events": operations.iter().map(|op| ChangeHistory::events(op, &history).iter().map(event).collect::<Vec<_>>()).collect::<Vec<_>>(),
    })
}

fn encoded(file: &JournalFile) -> Vec<u8> {
    JournalCoder::encode(file, &IdentityCodec).unwrap_or_default()
}

fn utf8(data: &[u8]) -> String {
    String::from_utf8_lossy(data).into_owned()
}

// MARK: Topics

fn format(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "name" => Ok(json!(SyncFormat::file_name(text(input, "device")?, int(input, "sequence")?))),
        "parse" => Ok(SyncFormat::parse_file_name(text(input, "name")?).map_or(Value::Null, |(d, s)| json!([d, s]))),
        "device" => Ok(json!(SyncDevice::is_valid(text(input, "id")?))),
        "instant" => {
            let Some(instant) = SyncInstant::new(text(input, "text")?) else { return Ok(json!({ "valid": false })) };
            let seconds = instant.date().map_or(Value::Null, |d| json!(d.seconds()));
            let added: Vec<String> =
                [-86_400 * 400, -1, 1, 59, 3_600, 86_400 * 366].iter().map(|s| instant.adding(*s).text).collect();
            Ok(json!({ "valid": true, "seconds": seconds, "added": added }))
        }
        "date" => Ok(json!(SyncInstant::from_date(Instant::from_seconds(int(input, "seconds")?)).text)),
        "wide" => {
            let wide = SyncInstant::from_date(Instant::from_seconds(int(input, "seconds")?));
            let seconds = wide.date().map_or(Value::Null, |d| json!(d.seconds()));
            Ok(json!([wide.text, seconds, wide.adding(1).text]))
        }
        other => Err(format!("unknown kind {other}")),
    }
}

fn coder(input: &Value) -> Result<Value, String> {
    let data = bytes(input, "bytes")?;
    Ok(match JournalCoder::decode(&data, &IdentityCodec) {
        Ok(file) => json!({ "file": utf8(&encoded(&file)), "name": file.name() }),
        Err(error) => json!({ "error": error_text(&error) }),
    })
}

fn decoded_file(text: &str) -> Result<JournalFile, String> {
    JournalCoder::decode(text.as_bytes(), &IdentityCodec).map_err(|e| format!("a file of the vector is refused: {e}"))
}

fn merge(input: &Value) -> Result<Value, String> {
    if input.get("which").is_some() {
        return refusals(input);
    }
    let files: Vec<(JournalFile, String, Vec<u8>)> = strings(input, "files")?
        .iter()
        .map(|t| decoded_file(t).map(|f| (f.clone(), f.name(), t.as_bytes().to_vec())))
        .collect::<Result<_, _>>()?;
    let devices = strings(input, "devices")?;
    let operations = strings(input, "operations")?;
    let order_free = input["order_free"].as_bool().ok_or("no order_free")?;
    let mut steps = Vec::new();
    let mut projections = Vec::new();
    for order in list(input, "orders")? {
        let mut state = SyncState::new();
        let mut changed = Vec::new();
        for index in order.as_array().ok_or("order is no list")? {
            let (file, name, data) = &files[index.as_u64().ok_or("index")? as usize];
            match state.ingest(file, name, data) {
                Ok(touched) => {
                    let mut keys: Vec<RecordKey> = touched.into_iter().collect();
                    keys.sort();
                    changed.push(json!(keys.iter().map(key_text).collect::<Vec<_>>()));
                }
                Err(error) => changed.push(json!([format!("error:{}", error_text(&error))])),
            }
        }
        steps.push(json!(changed));
        projections.push(projection(&state, &devices, &operations));
    }
    if order_free {
        // The result may not depend on the order of the files: every order gives the first one's.
        if let Some(index) = projections.iter().position(|p| *p != projections[0]) {
            return Err(format!("order {index} gives another result than order 0"));
        }
        projections.truncate(1);
    }
    Ok(json!({ "steps": steps, "projections": projections }))
}

fn refusals(input: &Value) -> Result<Value, String> {
    let good = decoded_file(text(input, "file")?)?;
    let changed = decoded_file(text(input, "changed")?)?;
    let names = strings(input, "names")?;
    let which = list(input, "which")?;
    let mut state = SyncState::new();
    let mut steps = Vec::new();
    for (name, pick) in names.iter().zip(which) {
        let (file, raw) =
            if pick.as_i64() == Some(1) { (&changed, text(input, "changed")?) } else { (&good, text(input, "file")?) };
        match state.ingest(file, name, raw.as_bytes()) {
            Ok(touched) => {
                let mut keys: Vec<RecordKey> = touched.into_iter().collect();
                keys.sort();
                steps.push(keys.iter().map(key_text).collect::<Vec<_>>().join(","));
            }
            Err(error) => steps.push(format!("error:{}", error_text(&error))),
        }
    }
    Ok(json!({ "steps": steps, "projection": projection(&state, &["mac".to_string()], &["u1".to_string()]) }))
}

fn state(input: &Value) -> Result<Value, String> {
    let label = text(input, "label")?;
    let Some(state) = SyncState::decoded(text(input, "stored")?.as_bytes()) else {
        return Ok(json!({ "error": "refused" }));
    };
    let canonical = state.encoded();
    // What the Rust core writes reads back to the same memory.
    if SyncState::decoded(canonical.as_bytes()).as_ref() != Some(&state) {
        return Err(format!("{label}: the written state does not read back"));
    }
    let devices: Vec<String> = if label.starts_with("random") || label == "empty" {
        vec!["dev-a".into(), "dev-b".into()]
    } else {
        vec!["a".into(), "b".into()]
    };
    Ok(json!({ "canonical": canonical, "projection": projection(&state, &devices, &[]) }))
}

fn history(input: &Value) -> Result<Value, String> {
    match text(input, "kind")? {
        "op" => {
            let current = input["current"].as_str().map(fields_of).transpose()?;
            let last = input["last_fields"].as_str().map(fields_of).transpose()?.map(|fields| ChangeRecord {
                seq: 1,
                key: RecordKey::new("transactions", "x"),
                op: op_of(input["last_op"].as_str().unwrap_or("created")).unwrap_or(SyncOp::Created),
                at: instant("2026-11-03T00:00:01Z"),
                device_id: "mac".into(),
                device_name: "MacBook".into(),
                fields,
            });
            Ok(json!(ChangeHistory::op(current.as_ref(), last.as_ref()).map_or("none", SyncOp::raw_value)))
        }
        "events" => {
            let records: Vec<ChangeRecord> = list(input, "records")?
                .iter()
                .map(|r| -> Result<ChangeRecord, String> {
                    let key = text(r, "key")?;
                    let (table, uuid) = key.split_once('/').ok_or("key")?;
                    Ok(ChangeRecord {
                        seq: int(r, "seq")?,
                        key: RecordKey::new(table, uuid),
                        op: op_of(text(r, "op")?)?,
                        at: instant(text(r, "at")?),
                        device_id: text(r, "device")?.into(),
                        device_name: text(r, "name")?.into(),
                        fields: fields_of(text(r, "fields")?)?,
                    })
                })
                .collect::<Result<_, _>>()?;
            Ok(json!(ChangeHistory::events(text(input, "operation")?, &records).iter().map(event).collect::<Vec<_>>()))
        }
        other => Err(format!("unknown kind {other}")),
    }
}

fn run(input: &Value) -> Result<Value, String> {
    if text(input, "kind")? == "writer" {
        let folder = InMemoryFolder::new();
        folder.plant("journal-mac-0000000004.json", b"{}");
        folder.plant("journal-mac-x-0000000009.json", b"{}");
        folder.plant(".writing-journal-mac-0000000007.json", b"{");
        let writer = JournalWriter::new("mac", "Mac/Book");
        let mut written = Vec::new();
        for time in [1, 2] {
            let at = instant(&format!("2026-11-03T00:00:{time:02}Z"));
            let name = writer
                .write(&[SyncEntry::new("transactions", "u", SyncOp::Created, Fields::new(), at)], &folder)
                .map_err(|e| e.to_string())?;
            written.push(name.map_or(Value::Null, |n| json!([n, base64_encode(&folder.read(&n).unwrap_or_default())])));
        }
        return Ok(json!({ "written": written, "names": folder.list_names().map_err(|e| e.to_string())? }));
    }
    let folder = InMemoryFolder::new();
    for pair in list(input, "files")? {
        let name = pair[0].as_str().ok_or("name")?;
        let data = base64_decode(pair[1].as_str().ok_or("data")?).ok_or("base64")?;
        folder.plant(name, &data);
    }
    let applier = InMemoryApplier::new();
    let store = InMemoryStateStore::new();
    let mut reports = Vec::new();
    for _ in 0..2 {
        let report = SyncRun::new(text(input, "own")?).run(&folder, &applier, &store).map_err(|e| e.to_string())?;
        reports.push(json!({
            "pairs": report.log_pairs().iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "refused": report.files_refused.iter().map(|(n, e)| json!([n, error_text(e)])).collect::<Vec<_>>(),
        }));
    }
    let applied: Vec<String> =
        applier.records().iter().map(|(k, r)| format!("{}={}", key_text(k), stamp_text(&r.winner.stamp))).collect();
    let remembered: Vec<String> = store.load().map_err(|e| e.to_string())?.applied_file_names().into_iter().collect();
    Ok(json!({ "reports": reports, "applied": applied, "remembered": remembered }))
}

fn sealed(input: &Value) -> Result<Value, String> {
    let key: Vec<u8> = (0..32u8).collect();
    match text(input, "kind")? {
        "seal" => {
            let journal = JournalFile::new(
                "mac",
                "Mac",
                3,
                vec![SyncEntry::new(
                    "transactions",
                    "u1",
                    SyncOp::Created,
                    fields([("description", SyncValue::string("coffee")), ("amount_e4", SyncValue::Int(2_500_000))]),
                    instant("2026-11-01T10:00:00Z"),
                )],
            );
            let codec = fake_codec(&key, int(input, "nonce")? as u8, true);
            Ok(json!(base64_encode(&JournalCoder::encode(&journal, &codec).map_err(|e| e.to_string())?)))
        }
        "open" => {
            let reader = fake_codec(&key, 0, input["accepts_plain"].as_bool().ok_or("accepts_plain")?);
            Ok(json!(match JournalCoder::decode(&bytes(input, "bytes")?, &reader) {
                Ok(file) => utf8(&encoded(&file)),
                Err(error) => format!("error:{}", error_text(&error)),
            }))
        }
        other => Err(format!("unknown kind {other}")),
    }
}

/// The second envelope: the file's name in the tag. `name` null opens without a name.
fn sealed_named(input: &Value) -> Result<Value, String> {
    let key: Vec<u8> = (0..32u8).collect();
    match text(input, "kind")? {
        "seal" => {
            let mut journal = JournalFile::new(
                "mac",
                "Mac",
                3,
                vec![SyncEntry::new(
                    "transactions",
                    "u1",
                    SyncOp::Created,
                    fields([("description", SyncValue::string("coffee")), ("amount_e4", SyncValue::Int(2_500_000))]),
                    instant("2026-11-01T10:00:00Z"),
                )],
            );
            journal.opens_envelope = Some(2);
            if journal.name() != text(input, "name")? {
                return Err("the name of the sealed file".into());
            }
            let codec = fake_codec(&key, int(input, "nonce")? as u8, true);
            Ok(json!(base64_encode(&JournalCoder::encode_named(&journal, &codec).map_err(|e| e.to_string())?)))
        }
        "open" => {
            let reader = fake_codec(&key, 0, true);
            let data = bytes(input, "bytes")?;
            let opened = match input["name"].as_str() {
                Some(name) => JournalCoder::decode_named(&data, &reader, name),
                None => JournalCoder::decode(&data, &reader),
            };
            Ok(json!(match opened {
                Ok(file) => utf8(&encoded(&file)),
                Err(error) => format!("error:{}", error_text(&error)),
            }))
        }
        other => Err(format!("unknown kind {other}")),
    }
}
