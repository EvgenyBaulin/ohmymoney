//! What the move remembers between files, in the settings table: how each layout of columns was
//! mapped, and which category and account each name of the other application went to.

use std::collections::BTreeMap;

use core_kit::Uuid;

use super::migration_columns::MigrationMapping;

pub const MAPPINGS_KEY: &str = "migration.mappings";
pub const CATEGORY_MAP_KEY: &str = "migration.categoryMap";
pub const ACCOUNT_MAP_KEY: &str = "migration.accountMap";

pub fn mappings(text: Option<&str>) -> BTreeMap<String, MigrationMapping> {
    text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
}

/// The ids of a stored map; an entry that is no id is left out.
pub fn ids(text: Option<&str>) -> BTreeMap<String, Uuid> {
    let raw: BTreeMap<String, String> = text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
    raw.into_iter().filter_map(|(key, value)| Uuid::parse(&value).map(|id| (key, id))).collect()
}

/// Sorted-key JSON, the way the Swift side writes it (slashes escaped).
fn encode<T: serde::Serialize>(value: &T) -> String {
    core_kit::kit::swift_json::sorted_text(value).unwrap_or_else(|| "{}".to_string())
}

pub fn mappings_text(mappings: &BTreeMap<String, MigrationMapping>) -> String {
    encode(mappings)
}

pub fn ids_text(ids: &BTreeMap<String, Uuid>) -> String {
    let raw: BTreeMap<&String, String> = ids.iter().map(|(key, id)| (key, id.uuid_string())).collect();
    encode(&raw)
}
