//! The journal file format — a contract (only forward, with a new `formatVersion`).
//!
//! A journal file is immutable and written whole: first under a temporary name, then renamed.
//! Its name is `journal-<deviceId>-<sequence, 10 digits>.json`; the same two values are inside.
//! Content is one JSON object (keys sorted, no trailing newline, so every proper prefix of a
//! file is invalid JSON and a torn file can never pass for a whole one):
//!
//! ```text
//! { "deviceId": "…", "deviceName": "…", "entries": [ … ], "formatVersion": 1, "sequence": 7 }
//! ```
//!
//! An entry carries the *whole row* (`fields`), never a diff: money as integer `*_e4`
//! (`SyncValue::Int`), instants as UTC text `YYYY-MM-DDTHH:MM:SSZ` (`SyncInstant`), UUIDs as
//! text. A delete is soft: an entry with `op = deleted` and the row as it stands deleted.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::hash::{Hash, Hasher};

use core_archive::json::{self, JsonValue};
use core_kit::Instant;

use crate::instant_calendar;
use crate::swift_text::{self, Text};

/// What a seam of the platform (a folder, a database, a codec) may fail with: its own error, or
/// a `SyncError`. The core never looks inside, it only passes it on.
pub type SeamError = Box<dyn std::error::Error + Send + Sync>;

pub struct SyncFormat;

impl SyncFormat {
    /// The newest format this build reads and writes.
    pub const CURRENT_VERSION: i64 = 1;
    pub const FILE_PREFIX: &'static str = "journal-";
    pub const FILE_SUFFIX: &'static str = ".json";
    /// The name a file has while it is being written; readers never look at it.
    pub const TEMPORARY_PREFIX: &'static str = ".writing-";

    pub fn file_name(device_id: &str, sequence: i64) -> String {
        let digits = sequence.to_string();
        let padded = "0".repeat(10usize.saturating_sub(digits.chars().count())) + &digits;
        format!("{}{device_id}-{padded}{}", Self::FILE_PREFIX, Self::FILE_SUFFIX)
    }

    /// `None` for a name that is not a journal file (temporary files, strangers).
    ///
    /// A name with anything but ASCII in it is never one: the device id and the digits are ASCII
    /// characters, and a combining mark joins the character before it into another one.
    pub fn parse_file_name(file_name: &str) -> Option<(String, i64)> {
        if !file_name.is_ascii() {
            return None;
        }
        let core = file_name.strip_prefix(Self::FILE_PREFIX)?.strip_suffix(Self::FILE_SUFFIX)?;
        let dash = core.rfind('-')?;
        let device = &core[..dash];
        let digits = &core[dash + 1..];
        if !SyncDevice::is_valid(device) || digits.len() != 10 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some((device.to_string(), digits.parse().ok()?))
    }
}

pub struct SyncDevice;

impl SyncDevice {
    /// Letters, digits and hyphens: it sits inside a file name.
    pub fn is_valid(id: &str) -> bool {
        !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }
}

/// A moment in UTC, `YYYY-MM-DDTHH:MM:SSZ` — the form the database stores. The fixed width makes
/// the text order the time order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SyncInstant {
    pub text: String,
}

impl SyncInstant {
    pub fn new(text: &str) -> Option<SyncInstant> {
        let bytes = text.as_bytes();
        if bytes.len() != 20 {
            return None;
        }
        for (index, byte) in bytes.iter().enumerate() {
            let fits = match index {
                4 | 7 => *byte == b'-',
                10 => *byte == b'T',
                13 | 16 => *byte == b':',
                19 => *byte == b'Z',
                _ => byte.is_ascii_digit(),
            };
            if !fits {
                return None;
            }
        }
        Some(SyncInstant { text: text.to_string() })
    }

    /// The instant as text, to the whole second.
    pub fn from_date(date: Instant) -> SyncInstant {
        SyncInstant { text: instant_calendar::text(date.millis.div_euclid(1000)) }
    }

