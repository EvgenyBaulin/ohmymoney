//! The rules of privacy: hiding the amounts under a Focus and while the screen is watched, the
//! read-only mode, the journal of what happened and the report of what the app keeps.

use std::collections::BTreeMap;

use core_kit::{Instant, Uuid};

/// «Скрыть суммы» under a Focus filter of the system: a Focus that asks for it hides the amounts
/// while it is on, and leaving it puts them back — but only if the Focus was what hid them.
/// Amounts the owner had hidden by hand before the Focus began stay hidden after it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusAmounts {
    /// The Focus is the reason the amounts are hidden now: they were shown when it began.
    pub focus_hid: bool,
}

impl FocusAmounts {
    pub fn new(focus_hid: bool) -> Self {
        FocusAmounts { focus_hid }
    }

    /// What a Focus filter turning on or off does. `focus_hides` — what the filter of the Focus
    /// now asks (`false` also when the Focus ended); `hidden_now` — whether the amounts are
    /// hidden right now. Returns whether they should be hidden.
    pub fn apply(&mut self, focus_hides: bool, hidden_now: bool) -> bool {
        if focus_hides {
            if !hidden_now {
                self.focus_hid = true;
            }
            return true;
        }
        let result = if self.focus_hid { false } else { hidden_now };
        self.focus_hid = false;
        result
    }

    /// The owner showed the amounts by hand while the Focus hid them: the Focus no longer owns
    /// the switch, and its end changes nothing.
    pub fn owner_changed(&mut self) {
        self.focus_hid = false;
    }
}

/// What the privacy journal can say. A kind is a token: the journal never carries a sum, a name
/// or a title, only what happened and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrivacyEventKind {
    Unlocked,
    WrongPassword,
    AmountsHidden,
    AmountsHiddenOnCapture,
    ReadOnlyOn,
    ReadOnlyOff,
    HiddenAccountsShown,
    CopyExported,
    CopyExportedWithoutHidden,
    CopyExportedAnonymized,
    CopyExportedForPeriod,
    BackupRestored,
    DataImported,
}

impl PrivacyEventKind {
    pub const ALL: [PrivacyEventKind; 13] = [
        Self::Unlocked,
        Self::WrongPassword,
        Self::AmountsHidden,
        Self::AmountsHiddenOnCapture,
        Self::ReadOnlyOn,
        Self::ReadOnlyOff,
        Self::HiddenAccountsShown,
        Self::CopyExported,
        Self::CopyExportedWithoutHidden,
        Self::CopyExportedAnonymized,
        Self::CopyExportedForPeriod,
        Self::BackupRestored,
        Self::DataImported,
    ];

    pub fn raw_value(self) -> &'static str {
        match self {
            Self::Unlocked => "privacy.event.unlocked",
            Self::WrongPassword => "privacy.event.wrongPassword",
            Self::AmountsHidden => "privacy.event.amountsHidden",
            Self::AmountsHiddenOnCapture => "privacy.event.amountsHiddenOnCapture",
            Self::ReadOnlyOn => "privacy.event.readOnlyOn",
            Self::ReadOnlyOff => "privacy.event.readOnlyOff",
            Self::HiddenAccountsShown => "privacy.event.hiddenAccountsShown",
            Self::CopyExported => "privacy.event.copyExported",
            Self::CopyExportedWithoutHidden => "privacy.event.copyExportedWithoutHidden",
            Self::CopyExportedAnonymized => "privacy.event.copyExportedAnonymized",
            Self::CopyExportedForPeriod => "privacy.event.copyExportedForPeriod",
            Self::BackupRestored => "privacy.event.backupRestored",
            Self::DataImported => "privacy.event.dataImported",
        }
    }

    pub fn from_raw_value(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.raw_value() == raw)
    }
}

/// One line of the journal: when, what, and an optional counter (how many operations a copy
/// had). Deliberately nothing else fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct PrivacyEvent {
    pub id: Uuid,
    pub at: Instant,
    #[serde(with = "kind_token")]
    pub kind: PrivacyEventKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i64>,
}

impl PrivacyEvent {
    pub fn new(at: Instant, kind: PrivacyEventKind, count: Option<i64>) -> Self {
        PrivacyEvent { id: Uuid::new_v4(), at, kind, count }
    }
}

/// The kind travels as its token.
mod kind_token {
    use super::PrivacyEventKind;

