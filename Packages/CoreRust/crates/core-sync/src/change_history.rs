//! The change journal a database keeps for ever (`sync_history`) and the history of an
//! operation read from it.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::swift_text::{self, Text};
use crate::sync_format::{Fields, RecordKey, SyncInstant, SyncOp, SyncValue, field};
use crate::sync_state::SyncState;

/// One line of the change journal a database keeps for ever (`sync_history`): a row as it stood
/// after one change, when, and on which device. The whole row, never a diff, the way a journal
/// file carries it, so the history of a row reads without anything else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeRecord {
    /// The order of the journal on this device; ties of the same second keep it.
    pub seq: i64,
    pub key: RecordKey,
    pub op: SyncOp,
    pub at: SyncInstant,
    pub device_id: String,
    /// The name the device had when the change was made; empty when nobody knew it.
    pub device_name: String,
    pub fields: Fields,
}

impl ChangeRecord {
    pub fn is_deleted(&self) -> bool {
        self.op == SyncOp::Deleted || ChangeHistory::is_soft_deleted(&self.fields)
    }
}

/// What the history tab of an operation shows: the changes of the operation and of its parts,
/// one event per device and second, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEvent {
    pub kind: HistoryEventKind,
    pub at: SyncInstant,
    pub device_id: String,
    pub device_name: String,
    pub changes: Vec<FieldChange>,
    /// The first journal line of the event: a stable id for a list.
    pub id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HistoryEventKind {
    Created,
    Edited,
    Deleted,
    /// Deleted before, back now (an undo, or an edit of another device made after the delete).
    Restored,
}

