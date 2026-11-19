//! The formats a text is tried against, by tier: the owner's own, then a folder's, then the
//! built-in ones. The first tier with a reading answers; two readings of one tier are a
//! question, unless the owner picked one of them before.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use core_kit::kit::character;
use core_kit::kit::text;
use core_kit::{CurrencyCode, DateOnly};

use super::format::{SmsFormat, SmsFormatProblem};
use super::sms_built_in_formats;
use super::sms_format_reading::{SmsCompiledFormat, SmsFormatReading};
use super::sms_format_validator::SmsFormatValidator;
use crate::quick_entry::bank_message::{BankBrand, BankMessage};
use core_kit::kit::swift_json;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SmsFormatSource {
    Own = 0,
    Folder = 1,
    BuiltIn = 2,
}

impl SmsFormatSource {
    pub const ALL: [SmsFormatSource; 3] = [Self::Own, Self::Folder, Self::BuiltIn];
}

#[derive(Debug, Clone)]
pub struct SmsFormatEntry {
    pub source: SmsFormatSource,
    pub compiled: SmsCompiledFormat,
    pub senders: Vec<String>,
    pub bank_name: Option<String>,
}

fn sender_key(text: &str) -> String {
    text::characters(&text::lowercased(text))
        .into_iter()
        .filter(|c| character::is_letter(c) || character::is_number(c))
        .collect()
}

impl SmsFormatEntry {
    pub fn new(format: SmsFormat, source: SmsFormatSource) -> Option<Self> {
        Self::with(format, source, Vec::new(), None)
    }

    pub fn with(
        format: SmsFormat,
        source: SmsFormatSource,
        senders: Vec<String>,
        bank_name: Option<String>,
    ) -> Option<Self> {
        let compiled = SmsCompiledFormat::new(format)?;
        Some(SmsFormatEntry { source, compiled, senders, bank_name })
    }

    pub fn format(&self) -> &SmsFormat {
        &self.compiled.format
    }

