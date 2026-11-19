//! What the model is allowed to learn from.
//!
//! Parts of system categories are never learned from. Nor is an operation the application wrote
//! itself — it is not the owner filing anything — and a category the model itself filled in is
//! not evidence either: learning from its own guesses is how one confident mistake becomes a
//! habit within a week.

use core_archive::sha256;
use core_kit::Uuid;
use core_kit::model::{CategorySource, SystemRole};

use crate::category_example::{CategoryExample, CategoryQuery};
use crate::category_features;

/// One part, as much of it as the rule needs to judge.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Row {
    pub part_id: Uuid,
    pub category_id: Option<Uuid>,
    /// The role of the category or of its root, if either is one of the app's own.
    pub system_role: Option<SystemRole>,
    /// Where the category came from. What the model itself filled in is not evidence.
    pub category_source: CategorySource,
    /// The operation's `external_id`: the app writes one on everything it creates itself.
    pub external_id: Option<String>,
    /// The operation was deleted (kept in the table with a date).
    pub is_deleted: bool,
    pub query: CategoryQuery,
}

/// Whether this part is one the owner filed themselves.
pub fn is_labelled(row: &Row) -> bool {
    if row.is_deleted || row.category_id.is_none() {
        return false;
    }
    if row.system_role.is_some() {
        return false;
    }
    if row.category_source == CategorySource::Model || row.category_source == CategorySource::System {
        return false;
    }
    // `sched:`, `reimb:`, `reconcile:` — the app's own handwriting.
    row.external_id.is_none()
}

pub fn examples(rows: &[Row]) -> Vec<CategoryExample> {
    rows.iter()
        .filter(|row| is_labelled(row))
        .filter_map(|row| {
            row.category_id.map(|category_id| CategoryExample {
                query: row.query.clone(),
                part_id: row.part_id,
                category_id,
            })
        })
        .collect()
}

/// What the model was trained on, in a form that can be compared without keeping the examples:
/// each example with everything the model reads from it — the category, the day its weight comes
/// from, its feature keys and its exact key — as a digest, never the words.
pub fn fingerprint(examples: &[CategoryExample]) -> String {
    let mut parts: Vec<String> = examples
        .iter()
        .map(|example| {
            let mut learned = vec![example.query.exact_key().unwrap_or_default()];
            learned.extend(example.query.feature_keys());
            format!(
                "{}:{}:{}:{}",
                example.part_id.uuid_string(),
                example.category_id.uuid_string(),
                example.query.day.iso(),
                sha256::hex_digest_text(&learned.join("\u{1F}"))
            )
        })
        .collect();
    parts.sort();
    format!("{}:{}:{}", examples.len(), category_features::VERSION, sha256::hex_digest_text(&parts.join("\n")))
}
