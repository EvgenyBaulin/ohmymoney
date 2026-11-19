//! A folder of bank formats: `<bank>/senders.txt`, `<bank>/formats/*.txt` and
//! `<bank>/categories/*.json` (the bank's cashback categories with their merchant codes).

use std::collections::BTreeMap;

use serde_json::Value;

use core_kit::kit::character;
use core_kit::kit::text;

use super::format::{SmsFormat, SmsFormatProblem};
use super::sms_format_library::{SmsFormatEntry, SmsFormatSource};
use super::sms_format_validator::SmsFormatValidator;
use crate::quick_entry::bank_message::BankBrand;

#[derive(Debug, Clone)]
pub struct SmsFolderFile {
    pub path: String,
    pub data: Vec<u8>,
}

impl SmsFolderFile {
    pub fn new(path: &str, data: Vec<u8>) -> Self {
        SmsFolderFile { path: path.into(), data }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SmsFolderSkip {
    pub path: String,
    pub problems: Vec<SmsFormatProblem>,
}

impl SmsFolderSkip {
    pub fn id(&self) -> &str {
        &self.path
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankCashbackCategory {
    pub bank: String,
    pub category: String,
    pub unified_category: Option<String>,
    pub include_mcc: Vec<i64>,
    pub exclude_mcc: Vec<i64>,
}

impl BankCashbackCategory {
    pub fn covers(&self, mcc: i64) -> bool {
        !self.exclude_mcc.contains(&mcc) && (self.include_mcc.is_empty() || self.include_mcc.contains(&mcc))
    }
}

#[derive(Debug, Clone, Default)]
pub struct SmsFolderContents {
    pub entries: Vec<SmsFormatEntry>,
    pub categories: Vec<BankCashbackCategory>,
    pub skipped: Vec<SmsFolderSkip>,
    pub bank_count: usize,
}

pub struct SmsFormatFolder;

impl SmsFormatFolder {
    pub fn read(files: &[SmsFolderFile]) -> SmsFolderContents {
        let mut contents = SmsFolderContents::default();
        let mut sorted: Vec<&SmsFolderFile> = files.iter().collect();
        sorted.sort_by(|a, b| a.path.cmp(&b.path));
        let mut by_bank: BTreeMap<String, Vec<&SmsFolderFile>> = BTreeMap::new();
        for file in sorted {
            let parts: Vec<&str> = file.path.split('/').filter(|p| !p.is_empty()).collect();
            if parts.len() < 2 {
                continue;
            }
            by_bank.entry(parts[0].to_string()).or_default().push(file);
        }
        for (bank, bank_files) in by_bank {
            let name = Self::bank_name(&bank);
            let mut senders: Vec<String> = Vec::new();
            let mut accepted: Vec<SmsFormat> = Vec::new();
            let mut found = false;
            for file in bank_files {
                let parts: Vec<&str> = file.path.split('/').filter(|p| !p.is_empty()).collect();
                let last = parts.last().copied().unwrap_or("");
                let skip =
                    |problem: SmsFormatProblem| SmsFolderSkip { path: file.path.clone(), problems: vec![problem] };
                if parts.len() == 2 && last == "senders.txt" {
                    let Ok(text) = std::str::from_utf8(&file.data) else {
                        contents.skipped.push(skip(SmsFormatProblem::BadSenders));
                        continue;
                    };
                    senders = text
                        .split(|c: char| core_kit::kit::character::scalar_is_newline(c))
                        .map(|line| text::trimmed_spaces(line).to_string())
                        .filter(|line| !line.is_empty() && !line.starts_with('#'))
                        .collect();
                } else if parts.len() == 3 && parts[1] == "formats" && last.ends_with(".txt") {
                    let Ok(text) = std::str::from_utf8(&file.data) else {
                        contents.skipped.push(skip(SmsFormatProblem::NotText));
                        continue;
                    };
                    let id = format!("folder.{}", text::characters(&file.path)[..text::count(&file.path) - 4].concat());
                    match SmsFormat::parse(text, &id) {
                        Err(problem) => contents.skipped.push(skip(problem)),
                        Ok(mut format) => {
                            // Banks of the folder are the folder's, whatever the file says.
                            format.bank = BankBrand::Unknown;
                            // Compared with the ones accepted before it: the later of two that
                            // clash is the one left out.
                            let problems = SmsFormatValidator::problems(&format, &accepted);
                            if problems.is_empty() {
                                accepted.push(format);
                                found = true;
                            } else {
                                contents.skipped.push(SmsFolderSkip { path: file.path.clone(), problems });
                            }
                        }
                    }
                } else if parts.len() == 3 && parts[1] == "categories" && last.ends_with(".json") {
                    match Self::categories(&file.data, &name) {
                        Some(read) => {
                            found = found || !read.is_empty();
                            contents.categories.extend(read);
                        }
                        None => contents.skipped.push(skip(SmsFormatProblem::BadCategoryFile)),
                    }
                }
            }
            for format in accepted {
                if let Some(entry) =
                    SmsFormatEntry::with(format, SmsFormatSource::Folder, senders.clone(), Some(name.clone()))
                {
                    contents.entries.push(entry);
                }
            }
            if found {
                contents.bank_count += 1;
            }
        }
        contents
    }

    /// «Sber_2» is the second folder of «Sber».
    pub(crate) fn bank_name(folder: &str) -> String {
        let Some(cut) = folder.rfind('_') else { return folder.to_string() };
        let rest = &folder[cut + 1..];
        if rest.is_empty() || !text::characters(rest).iter().all(|c| character::is_number(c)) {
            return folder.to_string();
        }
        folder[..cut].to_string()
    }

    pub(crate) fn categories(data: &[u8], bank: &str) -> Option<Vec<BankCashbackCategory>> {
        let object: Value = serde_json::from_slice(data).ok()?;
        let items: Vec<&serde_json::Map<String, Value>> = match &object {
            Value::Array(array) => array.iter().map(Value::as_object).collect::<Option<Vec<_>>>()?,
            Value::Object(single) => vec![single],
            _ => return None,
        };
        let mut out = Vec::new();
        for item in items {
            let category = item.get("category")?.as_str()?;
            if text::trimmed_spaces(category).is_empty() {
                return None;
            }
            let include = Self::codes(item.get("include_mcc"))?;
            let exclude = Self::codes(item.get("exclude_mcc"))?;
            out.push(BankCashbackCategory {
                bank: bank.to_string(),
                category: category.to_string(),
                unified_category: item.get("unified_category").and_then(Value::as_str).map(String::from),
                include_mcc: include,
                exclude_mcc: exclude,
            });
        }
        Some(out)
    }

    /// A list of codes as numbers or digit strings; JSON's `null` is no list, as Foundation's
    /// `NSNull` is.
    fn codes(value: Option<&Value>) -> Option<Vec<i64>> {
        let Some(value) = value else { return Some(Vec::new()) };
        let list = value.as_array()?;
        let mut out = Vec::new();
        for item in list {
            let number = match item {
                Value::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64)),
                Value::Bool(b) => Some(i64::from(*b)),
                Value::String(s) => s.parse::<i64>().ok(),
                _ => None,
            }?;
            if !(0..=9999).contains(&number) {
                return None;
            }
            out.push(number);
        }
        Some(out)
    }
}