    /// `None` only for a text that passes the shape check but is no real moment (month 13).
    pub fn date(&self) -> Option<Instant> {
        let bytes = self.text.as_bytes();
        let year_digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
        let rest = &self.text[year_digits..];
        let shape = rest.as_bytes();
        if year_digits < 4 || shape.len() != 16 {
            return None;
        }
        let number = |range: std::ops::Range<usize>| -> Option<i64> {
            let piece = rest.get(range)?;
            if piece.bytes().all(|b| b.is_ascii_digit()) { piece.parse().ok() } else { None }
        };
        if shape[0] != b'-'
            || shape[3] != b'-'
            || shape[6] != b'T'
            || shape[9] != b':'
            || shape[12] != b':'
            || shape[15] != b'Z'
        {
            return None;
        }
        let year: i64 = self.text[..year_digits].parse().ok()?;
        let seconds = instant_calendar::seconds(
            year,
            number(1..3)?,
            number(4..6)?,
            number(7..9)?,
            number(10..12)?,
            number(13..15)?,
        )?;
        Some(Instant::from_seconds(seconds))
    }

    /// The same instant a number of whole seconds later; `self` if the text is no real moment.
    pub fn adding(&self, seconds: i64) -> SyncInstant {
        match self.date() {
            Some(moment) => SyncInstant::from_date(moment.adding_seconds(seconds)),
            None => self.clone(),
        }
    }
}

impl fmt::Display for SyncInstant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// A field value. No floating point exists here on purpose: money is `*_e4` integers.
#[derive(Debug, Clone)]
pub enum SyncValue {
    Null,
    Bool(bool),
    Int(i64),
    String(String),
}

impl SyncValue {
    pub fn string(text: &str) -> SyncValue {
        SyncValue::String(text.to_string())
    }
}

impl PartialEq for SyncValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (SyncValue::Null, SyncValue::Null) => true,
            (SyncValue::Bool(a), SyncValue::Bool(b)) => a == b,
            (SyncValue::Int(a), SyncValue::Int(b)) => a == b,
            (SyncValue::String(a), SyncValue::String(b)) => swift_text::equal(a, b),
            _ => false,
        }
    }
}

impl Eq for SyncValue {}

impl Hash for SyncValue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            SyncValue::Null => 0u8.hash(state),
            SyncValue::Bool(flag) => {
                1u8.hash(state);
                flag.hash(state);
            }
            SyncValue::Int(number) => {
                2u8.hash(state);
                number.hash(state);
            }
            SyncValue::String(text) => {
                3u8.hash(state);
                swift_text::hash(text, state);
            }
        }
    }
}

/// The columns of a row by name. Names compare as Swift strings do, so two names that are one
/// text in another form are one column.
pub type Fields = BTreeMap<Text, SyncValue>;

/// Fields from pairs; a name given twice keeps its first value, as a decoded dictionary does.
pub fn fields<'a>(pairs: impl IntoIterator<Item = (&'a str, SyncValue)>) -> Fields {
    let mut out = Fields::new();
    for (name, value) in pairs {
        out.entry(Text::from(name)).or_insert(value);
    }
    out
}

/// The value of a column, `None` when the row has no such column.
pub fn field<'a>(fields: &'a Fields, name: &str) -> Option<&'a SyncValue> {
    fields.get(&Text::from(name))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncOp {
    Created,
    Updated,
    Deleted,
}

impl SyncOp {
    pub fn raw_value(self) -> &'static str {
        match self {
            SyncOp::Created => "created",
            SyncOp::Updated => "updated",
            SyncOp::Deleted => "deleted",
        }
    }

    pub fn from_raw(text: &str) -> Option<SyncOp> {
        match text {
            "created" => Some(SyncOp::Created),
            "updated" => Some(SyncOp::Updated),
            "deleted" => Some(SyncOp::Deleted),
            _ => None,
        }
    }
}

