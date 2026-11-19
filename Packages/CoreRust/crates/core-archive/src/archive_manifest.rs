//! The paths a transfer archive is made of, and its `manifest.json`: what the archive is, when
//! it was written and what has to be inside it.

use std::collections::BTreeMap;

use core_kit::DateOnly;

use crate::json::{self, JsonValue};

/// The paths are part of the format: the future Windows build and anyone opening the container
/// by hand rely on them.
pub mod archive_paths {
    pub const MANIFEST: &str = "manifest.json";
    pub const DATABASE: &str = "data/database.sqlite";
    pub const SETTINGS: &str = "settings.json";
    pub const CSV_DIRECTORY: &str = "data/csv/";

    /// `data/csv/transactions.csv` for the table `transactions`.
    pub fn csv(table: &str) -> String {
        format!("{CSV_DIRECTORY}{table}.csv")
    }

    /// The table name behind a `data/csv/…` path, or `None` for anything else. A table is a
    /// name, never a path: one with a separator in it, or one of dots only, is no table, so a
    /// file of `data/csv/../x.csv` can never be taken for the table `../x` by whatever uses it.
    pub fn table_for_csv_path(path: &str) -> Option<String> {
        let rest = path.strip_prefix(CSV_DIRECTORY)?;
        let table = rest.strip_suffix(".csv")?;
        if table.is_empty() || table.contains('/') || table.contains('\\') || table.chars().all(|c| c == '.') {
            return None;
        }
        Some(table.to_string())
    }
}

/// Bumped when the layout of the container changes in a way older builds cannot read.
pub const CURRENT_FORMAT_VERSION: i64 = 1;

/// Field names are the format. They are spelled out here rather than derived, so renaming a
/// field can never silently change the file an older build has to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveManifest {
    /// Version of the archive layout, not of the application.
    pub format_version: i64,
    /// Marketing version of the application that wrote the archive, for diagnostics.
    pub app_version: String,
    /// Version of the database schema inside `data/database.sqlite`.
    pub schema_version: i64,
    /// The day the archive was written; the time of day is deliberately not recorded.
    pub created_at: DateOnly,
    /// Where it was written: "macOS", later "Windows". Supplied by the caller — the core never
    /// asks the operating system anything.
    pub platform: String,
    /// Row count per table, checked on import against the CSV files in the container.
    pub row_counts: BTreeMap<String, i64>,
    /// Lower-case SHA-256 hex digest per path, for every file except `manifest.json`.
    pub checksums: BTreeMap<String, String>,
}

/// Why `manifest.json` did not decode: which of its fields, and what was wrong with it. Only the
/// names the format defines are given, never a value or a key of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable {
    /// A top-level field of the manifest (`schemaVersion`, `rowCounts`, …), or `manifest` for
    /// the text as a whole.
    pub field: String,
    pub problem: Problem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Not JSON, or not a JSON object.
    NotJson,
    /// The field is not there.
    Missing,
    /// The field is `null`.
    Null,
    /// The field holds another type, a string for a number for instance.
    WrongType,
    /// The field has the right type and a value that does not parse, a date for instance.
    Malformed,
}

impl Problem {
    /// The raw value of the Swift core.
    pub fn raw_value(self) -> &'static str {
        match self {
            Problem::NotJson => "notJSON",
            Problem::Missing => "missing",
            Problem::Null => "null",
            Problem::WrongType => "wrongType",
            Problem::Malformed => "malformed",
        }
    }
}

impl Unreadable {
    /// The field named when the text as a whole is at fault.
    pub const WHOLE_MANIFEST: &'static str = "manifest";

    fn new(field: &str, problem: Problem) -> Self {
        Unreadable { field: field.to_string(), problem }
    }

    fn whole() -> Self {
        Self::new(Self::WHOLE_MANIFEST, Problem::NotJson)
    }
}

/// A field read as `JSONDecoder` reads it. A number that is no `Int` fails as `JSONDecoder`
/// fails on it: as data that is corrupted with no field named — the text as a whole.
fn field<'a>(object: &'a JsonValue, key: &str) -> Result<&'a JsonValue, Unreadable> {
    match object.get(key) {
        None => Err(Unreadable::new(key, Problem::Missing)),
        Some(JsonValue::Null) => Err(Unreadable::new(key, Problem::Null)),
        Some(value) => Ok(value),
    }
}