/// One field that changed: of the operation itself, or of one of its parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChange {
    pub scope: FieldChangeScope,
    /// The column; empty for `PartAdded` and `PartRemoved`.
    pub field: String,
    pub change: Change,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldChangeScope {
    Operation,
    Part(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Value {
        before: SyncValue,
        after: SyncValue,
    },
    /// A part that appeared (a split, a new part); its fields are `after`.
    PartAdded,
    PartRemoved,
}

pub struct ChangeHistory;

impl ChangeHistory {
    /// The tables an operation is made of.
    pub const OPERATION_TABLE: &'static str = "transactions";
    pub const PART_TABLE: &'static str = "transaction_parts";
    pub const PART_OWNER_FIELD: &'static str = "transaction_id";

    /// Columns that change with every write and tell the owner nothing: never shown as a change.
    pub const BOOKKEEPING_FIELDS: [&'static str; 3] = ["updated_at", "created_at", "deleted_at"];

    /// A row whose `deleted_at` holds a moment is deleted, whatever the op of its line says.
    pub fn is_soft_deleted(fields: &Fields) -> bool {
        matches!(field(fields, "deleted_at"), Some(SyncValue::String(_)))
    }

    /// What a new line of the journal says about a row that changed, or `None` when there is
    /// nothing to write: the row stands exactly as the last line of it says (a save that changed
    /// nothing, a trigger fired twice). `current` is the row now, `None` when it is gone.
    pub fn op(current: Option<&Fields>, last: Option<&ChangeRecord>) -> Option<SyncOp> {
        let Some(current) = current else {
            if let Some(last) = last
                && last.op == SyncOp::Deleted
                && last.fields.is_empty()
            {
                return None;
            }
            return last.map(|_| SyncOp::Deleted);
        };
        if let Some(last) = last
            && last.fields == *current
            && !(last.op == SyncOp::Deleted && !Self::is_soft_deleted(current))
        {
            return None;
        }
        if Self::is_soft_deleted(current) {
            return Some(SyncOp::Deleted);
        }
        Some(if last.is_none() { SyncOp::Created } else { SyncOp::Updated })
    }

    fn is_table(key: &RecordKey, table: &str) -> bool {
        swift_text::equal(&key.table, table)
    }

    /// The history of one operation from the journal: its own lines and the lines of every row
    /// that was a part of it at any time, newest event first. Lines of other rows are ignored.
    pub fn events(operation_id: &str, records: &[ChangeRecord]) -> Vec<HistoryEvent> {
        let owner = SyncValue::string(operation_id);
        let part_ids: HashSet<Text> = records
            .iter()
            .filter(|r| {
                Self::is_table(&r.key, Self::PART_TABLE) && field(&r.fields, Self::PART_OWNER_FIELD) == Some(&owner)
            })
            .map(|r| Text::from(r.key.uuid.as_str()))
            .collect();
        let mut relevant: Vec<&ChangeRecord> = records
            .iter()
            .filter(|r| {
                (Self::is_table(&r.key, Self::OPERATION_TABLE) && swift_text::equal(&r.key.uuid, operation_id))
                    || (Self::is_table(&r.key, Self::PART_TABLE) && part_ids.contains(&Text::from(r.key.uuid.as_str())))
            })
            .collect();
        relevant.sort_by(|a, b| a.at.cmp(&b.at).then(a.seq.cmp(&b.seq)));

        let mut last: HashMap<RecordKey, &ChangeRecord> = HashMap::new();
        let mut events: Vec<HistoryEvent> = Vec::new();
        for record in relevant {
            let previous = last.insert(record.key.clone(), record);
            let scope = if Self::is_table(&record.key, Self::OPERATION_TABLE) {
                FieldChangeScope::Operation
            } else {
                FieldChangeScope::Part(record.key.uuid.clone())
            };
            let mut changes: Vec<FieldChange> = Vec::new();
            let mut kind: Option<HistoryEventKind> = None;
            match &scope {
                FieldChangeScope::Operation => {
                    match previous {
                        None => {
                            kind = Some(if record.is_deleted() {
                                HistoryEventKind::Deleted
                            } else {
                                HistoryEventKind::Created
                            });
                        }
                        Some(previous) if previous.is_deleted() != record.is_deleted() => {
                            kind = Some(if record.is_deleted() {
                                HistoryEventKind::Deleted
                            } else {
                                HistoryEventKind::Restored
                            });
                        }
                        Some(_) => {}
                    }
                    if let Some(previous) = previous
                        && !record.is_deleted()
                    {
                        changes = Self::diff(&previous.fields, &record.fields, &scope);
                    }
                }
                FieldChangeScope::Part(_) => {
                    let was_live = previous.is_some_and(|p| !p.is_deleted());
                    if record.is_deleted() {
                        if was_live {
                            changes = vec![FieldChange {
                                scope: scope.clone(),
                                field: String::new(),
                                change: Change::PartRemoved,
                            }];
                        }
                    } else if !was_live {
                        changes =
                            vec![FieldChange { scope: scope.clone(), field: String::new(), change: Change::PartAdded }];
                    } else if let Some(previous) = previous {
                        changes = Self::diff(&previous.fields, &record.fields, &scope);
                    }
                }
            }
            if kind.is_none() && changes.is_empty() {
                continue;
            }
            if let Some(open) = events.last_mut()
                && swift_text::equal(&open.device_id, &record.device_id)
                && open.at == record.at
            {
                open.changes.extend(changes);
                if let Some(kind) = kind
                    && open.kind == HistoryEventKind::Edited
                {
                    open.kind = kind;
                }
            } else {
                events.push(HistoryEvent {
                    kind: kind.unwrap_or(HistoryEventKind::Edited),
                    at: record.at.clone(),
                    device_id: record.device_id.clone(),
                    device_name: record.device_name.clone(),
                    changes,
                    id: record.seq,
                });
            }
        }
        // The lines of a new operation's parts come in the same second: they make it, they are not
        // edits of it.
        for event in &mut events {
            if event.kind == HistoryEventKind::Created {
                event.changes.clear();
            }
        }
        events.reverse();
        events
    }

    /// The fields that differ, bookkeeping columns left out, by name.
    pub fn diff(before: &Fields, after: &Fields, scope: &FieldChangeScope) -> Vec<FieldChange> {
        let bookkeeping: BTreeSet<Text> = Self::BOOKKEEPING_FIELDS.iter().map(|name| Text::from(*name)).collect();
        // One name for two spellings of it: the first seen stays, as in a Swift set (a collected
        // `BTreeSet` would keep the last).
        let mut names: BTreeSet<&Text> = BTreeSet::new();
        for name in before.keys().chain(after.keys()) {
            if !bookkeeping.contains(name) {
                names.insert(name);
            }
        }
        names
            .into_iter()
            .filter_map(|name| {
                let old = before.get(name).cloned().unwrap_or(SyncValue::Null);
                let new = after.get(name).cloned().unwrap_or(SyncValue::Null);
                if old == new {
                    return None;
                }
                Some(FieldChange {
                    scope: scope.clone(),
                    field: name.0.clone(),
                    change: Change::Value { before: old, after: new },
                })
            })
            .collect()
    }

    /// The journal lines a database that kept no journal of its own can start from: every
    /// version of every row the exchange has seen, in the order the exchange weighs them, each
    /// device named as its newest file names it.
    pub fn records(state: &SyncState) -> Vec<ChangeRecord> {
        let mut out: Vec<ChangeRecord> = Vec::new();
        for key in state.keys() {
            for version in state.versions_of(&key) {
                out.push(ChangeRecord {
                    seq: 0,
                    key: key.clone(),
                    op: version.op,
                    at: version.stamp.updated_at.clone(),
                    device_name: state.device_name(&version.stamp.device_id).unwrap_or_default(),
                    device_id: version.stamp.device_id,
                    fields: version.fields,
                });
            }
        }
        out.sort_by(|a, b| {
            a.at.cmp(&b.at).then_with(|| swift_text::order(&a.device_id, &b.device_id)).then_with(|| a.key.cmp(&b.key))
        });
        for (index, record) in out.iter_mut().enumerate() {
            record.seq = index as i64 + 1;
        }
        out
    }
}
