//! Port of CoreKit/Model/Scenario.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A saved «what if» scenario (`scenarios`). The database keeps the changes it makes
/// (`specJSON`) and the numbers it was last worked out against (`baselineJSON`) as opaque
/// text; the planning reads and writes them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    pub id: Uuid,
    pub name: String,
    /// The place the owner dragged it to; 0 everywhere means by name.
    pub sort: i64,
    #[serde(rename = "specJSON")]
    pub spec_json: String,
    /// Empty until the scenario is first worked out.
    #[serde(rename = "baselineJSON")]
    pub baseline_json: String,
    pub created_at: Instant,
    pub updated_at: Instant,
    /// Set when the scenario is deleted; the row stays, so ⌘Z brings it back whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<Instant>,
}

impl Default for Scenario {
    fn default() -> Self {
        Scenario {
            id: Uuid::new_v4(),
            name: Default::default(),
            sort: 0,
            spec_json: Default::default(),
            baseline_json: String::new(),
            created_at: Instant::now(),
            updated_at: Default::default(),
            deleted_at: None,
        }
    }
}

impl Scenario {
    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }
}
