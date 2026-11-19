//! Port of CoreKit/Model/CategoryFeedback.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The owner's choice of a category for a part the model had an answer for, as
/// `category_feedback` keeps it.
///
/// A choice that differs from what the model offered first is a correction. The part itself
/// carries the chosen category and is what the model learns from; this row keeps what the
/// part does not: what the model offered and how sure it was when it offered it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryFeedback {
    pub id: Uuid,
    /// The words the model was asked about — the same text it is taught with.
    pub text: String,
    /// What the model offered first. `nil` once that category has been deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predicted_category_id: Option<Uuid>,
    /// What the owner filed the part under. `nil` once that category has been deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_category_id: Option<Uuid>,
    /// The part the choice was made for: its operation holds everything else the model was
    /// asked, so nothing of it is copied here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_id: Option<Uuid>,
    /// How sure the model was of what it offered first, in basis points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence_bp: Option<i64>,
    pub at: Instant,
}

impl Default for CategoryFeedback {
    fn default() -> Self {
        CategoryFeedback {
            id: Uuid::new_v4(),
            text: Default::default(),
            predicted_category_id: Default::default(),
            chosen_category_id: Default::default(),
            part_id: Default::default(),
            confidence_bp: Default::default(),
            at: Default::default(),
        }
    }
}

impl CategoryFeedback {
    pub fn overrules_the_model(&self) -> bool {
        self.chosen_category_id != self.predicted_category_id
    }
}