    pub fn serialize<S: serde::Serializer>(kind: &PrivacyEventKind, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(kind.raw_value())
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<PrivacyEventKind, D::Error> {
        let token: String = serde::Deserialize::deserialize(deserializer)?;
        PrivacyEventKind::from_raw_value(&token).ok_or_else(|| serde::de::Error::custom("not a privacy event"))
    }
}

/// The keys of the privacy settings and their defaults. The values live in the settings of the
/// device (they say how this screen behaves, not what the owner's money is), so none of them
/// travels in the archive.
pub mod privacy_settings {
    /// Hide the amounts by themselves while the screen is recorded, mirrored or shared.
    pub const AUTO_HIDE_ON_CAPTURE_KEY: &str = "privacy.autoHideOnCapture";
    /// How many days the privacy journal keeps its lines.
    pub const JOURNAL_DAYS_KEY: &str = "privacy.journalDays";
    pub const AUTO_HIDE_ON_CAPTURE_DEFAULT: bool = true;
    pub const JOURNAL_DAYS_DEFAULT: i64 = 365;
    pub const JOURNAL_DAYS_RANGE: std::ops::RangeInclusive<i64> = 1..=3650;
}

/// How long the journal keeps its lines: by age only, a line older than the term goes, the rest
/// stays whole.
pub mod privacy_journal_rules {
    use super::*;

    /// The term in days for a stored value: nothing stored reads as 365, a value outside
    /// 1…3650 is moved to the nearest edge.
    pub fn days(stored: Option<i64>) -> i64 {
        match stored {
            None => privacy_settings::JOURNAL_DAYS_DEFAULT,
            Some(value) => {
                value.clamp(*privacy_settings::JOURNAL_DAYS_RANGE.start(), *privacy_settings::JOURNAL_DAYS_RANGE.end())
            }
        }
    }

    /// The instant before which a line is too old. Whole days of 86 400 seconds, so a change of
    /// clocks does not move it.
    pub fn cutoff(now: Instant, days: i64) -> Instant {
        now.adding_seconds(-days.saturating_mul(86_400))
    }

    /// Whether the line is past the term. A line exactly at the cutoff is still kept.
    pub fn is_expired(event: &PrivacyEvent, now: Instant, days: i64) -> bool {
        event.at < cutoff(now, days)
    }

    /// The lines to keep, in their order.
    pub fn retained(events: &[PrivacyEvent], now: Instant, days: i64) -> Vec<PrivacyEvent> {
        events.iter().filter(|event| !is_expired(event, now, days)).copied().collect()
    }

    /// The ids of the lines to delete.
    pub fn expired_ids(events: &[PrivacyEvent], now: Instant, days: i64) -> Vec<Uuid> {
        events.iter().filter(|event| is_expired(event, now, days)).map(|event| event.id).collect()
    }
}

/// What decides whether the amounts are hidden right now. Pure: the app reads the system and
/// the settings and hands the facts in.
pub mod recording_policy {
    /// What is watching the screen, as bits: recording 1, mirroring 2, sharing 4.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct Capture(pub i64);

    impl Capture {
        /// The screen is being recorded or screenshotted by the system recorder.
        pub const RECORDING: Capture = Capture(1);
        /// The screen is mirrored to another display (AirPlay, cable).
        pub const MIRRORING: Capture = Capture(1 << 1);
        /// The screen or the window is shared in a call.
        pub const SHARING: Capture = Capture(1 << 2);

        pub fn is_empty(self) -> bool {
            self.0 == 0
        }

        pub fn union(self, other: Capture) -> Capture {
            Capture(self.0 | other.0)
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Signals {
        pub capture: Capture,
        /// `privacy.autoHideOnCapture`.
        pub auto_hide_on_capture: bool,
        /// The owner pressed «Скрыть суммы».
        pub manually_hidden: bool,
    }

    impl Default for Signals {
        fn default() -> Self {
            Signals {
                capture: Capture::default(),
                auto_hide_on_capture: super::privacy_settings::AUTO_HIDE_ON_CAPTURE_DEFAULT,
                manually_hidden: false,
            }
        }
    }

    /// Why the amounts are hidden; the raw value is the token the journal and the interface use.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum Reason {
        Manual,
        Capture,
    }

    impl Reason {
        pub const ALL: [Reason; 2] = [Reason::Manual, Reason::Capture];

