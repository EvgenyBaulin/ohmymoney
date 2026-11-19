//! The files attached to records: their names (the SHA-256 of the content), their place in a
//! transfer archive, and the rules of keeping them.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::model::{AttachedFile, AttachmentKind, AttachmentOwnerKind, AttachmentSettings, Transaction};
use core_kit::{CalendarContext, Instant, Uuid};

use crate::archive_opener::OpenedArchive;
use crate::sha256::{self, Sha256};
use crate::zip_writer;

/// The name of a file in the folder of attachments: the SHA-256 of its content, as 64
/// lower-case hex characters. The same content has the same name, so a file attached twice is
/// kept once.
pub mod attachment_hash {
    use super::*;

    pub const HEX_LENGTH: usize = 64;

    /// Whether `text` is a digest: exactly 64 hex digits, in either case.
    pub fn is_valid(text: &str) -> bool {
        text.len() == HEX_LENGTH && text.bytes().all(|b| b.is_ascii_hexdigit())
    }

    /// The digest of bytes held in memory.
    pub fn hex_digest(data: &[u8]) -> String {
        sha256::hex_digest(data)
    }

    /// `aa/bb/<hash>`: two levels of 256 folders keep any one folder small however many files
    /// there are. `None` for a text that is not a digest, so a path is never built from one.
    pub fn relative_path(hash: &str) -> Option<String> {
        if !is_valid(hash) {
            return None;
        }
        let lower = hash.to_ascii_lowercase();
        Some(format!("{}/{}/{}", &lower[..2], &lower[2..4], lower))
    }

    /// The digest a relative path `aa/bb/<hash>` names, only if the folders match the digest.
    pub fn hash_for_relative_path(path: &str) -> Option<String> {
        let parts: Vec<&str> = path.split('/').collect();
        if parts.len() != 3 || !is_valid(parts[2]) {
            return None;
        }
        let hash = parts[2].to_ascii_lowercase();
        if parts[0] != &hash[..2] || parts[1] != &hash[2..4] {
            return None;
        }
        Some(hash)
    }

    /// A hasher for content that arrives in pieces, so a file of any size is hashed without
    /// being held in memory.
    #[derive(Clone, Default)]
    pub struct Stream {
        sha: Sha256,
        pub byte_count: i64,
    }

    impl Stream {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn update(&mut self, data: &[u8]) {
            self.sha.update(data);
            self.byte_count += data.len() as i64;
        }

        pub fn finalize(self) -> String {
            sha256::hex_string(&self.sha.finalize())
        }
    }
}

/// The files of the attachments inside a transfer archive: `attachments/aa/bb/<hash>`, each
/// listed in the manifest with its digest like every other entry. An archive that carries none
/// is an archive of the same format, and one that carries them opens in a build that knows
/// nothing of them.
pub mod attachment_archive {
    use super::*;

    pub const DIRECTORY: &str = "attachments/";

    pub fn path_for_hash(hash: &str) -> Option<String> {
        attachment_hash::relative_path(hash).map(|relative| format!("{DIRECTORY}{relative}"))
    }

    /// The digest an entry path names, or `None` for any other path.
    pub fn hash_for_path(path: &str) -> Option<String> {
        attachment_hash::hash_for_relative_path(path.strip_prefix(DIRECTORY)?)
    }

