//! What this device does with a row once every version of it is known.
//!
//! The rule of the owner's own book: a version made apart from one of mine never overwrites
//! mine. It waits in the list of conflicts until I choose, and nothing of it reaches the sums
//! meanwhile. A version that was made *on top of* mine (it names mine as its base, or settles
//! it) is the next version of the row, not a conflict, and is taken.

use std::collections::BTreeSet;

use crate::swift_text::{self, Text};
use crate::sync_format::{RecordKey, SyncOp, VersionStamp};
use crate::sync_state::{RecordVersion, ResolvedRecord, SyncState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncDisposition {
    /// Every version that is not superseded is mine: nothing to take.
    KeepLocal,
    /// No version of mine stands apart from the winner: take the winner.
    ApplyWinner,
    /// A version of mine and a version of another device were made apart: take neither.
    Conflict,
}

impl ResolvedRecord {
    /// The versions made apart that still wait for the owner's choice, latest first.
    ///
    /// A delete against an edit is no choice of the owner: the later of the two stands. A delete
    /// that is the winner was made after every edit made apart from it, so the row stays deleted
    /// and those edits are only history; an edit that is the winner was made after the deletes
    /// made apart from it, so it brings the row back. Two edits made apart still wait.
    pub fn contested(&self) -> Vec<RecordVersion> {
        if self.winner.op == SyncOp::Deleted {
            return Vec::new();
        }
        self.conflicts.iter().filter(|version| version.op != SyncOp::Deleted).cloned().collect()
    }

    /// The versions nothing builds on that still count: the winner and the contested ones.
    pub fn heads(&self) -> Vec<RecordVersion> {
        let mut heads = vec![self.winner.clone()];
        heads.extend(self.contested());
        heads
    }

    pub fn disposition(&self, own_device_id: &str) -> SyncDisposition {
        let heads = self.heads();
        let mine = heads.iter().any(|version| swift_text::equal(&version.stamp.device_id, own_device_id));
        let theirs = heads.iter().any(|version| !swift_text::equal(&version.stamp.device_id, own_device_id));
        if !theirs {
            return SyncDisposition::KeepLocal;
        }
        if mine { SyncDisposition::Conflict } else { SyncDisposition::ApplyWinner }
    }
}

/// A row on which two devices made different versions apart from each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceConflict {
    pub key: RecordKey,
    /// My latest version of it.
    pub mine: RecordVersion,
    /// The latest version of another device.
    pub theirs: RecordVersion,
    /// Every version of both sides that is still not settled, to be settled by one choice.
    pub unsettled: Vec<VersionStamp>,
    /// The names of the fields on which the two versions differ, sorted. A delete counts as
    /// differing in every field the other side has.
    pub differing_fields: Vec<String>,
}

impl DeviceConflict {
    pub fn differing(a: &RecordVersion, b: &RecordVersion) -> Vec<String> {
        // One name for two spellings of it: the first seen stays, as in a Swift set (a collected
        // `BTreeSet` would keep the last).
        let mut names: BTreeSet<&Text> = BTreeSet::new();
        for name in a.fields.keys().chain(b.fields.keys()) {
            names.insert(name);
        }
        let mut out: BTreeSet<Text> =
            names.into_iter().filter(|name| a.fields.get(*name) != b.fields.get(*name)).cloned().collect();
        if (a.op == SyncOp::Deleted) != (b.op == SyncOp::Deleted) {
            out.insert(Text::from("deleted"));
        }
        out.into_iter().map(|name| name.0).collect()
    }
}

impl SyncState {
    /// The rows waiting for the owner's choice on this device, in key order.
    pub fn open_conflicts(&self, own_device_id: &str) -> Vec<DeviceConflict> {
        self.versions
            .keys()
            .filter_map(|key| {
                let record = self.resolve(key)?;
                if record.disposition(own_device_id) != SyncDisposition::Conflict {
                    return None;
                }
                let heads = record.heads();
                let mine = heads.iter().find(|v| swift_text::equal(&v.stamp.device_id, own_device_id))?.clone();
                let theirs = heads.iter().find(|v| !swift_text::equal(&v.stamp.device_id, own_device_id))?.clone();
                let differing_fields = DeviceConflict::differing(&mine, &theirs);
                Some(DeviceConflict {
                    key: key.clone(),
                    mine,
                    theirs,
                    unsettled: heads.iter().map(|v| v.stamp.clone()).collect(),
                    differing_fields,
                })
            })
            .collect()
    }
}