        pub fn raw_value(self) -> &'static str {
            match self {
                Reason::Manual => "privacy.hide.manual",
                Reason::Capture => "privacy.hide.capture",
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Decision {
        pub hide: bool,
        /// `None` when nothing hides the amounts.
        pub reason: Option<Reason>,
    }

    /// The owner's own choice wins and is named first; a capture hides only when the setting is
    /// on.
    pub fn decide(signals: Signals) -> Decision {
        if signals.manually_hidden {
            return Decision { hide: true, reason: Some(Reason::Manual) };
        }
        if signals.auto_hide_on_capture && !signals.capture.is_empty() {
            return Decision { hide: true, reason: Some(Reason::Capture) };
        }
        Decision { hide: false, reason: None }
    }
}

/// What the app does that changes data. In read-only mode none of these is allowed; looking,
/// searching and exporting a report are not here, so they stay allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReadOnlyAction {
    /// Adding an operation, a transfer, a reconciliation or any new record.
    Write,
    /// Changing a record that exists.
    Edit,
    Delete,
    /// ⌘Z and its repeat.
    Undo,
    /// Loading a statement, a receipt, a CSV, an archive.
    ImportData,
    /// Putting a backup in place of the database.
    Restore,
    /// Moving the data between devices: the exchange files and the archive of the move.
    MoveData,
}

impl ReadOnlyAction {
    pub const ALL: [ReadOnlyAction; 7] =
        [Self::Write, Self::Edit, Self::Delete, Self::Undo, Self::ImportData, Self::Restore, Self::MoveData];

    pub fn raw_value(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Edit => "edit",
            Self::Delete => "delete",
            Self::Undo => "undo",
            Self::ImportData => "importData",
            Self::Restore => "restore",
            Self::MoveData => "moveData",
        }
    }
}

/// The mode «Только просмотр»: the data can be looked at and nothing can change. It is switched
/// on freely and switched off only after the owner proves who they are with Touch ID or the
/// password of the Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ReadOnlyMode {
    pub is_on: bool,
}

impl ReadOnlyMode {
    pub fn new(is_on: bool) -> Self {
        ReadOnlyMode { is_on }
    }

    /// Whether the action may run now.
    pub fn allows(&self, _action: ReadOnlyAction) -> bool {
        !self.is_on
    }

    /// The actions that are refused now, in the order of `ReadOnlyAction::ALL`.
    pub fn forbidden(&self) -> Vec<ReadOnlyAction> {
        if self.is_on { ReadOnlyAction::ALL.to_vec() } else { Vec::new() }
    }

    pub fn turned_on(&self) -> ReadOnlyMode {
        ReadOnlyMode::new(true)
    }

    /// The mode after the owner asked to leave it. `unlocked_by_authentication` is true only
    /// when the system confirmed Touch ID or the password of the Mac for this very request; a
    /// request without it changes nothing.
    pub fn leaving(&self, unlocked_by_authentication: bool) -> ReadOnlyMode {
        if !self.is_on {
            return *self;
        }
        if unlocked_by_authentication { ReadOnlyMode::new(false) } else { *self }
    }
}

/// A size shaped for a sentence: «12.3» and the token of the unit. Decimal units (1 MB =
/// 1 000 000 bytes), as the Finder shows them; the point is always a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StorageSize {
    pub unit: StorageUnit,
    /// Whole units.
    pub whole: i64,
    /// One decimal digit, 0…9; always 0 for bytes.
    pub tenth: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageUnit {
    Bytes,
    Kilobytes,
    Megabytes,
    Gigabytes,
}

impl StorageUnit {
    pub const ALL: [StorageUnit; 4] = [Self::Bytes, Self::Kilobytes, Self::Megabytes, Self::Gigabytes];

    pub fn raw_value(self) -> &'static str {
        match self {
            Self::Bytes => "privacy.storage.unit.bytes",
            Self::Kilobytes => "privacy.storage.unit.kb",
            Self::Megabytes => "privacy.storage.unit.mb",
            Self::Gigabytes => "privacy.storage.unit.gb",
        }
    }
}

impl StorageSize {
    pub fn new(bytes: i64) -> Self {
        let value = bytes.max(0);
        let steps = [
            (StorageUnit::Gigabytes, 1_000_000_000i64),
            (StorageUnit::Megabytes, 1_000_000),
            (StorageUnit::Kilobytes, 1_000),
        ];
        for (unit, size) in steps {
            if value >= size {
                let tenth = i64::try_from(i128::from(value % size) * 10 / i128::from(size)).unwrap_or(0);
                return StorageSize { unit, whole: value / size, tenth };
            }
        }
        StorageSize { unit: StorageUnit::Bytes, whole: value, tenth: 0 }
    }

