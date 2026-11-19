//! Port of CoreKit/Model/Attachments.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// What a file is attached to.
    pub enum AttachmentOwnerKind {
        Transaction = "transaction",
        Asset = "asset",
        Debt = "debt",
        /// A row of the scheduled payments that is a subscription.
        Subscription = "subscription",
        Wish = "wish",
        OwnedItem = "owned_item",
    }
}

string_enum! {
    /// What the owner says the file is. A value a newer build writes reads as `other`.
    pub enum AttachmentKind {
        Receipt = "receipt",
        Warranty = "warranty",
        Document = "document",
        Other = "other",
    }
}

/// A file of any kind and size that belongs to one operation, asset, debt or subscription
/// (`attachments`). The bytes are not in the database: `contentHash` names them in the folder of
/// the files, and two rows with the same hash share one file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachedFile {
    pub id: Uuid,
    pub owner_kind: AttachmentOwnerKind,
    pub owner_id: Uuid,
    /// Lower-case SHA-256 hex digest of the content, 64 characters.
    pub content_hash: String,
    pub file_name: String,
    pub byte_size: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    pub kind: AttachmentKind,
    pub added_at: Instant,
    /// When the file went to the trash; `nil` while it is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashed_at: Option<Instant>,
    /// The retention rule never touches the file.
    pub keep_forever: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Default for AttachedFile {
    fn default() -> Self {
        AttachedFile {
            id: Uuid::new_v4(),
            owner_kind: Default::default(),
            owner_id: Default::default(),
            content_hash: Default::default(),
            file_name: Default::default(),
            byte_size: Default::default(),
            media_type: None,
            kind: AttachmentKind::Other,
            added_at: Instant::now(),
            trashed_at: None,
            keep_forever: false,
            note: None,
        }
    }
}

/// The answer to «how did the week go»: one a week, 1 (hard) to 5 (good).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekAnswer {
    /// `YYYY-Www`, the week the question was about.
    pub week: String,
    pub mood: i64,
    pub answered_at: Instant,
}

impl Default for WeekAnswer {
    fn default() -> Self {
        WeekAnswer { week: Default::default(), mood: Default::default(), answered_at: Default::default() }
    }
}

/// The settings of the attachments, kept as keys of the `settings` table. An absent key reads as
/// its default, so a database that never stored one behaves as a new one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentSettings {
    /// Photos of receipts are kept for good. Off: a receipt photo goes to the trash a week after it
    /// was added, once its purchase's warranty and return term have expired, and is deleted after
    /// `trashDays` more.
    pub keep_receipts_forever: bool,
    pub trash_days: i64,
    /// The copy of the day and the copy before an update put the folder of the files in the mirror.
    pub mirror: bool,
    /// The transfer archive carries the files.
    pub with_attachments_in_archive: bool,
}

impl Default for AttachmentSettings {
    fn default() -> Self {
        AttachmentSettings {
            keep_receipts_forever: true,
            trash_days: AttachmentSettings::DEFAULT_TRASH_DAYS,
            mirror: true,
            with_attachments_in_archive: true,
        }
    }
}

impl AttachmentKind {
    /// A value a newer build writes reads as `other`.
    pub fn from_stored(stored: Option<&str>) -> Self {
        stored.and_then(Self::from_raw_value).unwrap_or(Self::Other)
    }
}

impl AttachedFile {
    pub fn is_in_trash(&self) -> bool {
        self.trashed_at.is_some()
    }
}

impl AttachmentSettings {
    pub const KEEP_RECEIPTS_FOREVER_KEY: &'static str = "attachments.keepReceiptsForever";
    pub const TRASH_DAYS_KEY: &'static str = "attachments.trashDays";
    pub const MIRROR_KEY: &'static str = "attachments.mirror";
    pub const ARCHIVE_KEY: &'static str = "archive.withAttachments";
    pub const STORAGE_KEYS: [&'static str; 4] =
        [Self::KEEP_RECEIPTS_FOREVER_KEY, Self::TRASH_DAYS_KEY, Self::MIRROR_KEY, Self::ARCHIVE_KEY];
    pub const DEFAULT_TRASH_DAYS: i64 = 30;

    pub fn new(keep_receipts_forever: bool, trash_days: i64, mirror: bool, with_attachments_in_archive: bool) -> Self {
        AttachmentSettings { keep_receipts_forever, trash_days: trash_days.max(0), mirror, with_attachments_in_archive }
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        let flag = |key: &str, fallback: bool| match values.get(key).map(|v| text::trimmed_spaces(v)) {
            Some("1") => true,
            Some("0") => false,
            _ => fallback,
        };
        Self::new(
            flag(Self::KEEP_RECEIPTS_FOREVER_KEY, true),
            values.get(Self::TRASH_DAYS_KEY).and_then(|v| v.parse::<i64>().ok()).unwrap_or(Self::DEFAULT_TRASH_DAYS),
            flag(Self::MIRROR_KEY, true),
            flag(Self::ARCHIVE_KEY, true),
        )
    }

    pub fn stored_values(&self) -> BTreeMap<String, String> {
        let bit = |value: bool| if value { "1" } else { "0" }.to_string();
        BTreeMap::from([
            (Self::KEEP_RECEIPTS_FOREVER_KEY.to_string(), bit(self.keep_receipts_forever)),
            (Self::TRASH_DAYS_KEY.to_string(), self.trash_days.to_string()),
            (Self::MIRROR_KEY.to_string(), bit(self.mirror)),
            (Self::ARCHIVE_KEY.to_string(), bit(self.with_attachments_in_archive)),
        ])
    }
}
