//! Port of CoreKit/Model/QuickEntryRecords.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The notes of the days, one per day.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct DayNotes {
    by_day: BTreeMap<DateOnly, DayNote>,
}

/// «Запишу потом»: a line the owner could not finish now.
/// It is its own thing, not an operation — it does not enter any figure until it is turned
/// into an operation, and then it is gone from here.
///
/// Stored form: table `pending_drafts`, columns `id`, `text`, `created_at`, `resolved_at`
/// (UTC strings; `resolved_at` empty while it waits).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDraft {
    pub id: Uuid,
    pub text: String,
    pub created_at: Instant,
    /// Written as an operation, or thrown away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_at: Option<Instant>,
}

impl Default for PendingDraft {
    fn default() -> Self {
        PendingDraft {
            id: Default::default(),
            text: Default::default(),
            created_at: Default::default(),
            resolved_at: Default::default(),
        }
    }
}

impl DayNotes {
    /// The notes by day; of two notes of one day the one changed later stays.
    pub fn new(notes: Vec<DayNote>) -> Self {
        let mut by_day: BTreeMap<DateOnly, DayNote> = BTreeMap::new();
        for note in notes {
            match by_day.get(&note.day) {
                Some(kept) if kept.updated_at >= note.updated_at => {}
                _ => {
                    by_day.insert(note.day, note);
                }
            }
        }
        DayNotes { by_day }
    }

    pub fn get(&self, day: DateOnly) -> Option<&DayNote> {
        self.by_day.get(&day)
    }

    /// The note of a day written or rewritten; an empty text takes it away.
    pub fn set(&mut self, value: &str, day: DateOnly, now: Instant) -> Option<DayNote> {
        let Some(clean) = DayNote::clean(value) else {
            self.by_day.remove(&day);
            return None;
        };
        let old = self.by_day.get(&day);
        let note = DayNote {
            id: old.map(|o| o.id).unwrap_or_else(Uuid::new_v4),
            day,
            text: clean,
            created_at: old.map(|o| o.created_at).unwrap_or(now),
            updated_at: now,
        };
        self.by_day.insert(day, note.clone());
        Some(note)
    }

    pub fn notes_in(&self, first: DateOnly, last: DateOnly) -> Vec<DayNote> {
        self.by_day.range(first..=last).map(|(_, note)| note.clone()).collect()
    }

    pub fn all(&self) -> Vec<DayNote> {
        self.by_day.values().cloned().collect()
    }
}

impl PendingDraft {
    pub const TABLE_NAME: &'static str = "pending_drafts";
    pub const CSV_COLUMNS: [&'static str; 4] = ["id", "text", "created_at", "resolved_at"];
    pub const MAX_LENGTH: usize = 2_000;

    /// A line kept to be written later; `None` for nothing but spaces.
    pub fn new(id: Uuid, value: &str, created_at: Instant, resolved_at: Option<Instant>) -> Option<Self> {
        let trimmed = text::trimmed(value);
        if trimmed.is_empty() {
            return None;
        }
        Some(PendingDraft { id, text: text::prefix(trimmed, Self::MAX_LENGTH), created_at, resolved_at })
    }

    pub fn is_waiting(&self) -> bool {
        self.resolved_at.is_none()
    }
}