    /// «12.3», or «512» for bytes.
    pub fn number(&self) -> String {
        if self.unit == StorageUnit::Bytes { self.whole.to_string() } else { format!("{}.{}", self.whole, self.tenth) }
    }
}

/// Plain numbers the app reads from the database and the disk for «Что знает приложение».
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StorageFacts {
    /// Rows by table name.
    pub table_rows: BTreeMap<String, i64>,
    pub database_bytes: i64,
    pub attachment_count: i64,
    pub attachment_bytes: i64,
    pub backup_count: i64,
    pub backup_bytes: i64,
    pub journal_count: i64,
    pub journal_bytes: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageSection {
    Records,
    Database,
    Attachments,
    Backups,
    Journal,
}

impl StorageSection {
    pub const ALL: [StorageSection; 5] =
        [Self::Records, Self::Database, Self::Attachments, Self::Backups, Self::Journal];

    pub fn raw_value(self) -> &'static str {
        match self {
            Self::Records => "privacy.storage.records",
            Self::Database => "privacy.storage.database",
            Self::Attachments => "privacy.storage.attachments",
            Self::Backups => "privacy.storage.backups",
            Self::Journal => "privacy.storage.journal",
        }
    }
}

/// One line of the report. `key` is the string-catalog key; `count` and `size` are the
/// arguments (`None` when the line has no such number).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StorageLine {
    pub section: StorageSection,
    pub count: Option<i64>,
    pub size: Option<StorageSize>,
    pub bytes: i64,
}

impl StorageLine {
    pub fn key(&self) -> &'static str {
        self.section.raw_value()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StorageTable {
    pub name: String,
    pub rows: i64,
}

/// What the app knows and keeps: records, the database, attachments, backups and the journal,
/// as lines the interface fills into sentences by key. Nothing here is a name or an amount of
/// the owner's — only counts and sizes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageReport {
    /// One line per section, in the order of `StorageSection::ALL`.
    pub lines: Vec<StorageLine>,
    /// Tables with rows, the biggest first, equal counts by name.
    pub tables: Vec<StorageTable>,
    pub total_records: i64,
    pub total_bytes: i64,
}

impl StorageReport {
    pub const TOTAL_KEY: &'static str = "privacy.storage.total";

    pub fn new(facts: &StorageFacts) -> Self {
        let rows: Vec<(&String, i64)> =
            facts.table_rows.iter().filter(|(_, v)| **v > 0).map(|(k, v)| (k, *v)).collect();
        let mut tables: Vec<StorageTable> =
            rows.iter().map(|(name, rows)| StorageTable { name: (*name).clone(), rows: *rows }).collect();
        tables.sort_by(|a, b| b.rows.cmp(&a.rows).then_with(|| a.name.cmp(&b.name)));
        let total_records = rows.iter().map(|(_, v)| *v).sum();
        let database = facts.database_bytes.max(0);
        let attachments = facts.attachment_bytes.max(0);
        let backups = facts.backup_bytes.max(0);
        let journal = facts.journal_bytes.max(0);
        let lines = vec![
            StorageLine { section: StorageSection::Records, count: Some(total_records), size: None, bytes: 0 },
            StorageLine {
                section: StorageSection::Database,
                count: None,
                size: Some(StorageSize::new(database)),
                bytes: database,
            },
            StorageLine {
                section: StorageSection::Attachments,
                count: Some(facts.attachment_count.max(0)),
                size: Some(StorageSize::new(attachments)),
                bytes: attachments,
            },
            StorageLine {
                section: StorageSection::Backups,
                count: Some(facts.backup_count.max(0)),
                size: Some(StorageSize::new(backups)),
                bytes: backups,
            },
            StorageLine {
                section: StorageSection::Journal,
                count: Some(facts.journal_count.max(0)),
                size: Some(StorageSize::new(journal)),
                bytes: journal,
            },
        ];
        StorageReport { lines, tables, total_records, total_bytes: database + attachments + backups + journal }
    }

    pub fn total_size(&self) -> StorageSize {
        StorageSize::new(self.total_bytes)
    }

    pub fn line(&self, section: StorageSection) -> StorageLine {
        self.lines.iter().find(|line| line.section == section).copied().unwrap_or(StorageLine {
            section,
            count: None,
            size: None,
            bytes: 0,
        })
    }
}