/// A table and a row id: what a change is about.
#[derive(Debug, Clone, Default)]
pub struct RecordKey {
    pub table: String,
    pub uuid: String,
}

impl RecordKey {
    pub fn new(table: &str, uuid: &str) -> RecordKey {
        RecordKey { table: table.to_string(), uuid: uuid.to_string() }
    }
}

impl PartialEq for RecordKey {
    fn eq(&self, other: &Self) -> bool {
        swift_text::equal(&self.table, &other.table) && swift_text::equal(&self.uuid, &other.uuid)
    }
}

impl Eq for RecordKey {}

impl PartialOrd for RecordKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RecordKey {
    fn cmp(&self, other: &Self) -> Ordering {
        swift_text::order(&self.table, &other.table).then_with(|| swift_text::order(&self.uuid, &other.uuid))
    }
}

impl Hash for RecordKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        swift_text::hash(&self.table, state);
        swift_text::hash(&self.uuid, state);
    }
}

/// A version of a row: when it was made and by whom. Also names the version an edit was made
/// on top of, which is how two edits tell "one followed the other" from "made apart".
#[derive(Debug, Clone)]
pub struct VersionStamp {
    pub updated_at: SyncInstant,
    pub device_id: String,
}

impl VersionStamp {
    pub fn new(updated_at: SyncInstant, device_id: &str) -> VersionStamp {
        VersionStamp { updated_at, device_id: device_id.to_string() }
    }
}

impl PartialEq for VersionStamp {
    fn eq(&self, other: &Self) -> bool {
        self.updated_at == other.updated_at && swift_text::equal(&self.device_id, &other.device_id)
    }
}

impl Eq for VersionStamp {}

impl PartialOrd for VersionStamp {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for VersionStamp {
    fn cmp(&self, other: &Self) -> Ordering {
        swift_text::order(&self.updated_at.text, &other.updated_at.text)
            .then_with(|| swift_text::order(&self.device_id, &other.device_id))
    }
}

impl Hash for VersionStamp {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.updated_at.hash(state);
        swift_text::hash(&self.device_id, state);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncEntry {
    pub table: String,
    pub uuid: String,
    pub op: SyncOp,
    pub fields: Fields,
    pub updated_at: SyncInstant,
    /// The version this edit replaced, if the writer knew it (`None` for a creation).
    pub base: Option<VersionStamp>,
    /// Versions made apart from `base` that this edit settles — the owner's choice in the list of
    /// conflicts. The edit then stands for them too, so none of them is a conflict any more.
    /// Absent in every file written before a conflict was ever settled.
    pub resolves: Option<Vec<VersionStamp>>,
}

impl SyncEntry {
    pub fn new(table: &str, uuid: &str, op: SyncOp, fields: Fields, updated_at: SyncInstant) -> SyncEntry {
        SyncEntry {
            table: table.to_string(),
            uuid: uuid.to_string(),
            op,
            fields,
            updated_at,
            base: None,
            resolves: None,
        }
    }

    pub fn key(&self) -> RecordKey {
        RecordKey::new(&self.table, &self.uuid)
    }