    /// A file of a plan.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Entry {
        pub hash: String,
        pub byte_size: i64,
    }

    /// What goes into the archive and what does not, worked out before anything is read.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Plan {
        /// One entry per distinct content, newest first.
        pub included: Vec<Entry>,
        pub skipped: Vec<Entry>,
    }

    impl Plan {
        pub fn included_bytes(&self) -> i64 {
            self.included.iter().map(|e| e.byte_size).sum()
        }

        pub fn skipped_bytes(&self) -> i64 {
            self.skipped.iter().map(|e| e.byte_size).sum()
        }

        /// Everything fits.
        pub fn is_complete(&self) -> bool {
            self.skipped.is_empty()
        }
    }

    /// A plain zip addresses 32 bits and 65 535 entries. Each entry costs its two headers on top
    /// of its bytes, and its name stands in both: `attachments/aa/bb/<64 hex digits>`.
    pub const PER_ENTRY_OVERHEAD: i64 =
        30 + 46 + 2 * (DIRECTORY.len() + "aa/bb/".len() + attachment_hash::HEX_LENGTH) as i64;

    /// Chooses the files for an archive that already holds `base_bytes` in `base_entries`
    /// entries. Distinct contents are taken newest first until the container would overflow;
    /// the rest are listed as skipped, so the owner is told what is left out before the archive
    /// is written.
    pub fn plan(
        attachments: &[AttachedFile],
        base_bytes: i64,
        base_entries: i64,
        maximum_bytes: i64,
        maximum_entries: i64,
    ) -> Plan {
        let mut seen = BTreeSet::new();
        let mut included = Vec::new();
        let mut skipped = Vec::new();
        let mut bytes = base_bytes + 22;
        let mut entries = base_entries;
        // Newest first; Swift's sort is not stable, but rows of one moment are kept in the order
        // given, which is what it gives for the arrays the app hands in.
        let mut ordered: Vec<&AttachedFile> = attachments.iter().collect();
        ordered.sort_by_key(|attachment| std::cmp::Reverse(attachment.added_at));
        for attachment in ordered {
            if !seen.insert(attachment.content_hash.clone()) {
                continue;
            }
            let entry = Entry { hash: attachment.content_hash.clone(), byte_size: attachment.byte_size };
            let cost = attachment.byte_size + PER_ENTRY_OVERHEAD;
            if entries < maximum_entries && bytes + cost <= maximum_bytes {
                included.push(entry);
                bytes += cost;
                entries += 1;
            } else {
                skipped.push(entry);
            }
        }
        Plan { included, skipped }
    }

    /// `plan` with the limits of a plain zip.
    pub fn plan_for_zip(attachments: &[AttachedFile], base_bytes: i64, base_entries: i64) -> Plan {
        plan(
            attachments,
            base_bytes,
            base_entries,
            zip_writer::MAXIMUM_CONTAINER_SIZE as i64,
            zip_writer::MAXIMUM_ENTRY_COUNT as i64,
        )
    }
}

impl OpenedArchive {
    /// The digests of the files the archive carries.
    pub fn attachment_hashes(&self) -> Vec<String> {
        let mut hashes: Vec<String> = self.files.keys().filter_map(|p| attachment_archive::hash_for_path(p)).collect();
        hashes.sort();
        hashes
    }

    pub fn attachment(&self, hash: &str) -> Option<&Vec<u8>> {
        attachment_archive::path_for_hash(hash).and_then(|path| self.files.get(&path))
    }
}

/// What happens to the files over time: the trash, and the receipt photos the owner chose not to
/// keep for good. Pure rules; the app reads the rows, asks here and carries the answer out.
pub mod attachment_retention {
    use super::*;

    /// A receipt photo stays this many days before it goes to the trash, when it is not kept for
    /// good.
    pub const RECEIPT_GRACE_DAYS: i64 = 7;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Action {
        /// The file goes to the trash now; the clock of the trash starts at `at`.
        MoveToTrash { id: Uuid, at: Instant },
        /// The row and, when nothing else names it, the file are removed.
        Delete { id: Uuid },
    }

    fn trash_seconds(settings: &AttachmentSettings) -> i64 {
        settings.trash_days.max(0) * 86_400
    }

