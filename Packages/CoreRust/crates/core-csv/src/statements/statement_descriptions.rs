//! The wording of statement lines: description rules, the place of a purchase, month names, and
//! the days and times Russian banks write.

use std::collections::BTreeMap;

use core_kit::DateOnly;
use core_kit::kit::text;
use core_regex::Regex;
use unicode_segmentation::UnicodeSegmentation;

use super::statement_model::{ImportedOperation, StatementMoment, StatementOperationKind};
use super::statement_profile::{CardCondition, Direction, StatementDescriptionRule};
use super::statement_text::{civil, collapse, collapsing_repeated_phrase, words};
use crate::csv_value::swift_int;

/// What a description rule found: the kind of the operation and the captured fields by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementReading {
    pub kind: StatementOperationKind,
    pub fields: BTreeMap<String, String>,
}

/// A profile's description rules with their patterns compiled once per parse run; a pattern that
/// does not compile is left out.
pub struct StatementRuleSet {
    compiled: Vec<(StatementDescriptionRule, Regex)>,
}

impl StatementRuleSet {
    pub fn new(rules: &[StatementDescriptionRule]) -> Self {
        StatementRuleSet {
            compiled: rules
                .iter()
                .filter_map(|rule| Regex::new(&rule.pattern, true).ok().map(|regex| (rule.clone(), regex)))
                .collect(),
        }
    }

    /// The first rule that fits, or `None`. `text` is already whitespace-collapsed.
    pub fn read(&self, text: &str, is_income: bool, has_card: bool) -> Option<StatementReading> {
        for (rule, regex) in &self.compiled {
            match rule.direction {
                Direction::Income if !is_income => continue,
                Direction::Expense if is_income => continue,
                _ => {}
            }
            match rule.card {
                CardCondition::Present if !has_card => continue,
                CardCondition::Absent if has_card => continue,
                _ => {}
            }
            let Some(found) = regex.first_match(text) else { continue };
            let mut fields = BTreeMap::new();
            for (offset, name) in rule.groups.iter().enumerate() {
                if name.is_empty() {
                    continue;
                }
                let Some(captured) = found.group(offset + 1, text) else { continue };
                let value = collapse(captured);
                if !value.is_empty() {
                    fields.insert(name.clone(), value);
                }
            }
            return Some(StatementReading { kind: rule.kind, fields });
        }
        None
    }
}

const PREFIXES: [&str; 7] = ["оплата в ", "y.m*", "ym*", "cp*", "ip ", "ооо ", "ooo "];

/// Three-letter country codes banks append to a place after the city.
const COUNTRIES: [&str; 52] = [
    "RUS", "USA", "GBR", "DEU", "FRA", "ITA", "ESP", "TUR", "ARE", "GEO", "ARM", "KAZ", "BLR", "THA", "CHN", "CYP",
    "SRB", "MNE", "EGY", "IND", "VNM", "IDN", "LKA", "UZB", "KGZ", "AZE", "ISR", "GRC", "CZE", "POL", "FIN", "EST",
    "LVA", "LTU", "NLD", "CHE", "AUT", "PRT", "HUN", "BGR", "MDA", "TJK", "JPN", "KOR", "MYS", "SGP", "HKG", "MEX",
    "BRA", "CAN", "SWE", "NOR",
];

/// The two-letter forms some card lines use.
const COUNTRIES2: [&str; 42] = [
    "RU", "US", "GB", "DE", "FR", "IT", "ES", "TR", "AE", "GE", "AM", "KZ", "BY", "TH", "CN", "CY", "RS", "ME", "EG",
    "IN", "VN", "ID", "UZ", "KG", "AZ", "IL", "GR", "CZ", "PL", "FI", "EE", "LV", "LT", "NL", "CH", "AT", "PT", "HU",
    "BG", "MD", "JP", "KR",
];

/// `hasPrefix` of Swift: whole characters of `prefix` begin `text`.
pub(crate) fn has_prefix(text: &str, prefix: &str) -> bool {
    let mut a = text.graphemes(true);
    prefix.graphemes(true).all(|p| a.next().is_some_and(|t| t == p))
}

/// Cleaning of the place a purchase was made at, so the same shop compares equal across statements
/// and formats: off come a leading «Оплата в», the payment-service marks `Y.M*`, `YM*`, `CP*`, the
/// legal-form prefixes `IP `, `ООО `, the point number at the end (`FUEL 12345_INT` → `FUEL`) and
/// the city-and-country tail (`… MOSCOW RUS`). The result never becomes shorter than one word.
pub fn clean_merchant(input: &str) -> String {
    let mut value = collapse(input);
    let mut stripped = true;
    while stripped {
        stripped = false;
        for prefix in PREFIXES {
            let prefix_count = text::count(prefix);
            if has_prefix(&text::lowercased(&value), prefix) && text::count(&value) > prefix_count {
                value = collapse(&text::drop_first(&value, prefix_count));
                stripped = true;
            }
        }
    }
    let mut words = words(&value);
    // Country and city.
    if words.len() >= 3
        && let Some(last) = words.last()
        && (COUNTRIES.contains(&last.as_str()) || COUNTRIES2.contains(&last.as_str()))
        && is_upper_word(&words[words.len() - 2])
    {
        words.truncate(words.len() - 2);
        if words.len() >= 2 && words[words.len() - 1] == "G" {
            words.pop();
        }
    }
    // «G CITY»: the bank's letter for «city» in front of an upper-case place name.
    if words.len() >= 3 && words[words.len() - 2] == "G" && is_upper_word(&words[words.len() - 1]) {
        words.truncate(words.len() - 2);
    }
    // Point number.
    while words.len() >= 2 && words.last().is_some_and(|w| is_point_number(w)) {
        words.pop();
    }
    words.join(" ")
}