    pub fn is_well_formed(&self) -> bool {
        !self.uuid.is_empty()
            && !self.table.is_empty()
            && self.table.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalFile {
    pub format_version: i64,
    pub device_id: String,
    pub device_name: String,
    pub sequence: i64,
    pub entries: Vec<SyncEntry>,
    /// The newest sealed envelope the writer opens (`SealedPayloadCodec::NEWEST_ENVELOPE`);
    /// absent in every file of a build that only opens the first.
    pub opens_envelope: Option<i64>,
}

impl JournalFile {
    pub fn new(device_id: &str, device_name: &str, sequence: i64, entries: Vec<SyncEntry>) -> JournalFile {
        JournalFile {
            format_version: SyncFormat::CURRENT_VERSION,
            device_id: device_id.to_string(),
            device_name: device_name.to_string(),
            sequence,
            entries,
            opens_envelope: None,
        }
    }

    pub fn name(&self) -> String {
        SyncFormat::file_name(&self.device_id, self.sequence)
    }
}

/// Why a file was refused. Never a crash, never a partial application.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SyncError {
    /// Written by a newer build: update the app. Nothing of the file is used.
    UnsupportedFormatVersion {
        found: i64,
        supported: i64,
    },
    /// Not JSON, cut short, or shaped wrong — a torn or damaged file. Retried next time.
    Malformed,
    /// The name and the content disagree about device or sequence.
    NameMismatch,
    /// A file already applied is now different bytes.
    FileChanged {
        name: String,
    },
    Codec,
    /// A plain (unsealed) file of a device already seen writing sealed ones: only a stranger
    /// with write access to the storage could have put it there. Never applied.
    PlainAfterSealed,
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SyncError::UnsupportedFormatVersion { found, supported } => {
                write!(f, "unsupportedFormatVersion(found: {found}, supported: {supported})")
            }
            SyncError::Malformed => f.write_str("malformed"),
            SyncError::NameMismatch => f.write_str("nameMismatch"),
            SyncError::FileChanged { name } => write!(f, "fileChanged(name: {name})"),
            SyncError::Codec => f.write_str("codec"),
            SyncError::PlainAfterSealed => f.write_str("plainAfterSealed"),
        }
    }
}

impl std::error::Error for SyncError {}

impl SyncError {
    /// The error of a seam, when it is a `SyncError`.
    pub fn of(error: &SeamError) -> Option<&SyncError> {
        error.downcast_ref::<SyncError>()
    }
}

/// Extension point for encryption: the bytes in the file are `codec.encode(json)`. The app
/// supplies a sealed codec with its recovery key; `IdentityCodec` is for legacy files and tests.
pub trait PayloadCodec: Send + Sync {
    fn encode(&self, plain: &[u8]) -> Result<Vec<u8>, SeamError>;
    fn decode(&self, stored: &[u8]) -> Result<Vec<u8>, SeamError>;

    /// The same bound to the name of the file (`SealedPayloadCodec`'s second envelope). A codec
    /// that has nothing to bind it to ignores the name.
    fn encode_named(&self, plain: &[u8], _name: &str) -> Result<Vec<u8>, SeamError> {
        self.encode(plain)
    }