fn int_value(value: &JsonValue, key: &str) -> Result<i64, Unreadable> {
    match value {
        JsonValue::Number(text) => json::int(text).ok_or_else(Unreadable::whole),
        JsonValue::Null => Err(Unreadable::new(key, Problem::Null)),
        _ => Err(Unreadable::new(key, Problem::WrongType)),
    }
}

fn string_value(value: &JsonValue, key: &str) -> Result<String, Unreadable> {
    match value {
        JsonValue::String(text) => Ok(text.clone()),
        JsonValue::Null => Err(Unreadable::new(key, Problem::Null)),
        _ => Err(Unreadable::new(key, Problem::WrongType)),
    }
}

/// The members of a dictionary field, the first of a repeated key winning.
fn members<'a>(value: &'a JsonValue, key: &str) -> Result<Vec<(&'a String, &'a JsonValue)>, Unreadable> {
    let JsonValue::Object(list) = value else {
        return Err(Unreadable::new(key, Problem::WrongType));
    };
    let mut seen = std::collections::BTreeSet::new();
    Ok(list.iter().filter(|(name, _)| seen.insert(name.as_str())).map(|(name, item)| (name, item)).collect())
}

impl ArchiveManifest {
    /// A manifest of the current format version.
    pub fn new(
        app_version: &str,
        schema_version: i64,
        created_at: DateOnly,
        platform: &str,
        row_counts: BTreeMap<String, i64>,
        checksums: BTreeMap<String, String>,
    ) -> Self {
        ArchiveManifest {
            format_version: CURRENT_FORMAT_VERSION,
            app_version: app_version.to_string(),
            schema_version,
            created_at,
            platform: platform.to_string(),
            row_counts,
            checksums,
        }
    }

    /// The manifest as a JSON value.
    pub fn json(&self) -> JsonValue {
        JsonValue::object(vec![
            ("appVersion", JsonValue::string(&self.app_version)),
            (
                "checksums",
                JsonValue::Object(self.checksums.iter().map(|(k, v)| (k.clone(), JsonValue::string(v))).collect()),
            ),
            ("createdAt", JsonValue::String(self.created_at.iso())),
            ("formatVersion", JsonValue::int(self.format_version)),
            ("platform", JsonValue::string(&self.platform)),
            (
                "rowCounts",
                JsonValue::Object(self.row_counts.iter().map(|(k, v)| (k.clone(), JsonValue::int(*v))).collect()),
            ),
            ("schemaVersion", JsonValue::int(self.schema_version)),
        ])
    }

    /// Stable bytes: keys are sorted and slashes are not escaped, so two exports of the same
    /// data are byte-identical and the file stays readable in a text editor.
    pub fn encoded(&self) -> Vec<u8> {
        json::pretty(&self.json()).into_bytes()
    }

    /// The manifest, or the field that did not decode and why — in the order `JSONDecoder`
    /// meets them, so the same file names the same field.
    pub fn decode(data: &[u8]) -> Result<ArchiveManifest, Unreadable> {
        let document = json::parse(data).ok_or_else(Unreadable::whole)?;
        if !matches!(document, JsonValue::Object(_)) {
            return Err(Unreadable::whole());
        }
        let format_version = int_value(field(&document, "formatVersion")?, "formatVersion")?;
        let app_version = string_value(field(&document, "appVersion")?, "appVersion")?;
        let schema_version = int_value(field(&document, "schemaVersion")?, "schemaVersion")?;
        let created_text = string_value(field(&document, "createdAt")?, "createdAt")?;
        let created_at =
            DateOnly::from_iso(&created_text).ok_or_else(|| Unreadable::new("createdAt", Problem::Malformed))?;
        let platform = string_value(field(&document, "platform")?, "platform")?;
        let mut row_counts = BTreeMap::new();
        for (name, value) in members(field(&document, "rowCounts")?, "rowCounts")? {
            row_counts.insert(name.clone(), int_value(value, "rowCounts")?);
        }
        let mut checksums = BTreeMap::new();
        for (name, value) in members(field(&document, "checksums")?, "checksums")? {
            checksums.insert(name.clone(), string_value(value, "checksums")?);
        }
        Ok(ArchiveManifest { format_version, app_version, schema_version, created_at, platform, row_counts, checksums })
    }
}