fn is_upper_word(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|c| c.is_uppercase() || c == '-' || c == '.')
}

fn is_point_number(word: &str) -> bool {
    let mut body: Vec<&str> = word.graphemes(true).collect();
    if body.first().is_some_and(|f| *f == "#" || *f == "№") {
        body.remove(0);
    }
    let ascii = |g: &str, test: fn(char) -> bool| g.len() == 1 && g.chars().all(test);
    if body.len() < 3 || !body.first().is_some_and(|f| ascii(f, |c| c.is_ascii_digit())) {
        return false;
    }
    body.iter().all(|g| ascii(g, |c| c.is_ascii_digit() || c.is_ascii_uppercase()) || *g == "_")
}

const MONTH_STEMS: [&str; 12] =
    ["январ", "феврал", "март", "апрел", "ма", "июн", "июл", "август", "сентябр", "октябр", "ноябр", "декабр"];

/// The month a Russian month name in a wording names («Кэшбэк за сентябрь»): 1…12, or `None`.
pub fn month_number(word: &str) -> Option<i64> {
    let lower = text::lowercased(word);
    for (index, stem) in MONTH_STEMS.iter().enumerate() {
        if *stem == "ма" {
            if lower == "май" || lower == "мая" || lower == "мае" {
                return Some(index as i64 + 1);
            }
        } else if has_prefix(&lower, stem) {
            return Some(index as i64 + 1);
        }
    }
    None
}

/// `split(separator:omittingEmptySubsequences: false)` of Swift over whole characters.
fn split_keeping_empty(text: &str, separator: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    for g in text.graphemes(true) {
        if g == separator {
            parts.push(String::new());
        } else if let Some(last) = parts.last_mut() {
            last.push_str(g);
        }
    }
    parts
}

/// `dd.MM.yyyy` → a day; `None` for anything that is not a real date.
pub fn date_day(input: &str) -> Option<DateOnly> {
    if let Some(iso) = iso_day(input) {
        return Some(iso);
    }
    let parts = split_keeping_empty(input, ".");
    if parts.len() != 3 || text::count(&parts[0]) != 2 || text::count(&parts[1]) != 2 || text::count(&parts[2]) != 4 {
        return None;
    }
    let date = DateOnly::new(swift_int(&parts[2])?, swift_int(&parts[1])?, swift_int(&parts[0])?);
    civil::is_valid(date).then_some(date)
}

/// `yyyy-MM-dd`, the way a spreadsheet date cell arrives.
fn iso_day(input: &str) -> Option<DateOnly> {
    let parts = split_keeping_empty(input, "-");
    if parts.len() != 3 || text::count(&parts[0]) != 4 || text::count(&parts[1]) != 2 || text::count(&parts[2]) != 2 {
        return None;
    }
    let date = DateOnly::new(swift_int(&parts[0])?, swift_int(&parts[1])?, swift_int(&parts[2])?);
    civil::is_valid(date).then_some(date)
}

/// `HH:mm` → minute of the day.
pub fn date_minute(input: &str) -> Option<i64> {
    let parts = split_keeping_empty(input, ":");
    if parts.len() != 2 || text::count(&parts[0]) != 2 || text::count(&parts[1]) != 2 {
        return None;
    }
    let hour = swift_int(&parts[0])?;
    let minute = swift_int(&parts[1])?;
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

/// `dd.MM.yyyy HH:mm` or `dd.MM.yyyy`.
pub fn date_moment(input: &str) -> Option<StatementMoment> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    for g in input.graphemes(true) {
        if g == " " || g == "\u{00A0}" {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
        } else {
            current.push_str(g);
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    let day = date_day(words.first()?)?;
    if words.len() == 1 {
        return Some(StatementMoment::day(day));
    }
    if words.len() != 2 {
        return None;
    }
    Some(StatementMoment::new(day, Some(date_minute(&words[1])?)))
}

impl ImportedOperation {
    /// Applies what a description rule found to the operation.
    pub fn apply(&mut self, reading: &StatementReading) {
        self.kind = reading.kind;
        let fields = &reading.fields;
        if let Some(name) = fields.get("name") {
            self.counterparty.name = Some(collapsing_repeated_phrase(name));
        }
        if let Some(phone) = fields.get("phone") {
            self.counterparty.phone = Some(phone.clone());
        }
        if let Some(bank) = fields.get("bank") {
            self.counterparty.bank_name = Some(bank.clone());
        }
        if let Some(contract) = fields.get("contract") {
            self.counterparty.contract_ref = Some(contract.clone());
        }
        if let Some(mask) = fields.get("cardMask") {
            self.counterparty.card_mask = Some(mask.clone());
        }
        if let Some(message) = fields.get("message") {
            self.message = Some(collapsing_repeated_phrase(message));
        }
        if let Some(merchant) = fields.get("merchant") {
            self.merchant = Some(clean_merchant(&collapsing_repeated_phrase(merchant)));
        }
        if let Some(month) = fields.get("month") {
            self.cashback_month = month_number(month);
        }
    }
}
