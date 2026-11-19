//! Port of CoreKit/Model/Privacy.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The settings of the privacy features, kept as keys of the `settings` table. An absent key reads
/// as its default, so a database that never stored one behaves as a new one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacySettings {
    /// The amounts are hidden by themselves while the screen is being recorded or shared.
    pub auto_hide_on_capture: bool,
    /// The app shows everything and changes nothing.
    pub read_only: bool,
    /// How many days a line of the journal of openings is kept.
    pub journal_days: i64,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        PrivacySettings {
            auto_hide_on_capture: true,
            read_only: false,
            journal_days: PrivacySettings::DEFAULT_JOURNAL_DAYS,
        }
    }
}

/// One line of the journal of openings: when, and what happened. Only tokens -- never an amount,
/// a name or a title. The journal is a file on this Mac; it is not in the database, the archive or
/// the CSV files.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PrivacyJournalEntry {
    /// The moment, to the second, in UTC.
    pub at: Instant,
    pub event: PrivacyEvent,
}

impl Default for PrivacyJournalEntry {
    fn default() -> Self {
        PrivacyJournalEntry { at: Default::default(), event: Default::default() }
    }
}

string_enum! {
    pub enum UnlockMethod {
        TouchID = "touchID",
        Password = "password",
    }
}

/// What the privacy journal records. Its token is what the line keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PrivacyEvent {
    #[default]
    Opened,
    Unlocked {
        method: UnlockMethod,
    },
    Locked,
    HiddenShown,
    ExportedCopy,
    ReadOnlyOn,
    ReadOnlyOff,
}

impl PrivacyEvent {
    pub fn token(&self) -> String {
        match self {
            Self::Opened => "opened".into(),
            Self::Unlocked { method } => format!("unlocked:{}", method.raw_value()),
            Self::Locked => "locked".into(),
            Self::HiddenShown => "hiddenShown".into(),
            Self::ExportedCopy => "exportedCopy".into(),
            Self::ReadOnlyOn => "readOnlyOn".into(),
            Self::ReadOnlyOff => "readOnlyOff".into(),
        }
    }

    pub fn from_token(token: &str) -> Option<Self> {
        Some(match token {
            "opened" => Self::Opened,
            "locked" => Self::Locked,
            "hiddenShown" => Self::HiddenShown,
            "exportedCopy" => Self::ExportedCopy,
            "readOnlyOn" => Self::ReadOnlyOn,
            "readOnlyOff" => Self::ReadOnlyOff,
            _ => Self::Unlocked { method: UnlockMethod::from_raw_value(token.strip_prefix("unlocked:")?)? },
        })
    }
}

/// The journal of privacy events: one JSON line each, moments to the second in UTC.
pub struct PrivacyJournal;

impl PrivacyJournal {
    /// `2026-09-26T10:00:00Z`.
    pub fn text_of(moment: Instant) -> String {
        match chrono::DateTime::from_timestamp(moment.seconds(), 0) {
            Some(utc) => utc.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            None => String::new(),
        }
    }

    /// A moment written with a zone, to the second, as the internet writes dates; a fraction of
    /// a second is not that form.
    pub fn moment_from(value: &str) -> Option<Instant> {
        if value.contains('.') {
            return None;
        }
        let parsed = chrono::DateTime::parse_from_rfc3339(value).ok()?;
        Some(Instant::from_seconds(parsed.timestamp()))
    }

    pub fn line(entry: &PrivacyJournalEntry) -> String {
        // Keys sorted, slashes as they are: `{"at":"…","event":"…"}`.
        let at = serde_json::to_string(&Self::text_of(entry.at)).unwrap_or_default();
        let event = serde_json::to_string(&entry.event.token()).unwrap_or_default();
        format!("{{\"at\":{at},\"event\":{event}}}")
    }

    pub fn entries(value: &str) -> Vec<PrivacyJournalEntry> {
        let is_line_break =
            |c: char| matches!(c, '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
        value
            .split(is_line_break)
            .filter(|line| !line.is_empty())
            .filter_map(|line| serde_json::from_str::<PrivacyJournalEntry>(line).ok())
            .collect()
    }

    pub fn cutoff(now: Instant, days: i64) -> Instant {
        let days = days.clamp(1, 3650);
        now.adding_seconds(-days * 86_400)
    }

    pub fn kept(entries: &[PrivacyJournalEntry], now: Instant, days: i64) -> Vec<PrivacyJournalEntry> {
        let first = Self::cutoff(now, days);
        let mut kept: Vec<PrivacyJournalEntry> = entries.iter().filter(|e| e.at >= first).cloned().collect();
        kept.sort_by_key(|e| e.at);
        kept
    }
}

impl PrivacySettings {
    pub const AUTO_HIDE_ON_CAPTURE_KEY: &'static str = "privacy.autoHideOnCapture";
    pub const READ_ONLY_KEY: &'static str = "privacy.readOnly";
    pub const JOURNAL_DAYS_KEY: &'static str = "privacy.journalDays";
    pub const STORAGE_KEYS: [&'static str; 3] =
        [Self::AUTO_HIDE_ON_CAPTURE_KEY, Self::READ_ONLY_KEY, Self::JOURNAL_DAYS_KEY];
    pub const DEFAULT_JOURNAL_DAYS: i64 = 365;
    pub const JOURNAL_DAYS_RANGE: std::ops::RangeInclusive<i64> = 1..=3650;

    pub fn new(auto_hide_on_capture: bool, read_only: bool, journal_days: i64) -> Self {
        PrivacySettings { auto_hide_on_capture, read_only, journal_days: journal_days.clamp(1, 3650) }
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        let flag = |key: &str, fallback: bool| match values.get(key).map(|v| text::trimmed_spaces(v)) {
            Some("1") => true,
            Some("0") => false,
            _ => fallback,
        };
        Self::new(
            flag(Self::AUTO_HIDE_ON_CAPTURE_KEY, true),
            flag(Self::READ_ONLY_KEY, false),
            values
                .get(Self::JOURNAL_DAYS_KEY)
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(Self::DEFAULT_JOURNAL_DAYS),
        )
    }

    pub fn stored_values(&self) -> BTreeMap<String, String> {
        let bit = |value: bool| if value { "1" } else { "0" }.to_string();
        BTreeMap::from([
            (Self::AUTO_HIDE_ON_CAPTURE_KEY.to_string(), bit(self.auto_hide_on_capture)),
            (Self::READ_ONLY_KEY.to_string(), bit(self.read_only)),
            (Self::JOURNAL_DAYS_KEY.to_string(), self.journal_days.to_string()),
        ])
    }
}

impl PrivacyJournalEntry {
    /// An entry at a moment cut to the whole second, as the journal keeps it.
    pub fn new(at: Instant, event: PrivacyEvent) -> Self {
        PrivacyJournalEntry { at: Instant::from_seconds(at.seconds()), event }
    }
}

impl Serialize for PrivacyJournalEntry {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("PrivacyJournalEntry", 2)?;
        state.serialize_field("at", &PrivacyJournal::text_of(self.at))?;
        state.serialize_field("event", &self.event.token())?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for PrivacyJournalEntry {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Stored {
            at: String,
            event: String,
        }
        let stored = Stored::deserialize(deserializer)?;
        let at = PrivacyJournal::moment_from(&stored.at).ok_or_else(|| serde::de::Error::custom("not a moment"))?;
        let event = PrivacyEvent::from_token(&stored.event).ok_or_else(|| serde::de::Error::custom("not an event"))?;
        Ok(PrivacyJournalEntry::new(at, event))
    }
}
