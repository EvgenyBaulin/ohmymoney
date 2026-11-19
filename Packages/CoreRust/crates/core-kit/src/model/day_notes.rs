//! Port of CoreKit/Model/DayNotes.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A note on a day of the calendar, «12 октября — день рождения мамы» (`day_notes`). One note
/// per day; an empty text is no note, so writing one deletes it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayNote {
    pub id: Uuid,
    pub day: DateOnly,
    pub text: String,
    pub created_at: Instant,
    pub updated_at: Instant,
}

impl Default for DayNote {
    fn default() -> Self {
        DayNote {
            id: Uuid::new_v4(),
            day: Default::default(),
            text: Default::default(),
            created_at: Instant::now(),
            updated_at: Instant::now(),
        }
    }
}

/// Where the notes of days are kept: their table and their file of the export.
pub struct DayNoteStorage;

impl DayNoteStorage {
    pub const TABLE: &'static str = "day_notes";
    pub const CSV: &'static str = "day_notes.csv";
}

impl DayNote {
    pub const MAX_LENGTH: usize = 500;

    pub fn new(day: DateOnly, note: &str, created_at: Instant, updated_at: Option<Instant>) -> Self {
        DayNote {
            id: Uuid::new_v4(),
            day,
            text: note.to_string(),
            created_at,
            updated_at: updated_at.unwrap_or(created_at),
        }
    }

    /// The note trimmed and cut to its longest; `None` when nothing is left.
    pub fn clean(note: &str) -> Option<String> {
        let trimmed = text::trimmed(note);
        if trimmed.is_empty() {
            return None;
        }
        Some(text::prefix(trimmed, Self::MAX_LENGTH))
    }

    pub fn cleaned(day: DateOnly, note: &str, updated_at: Instant) -> Option<DayNote> {
        Self::clean(note).map(|clean| DayNote::new(day, &clean, updated_at, Some(updated_at)))
    }
}