    fn decode_named(&self, stored: &[u8], _name: &str) -> Result<Vec<u8>, SeamError> {
        self.decode(stored)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct IdentityCodec;

impl PayloadCodec for IdentityCodec {
    fn encode(&self, plain: &[u8]) -> Result<Vec<u8>, SeamError> {
        Ok(plain.to_vec())
    }

    fn decode(&self, stored: &[u8]) -> Result<Vec<u8>, SeamError> {
        Ok(stored.to_vec())
    }
}

// MARK: - JSON, as the Swift core's `Codable` writes and reads it

pub(crate) fn value_json(value: &SyncValue) -> JsonValue {
    match value {
        SyncValue::Null => JsonValue::Null,
        SyncValue::Bool(flag) => JsonValue::Bool(*flag),
        SyncValue::Int(number) => JsonValue::int(*number),
        SyncValue::String(text) => JsonValue::string(text),
    }
}

pub(crate) fn fields_json(fields: &Fields) -> JsonValue {
    JsonValue::Object(fields.iter().map(|(name, value)| (name.0.clone(), value_json(value))).collect())
}

pub(crate) fn stamp_json(stamp: &VersionStamp) -> JsonValue {
    JsonValue::object(vec![
        ("deviceId", JsonValue::string(&stamp.device_id)),
        ("updatedAt", JsonValue::string(&stamp.updated_at.text)),
    ])
}

pub(crate) fn stamps_json(stamps: &[VersionStamp]) -> JsonValue {
    JsonValue::Array(stamps.iter().map(stamp_json).collect())
}

fn entry_json(entry: &SyncEntry) -> JsonValue {
    let mut members = vec![
        ("table", JsonValue::string(&entry.table)),
        ("uuid", JsonValue::string(&entry.uuid)),
        ("op", JsonValue::string(entry.op.raw_value())),
        ("fields", fields_json(&entry.fields)),
        ("updatedAt", JsonValue::string(&entry.updated_at.text)),
    ];
    if let Some(base) = &entry.base {
        members.push(("base", stamp_json(base)));
    }
    if let Some(resolves) = &entry.resolves {
        members.push(("resolves", stamps_json(resolves)));
    }
    JsonValue::object(members)
}

pub(crate) fn journal_json(file: &JournalFile) -> JsonValue {
    let mut members = vec![
        ("formatVersion", JsonValue::int(file.format_version)),
        ("deviceId", JsonValue::string(&file.device_id)),
        ("deviceName", JsonValue::string(&file.device_name)),
        ("sequence", JsonValue::int(file.sequence)),
        ("entries", JsonValue::Array(file.entries.iter().map(entry_json).collect())),
    ];
    if let Some(opens) = file.opens_envelope {
        members.push(("opensEnvelope", JsonValue::int(opens)));
    }
    JsonValue::object(members)
}

/// A decoding step that failed; the caller turns it into its own error.
pub(crate) struct Undecodable;

pub(crate) type Decoded<T> = Result<T, Undecodable>;

/// A required member of an object.
pub(crate) fn member<'a>(object: &'a JsonValue, key: &str) -> Decoded<&'a JsonValue> {
    match object {
        JsonValue::Object(_) => object.get(key).ok_or(Undecodable),
        _ => Err(Undecodable),
    }
}

/// An optional member: absent and `null` are both `None`.
pub(crate) fn optional_member<'a>(object: &'a JsonValue, key: &str) -> Decoded<Option<&'a JsonValue>> {
    match object {
        JsonValue::Object(_) => Ok(object.get(key).filter(|value| !matches!(value, JsonValue::Null))),
        _ => Err(Undecodable),
    }
}

pub(crate) fn decode_int(value: &JsonValue) -> Decoded<i64> {
    match value {
        JsonValue::Number(text) => json::int(text).ok_or(Undecodable),
        _ => Err(Undecodable),
    }
}

pub(crate) fn decode_string(value: &JsonValue) -> Decoded<String> {
    match value {
        JsonValue::String(text) => Ok(text.clone()),
        _ => Err(Undecodable),
    }
}

pub(crate) fn decode_array(value: &JsonValue) -> Decoded<&[JsonValue]> {
    match value {
        JsonValue::Array(items) => Ok(items),
        _ => Err(Undecodable),
    }
}

pub(crate) fn decode_value(value: &JsonValue) -> Decoded<SyncValue> {
    match value {
        JsonValue::Null => Ok(SyncValue::Null),
        JsonValue::Bool(flag) => Ok(SyncValue::Bool(*flag)),
        JsonValue::Number(text) => json::int(text).map(SyncValue::Int).ok_or(Undecodable),
        JsonValue::String(text) => Ok(SyncValue::String(text.clone())),
        _ => Err(Undecodable),
    }
}

/// A dictionary keyed by text: a key given twice — or in two forms of one text — keeps its first
/// value, as `JSONDecoder` reads it.
pub(crate) fn decode_fields(value: &JsonValue) -> Decoded<Fields> {
    let JsonValue::Object(members) = value else { return Err(Undecodable) };
    let mut out = Fields::new();
    for (name, item) in members {
        let decoded = decode_value(item)?;
        out.entry(Text(name.clone())).or_insert(decoded);
    }
    Ok(out)
}

pub(crate) fn decode_instant(value: &JsonValue) -> Decoded<SyncInstant> {
    SyncInstant::new(&decode_string(value)?).ok_or(Undecodable)
}

pub(crate) fn decode_stamp(value: &JsonValue) -> Decoded<VersionStamp> {
    let updated_at = decode_instant(member(value, "updatedAt")?)?;
    let device_id = decode_string(member(value, "deviceId")?)?;
    Ok(VersionStamp { updated_at, device_id })
}