    /// A format with senders reads only their texts; one without reads every text.
    pub(crate) fn fits(&self, sender: Option<&str>) -> bool {
        let Some(sender) = sender else { return true };
        if self.senders.is_empty() {
            return true;
        }
        let key = sender_key(sender);
        self.senders.iter().any(|s| sender_key(s) == key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SmsFormatCandidate {
    pub format_id: String,
    pub source: SmsFormatSource,
    pub bank_name: Option<String>,
    pub reading: SmsFormatReading,
}

#[derive(Debug, Clone)]
pub enum SmsFormatOutcome {
    Operation(BankMessage),
    Informational(SmsFormatReading),
    Ambiguous(Vec<SmsFormatCandidate>),
    NoFormat,
}

/// The format the owner picked among several that read one text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SmsFormatChoices {
    picks: BTreeMap<String, String>,
}

impl SmsFormatChoices {
    pub const SETTINGS_KEY: &'static str = "autoEntry.formatChoices";

    pub fn new() -> Self {
        Self::default()
    }

    pub fn picks(&self) -> &BTreeMap<String, String> {
        &self.picks
    }

    pub(crate) fn key(ids: &[String]) -> String {
        let mut sorted = ids.to_vec();
        sorted.sort();
        sorted.join("|")
    }

    pub fn pick(&self, ids: &[String]) -> Option<String> {
        self.picks.get(&Self::key(ids)).filter(|p| ids.contains(p)).cloned()
    }

    pub fn remember(&mut self, pick: &str, ids: &[String]) {
        if !ids.iter().any(|i| i == pick) {
            return;
        }
        self.picks.insert(Self::key(ids), pick.to_string());
    }

    pub fn encoded(&self) -> Option<String> {
        swift_json::sorted_text(self)
    }

    pub fn decoded(text: Option<&str>) -> SmsFormatChoices {
        text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Default)]
pub struct SmsFormatLibrary {
    pub entries: Vec<SmsFormatEntry>,
}

impl SmsFormatLibrary {
    pub(crate) const LONGEST_TEXT: usize = 4_000;

    pub fn new(entries: Vec<SmsFormatEntry>) -> Self {
        SmsFormatLibrary { entries }
    }

    pub fn built_in() -> SmsFormatLibrary {
        SmsFormatLibrary {
            entries: sms_built_in_formats::formats()
                .into_iter()
                .filter_map(|f| SmsFormatEntry::new(f, SmsFormatSource::BuiltIn))
                .collect(),
        }
    }

    pub fn adding(&self, more: Vec<SmsFormatEntry>) -> SmsFormatLibrary {
        let mut entries = self.entries.clone();
        entries.extend(more);
        SmsFormatLibrary { entries }
    }

    pub fn outcome(
        &self,
        source: &str,
        sender: Option<&str>,
        choices: &SmsFormatChoices,
        today: Option<DateOnly>,
        default_currency: &CurrencyCode,
    ) -> SmsFormatOutcome {
        if self.entries.is_empty() || source.is_empty() || text::count(source) > Self::LONGEST_TEXT {
            return SmsFormatOutcome::NoFormat;
        }
        let mut by_tier: BTreeMap<SmsFormatSource, Vec<SmsFormatCandidate>> = BTreeMap::new();
        for entry in self.entries.iter().filter(|e| e.fits(sender)) {
            let Some(Ok(reading)) = entry.compiled.read(source, default_currency, today) else { continue };
            by_tier.entry(entry.source).or_default().push(SmsFormatCandidate {
                format_id: entry.format().id.clone(),
                source: entry.source,
                bank_name: entry.bank_name.clone(),
                reading,
            });
        }
        for tier in SmsFormatSource::ALL {
            let Some(found) = by_tier.get(&tier).filter(|f| !f.is_empty()) else { continue };
            // Two formats that read the same figures are one reading, not a question.
            let mut seen: Vec<SmsFormatReading> = Vec::new();
            let found: Vec<SmsFormatCandidate> = found
                .iter()
                .filter(|candidate| {
                    let mut neutral = candidate.reading.clone();
                    neutral.format_id = String::new();
                    neutral.bank = BankBrand::Unknown;
                    if seen.contains(&neutral) {
                        return false;
                    }
                    seen.push(neutral);
                    true
                })
                .cloned()
                .collect();
            let mut chosen = found.first().cloned();
            if found.len() > 1 {
                let ids: Vec<String> = found.iter().map(|c| c.format_id.clone()).collect();
                let picked = choices.pick(&ids).and_then(|p| found.iter().find(|c| c.format_id == p).cloned());
                match picked {
                    Some(candidate) => chosen = Some(candidate),
                    None => return SmsFormatOutcome::Ambiguous(found),
                }
            }
            let Some(reading) = chosen.map(|c| c.reading) else { continue };
            if let Some(message) = reading.message(source) {
                return SmsFormatOutcome::Operation(message);
            }
            return SmsFormatOutcome::Informational(reading);
        }
        SmsFormatOutcome::NoFormat
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OwnSmsFormatItem {
    pub id: String,
    pub text: String,
}

/// The formats the owner wrote or accepted, as files in a setting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OwnSmsFormats {
    items: Vec<OwnSmsFormatItem>,
}

impl OwnSmsFormats {
    pub const SETTINGS_KEY: &'static str = "autoEntry.formats";
    pub const CAPACITY: usize = 200;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn items(&self) -> &[OwnSmsFormatItem] {
        &self.items
    }

    pub fn formats(&self) -> Vec<SmsFormat> {
        self.items.iter().filter_map(|item| SmsFormat::parse(&item.text, &item.id).ok()).collect()
    }

    /// Adds the format, or replaces the one of its id, when it has no problem among the others.
    pub fn add(&mut self, format: &SmsFormat) -> Vec<SmsFormatProblem> {
        let others: Vec<SmsFormat> = self.formats().into_iter().filter(|f| f.id != format.id).collect();
        let problems = SmsFormatValidator::problems(format, &others);
        if !problems.is_empty() {
            return problems;
        }
        self.items.retain(|i| i.id != format.id);
        self.items.push(OwnSmsFormatItem { id: format.id.clone(), text: format.file_text() });
        if self.items.len() > Self::CAPACITY {
            let extra = self.items.len() - Self::CAPACITY;
            self.items.drain(..extra);
        }
        Vec::new()
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|i| i.id != id);
    }

    pub fn encoded(&self) -> Option<String> {
        swift_json::sorted_text(self)
    }

    pub fn decoded(text: Option<&str>) -> OwnSmsFormats {
        text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
    }

    pub fn entries(&self) -> Vec<SmsFormatEntry> {
        self.formats().into_iter().filter_map(|f| SmsFormatEntry::new(f, SmsFormatSource::Own)).collect()
    }
}