    /// What is due at `now`, rows in the order given.
    ///
    /// - A row in the trash is deleted once it has been there `trash_days` days, whatever it is.
    /// - A receipt photo that is not kept for good goes to the trash `RECEIPT_GRACE_DAYS` days
    ///   after it was added. The clock of the trash starts when the move is carried out.
    /// - A purchase receipt stays through the last day of its warranty or return term.
    /// - Everything else stays where it is.
    pub fn actions(
        attachments: &[AttachedFile],
        settings: &AttachmentSettings,
        now: Instant,
        transactions: &[Transaction],
        calendar: &CalendarContext,
    ) -> Vec<Action> {
        let today = calendar.day_of(now);
        let protected_purchases: BTreeSet<Uuid> = transactions
            .iter()
            .filter(|t| t.warranty_until.is_some_and(|d| d >= today) || t.return_until.is_some_and(|d| d >= today))
            .map(|t| t.id)
            .collect();
        let mut result = Vec::new();
        for attachment in attachments {
            if let Some(trashed_at) = attachment.trashed_at {
                if now >= trashed_at.adding_seconds(trash_seconds(settings)) {
                    result.push(Action::Delete { id: attachment.id });
                }
            } else if !settings.keep_receipts_forever
                && attachment.kind == AttachmentKind::Receipt
                && !attachment.keep_forever
                && !(attachment.owner_kind == AttachmentOwnerKind::Transaction
                    && protected_purchases.contains(&attachment.owner_id))
                && now >= attachment.added_at.adding_seconds(RECEIPT_GRACE_DAYS * 86_400)
            {
                result.push(Action::MoveToTrash { id: attachment.id, at: now });
            }
        }
        result
    }

    /// Whole days left before a row in the trash is deleted, never below zero; `None` when the
    /// row is not in the trash.
    pub fn days_left_in_trash(attachment: &AttachedFile, settings: &AttachmentSettings, now: Instant) -> Option<i64> {
        let trashed_at = attachment.trashed_at?;
        let left = trashed_at.adding_seconds(trash_seconds(settings)).millis_since(now);
        let day = 86_400_000i64;
        // Rounded up: a part of a day left is a day left.
        let days = -((-left).div_euclid(day));
        Some(days.max(0))
    }

    /// What the owner is told about a row whose file may be gone.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Availability {
        Present,
        /// The file is not in the folder, and a rule or the owner removed it after the copy the
        /// row came from was made: «удалено по правилу хранения», not an error.
        RemovedByRule,
        /// A file kept for good that is not there: a real loss.
        Missing,
    }

    /// A restored old copy names files that were deleted afterwards by the trash, the receipt
    /// rule or the owner; none of that is damage. Only a file the owner pinned that is not there
    /// is reported as lost.
    pub fn availability(attachment: &AttachedFile, file_exists: bool) -> Availability {
        if file_exists {
            return Availability::Present;
        }
        if attachment.keep_forever { Availability::Missing } else { Availability::RemovedByRule }
    }
}

/// Which files the rows still name. A file goes only when no row does.
pub mod attachment_references {
    use super::*;

    /// Rows per hash.
    pub fn counts(attachments: &[AttachedFile]) -> BTreeMap<String, i64> {
        let mut counts = BTreeMap::new();
        for attachment in attachments {
            *counts.entry(attachment.content_hash.clone()).or_insert(0) += 1;
        }
        counts
    }

    /// The hashes whose last row is among `ids`: the files that may be removed with them.
    pub fn files_freed(ids: &BTreeSet<Uuid>, all: &[AttachedFile]) -> BTreeSet<String> {
        let counts = counts(all);
        let mut removed: BTreeMap<String, i64> = BTreeMap::new();
        for attachment in all.iter().filter(|a| ids.contains(&a.id)) {
            *removed.entry(attachment.content_hash.clone()).or_insert(0) += 1;
        }
        removed.into_iter().filter(|(hash, count)| counts.get(hash) == Some(count)).map(|(hash, _)| hash).collect()
    }

    /// Files in the folder that no row names: left by a row that was removed with its owner.
    pub fn orphan_files(stored: &BTreeSet<String>, attachments: &[AttachedFile]) -> BTreeSet<String> {
        let named = counts(attachments);
        stored.iter().filter(|hash| !named.contains_key(*hash)).cloned().collect()
    }

    /// Hashes named by rows whose file is not in the folder.
    pub fn absent_files(stored: &BTreeSet<String>, attachments: &[AttachedFile]) -> BTreeSet<String> {
        counts(attachments).into_keys().filter(|hash| !stored.contains(hash)).collect()
    }
}