pub(crate) fn decode_stamps(value: &JsonValue) -> Decoded<Vec<VersionStamp>> {
    decode_array(value)?.iter().map(decode_stamp).collect()
}

pub(crate) fn decode_op(value: &JsonValue) -> Decoded<SyncOp> {
    SyncOp::from_raw(&decode_string(value)?).ok_or(Undecodable)
}

fn decode_entry(value: &JsonValue) -> Decoded<SyncEntry> {
    Ok(SyncEntry {
        table: decode_string(member(value, "table")?)?,
        uuid: decode_string(member(value, "uuid")?)?,
        op: decode_op(member(value, "op")?)?,
        fields: decode_fields(member(value, "fields")?)?,
        updated_at: decode_instant(member(value, "updatedAt")?)?,
        base: optional_member(value, "base")?.map(decode_stamp).transpose()?,
        resolves: optional_member(value, "resolves")?.map(decode_stamps).transpose()?,
    })
}

fn decode_journal(value: &JsonValue) -> Decoded<JournalFile> {
    Ok(JournalFile {
        format_version: decode_int(member(value, "formatVersion")?)?,
        device_id: decode_string(member(value, "deviceId")?)?,
        device_name: decode_string(member(value, "deviceName")?)?,
        sequence: decode_int(member(value, "sequence")?)?,
        entries: decode_array(member(value, "entries")?)?.iter().map(decode_entry).collect::<Decoded<Vec<_>>>()?,
        opens_envelope: optional_member(value, "opensEnvelope")?.map(decode_int).transpose()?,
    })
}

pub struct JournalCoder;

impl JournalCoder {
    /// The bytes of a file: JSON with sorted keys and slashes as they are, through `codec`.
    pub fn encode(file: &JournalFile, codec: &dyn PayloadCodec) -> Result<Vec<u8>, SeamError> {
        codec.encode(json::compact(&journal_json(file)).as_bytes())
    }

    /// The same sealed to the file's own name, so that it opens under no other.
    pub fn encode_named(file: &JournalFile, codec: &dyn PayloadCodec) -> Result<Vec<u8>, SeamError> {
        codec.encode_named(json::compact(&journal_json(file)).as_bytes(), &file.name())
    }

    /// The file of `data`, or why it is refused.
    pub fn decode(data: &[u8], codec: &dyn PayloadCodec) -> Result<JournalFile, SyncError> {
        let plain = codec.decode(data).map_err(|_| SyncError::Codec)?;
        Self::decode_plain(&plain)
    }

    /// The file of `data` found under `name`, which a file bound to its name must carry.
    pub fn decode_named(data: &[u8], codec: &dyn PayloadCodec, name: &str) -> Result<JournalFile, SyncError> {
        let plain = codec.decode_named(data, name).map_err(|_| SyncError::Codec)?;
        Self::decode_plain(&plain)
    }

    fn decode_plain(plain: &[u8]) -> Result<JournalFile, SyncError> {
        let document = json::parse(&plain).ok_or(SyncError::Malformed)?;
        let version =
            member(&document, "formatVersion").and_then(decode_int).map_err(|Undecodable| SyncError::Malformed)?;
        // A newer file may be shaped differently: refuse by version before reading the rest.
        if version > SyncFormat::CURRENT_VERSION {
            return Err(SyncError::UnsupportedFormatVersion { found: version, supported: SyncFormat::CURRENT_VERSION });
        }
        if version < 1 {
            return Err(SyncError::Malformed);
        }
        let file = decode_journal(&document).map_err(|Undecodable| SyncError::Malformed)?;
        if !SyncDevice::is_valid(&file.device_id)
            || file.sequence < 0
            || !file.entries.iter().all(SyncEntry::is_well_formed)
        {
            return Err(SyncError::Malformed);
        }
        Ok(file)
    }
}
