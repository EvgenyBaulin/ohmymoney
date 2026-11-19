//! Port of CoreKit/Model/NudgeText.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The text of a reminder to a person who owes the owner money, made from the owner's template:
/// `{имя}`/`{name}`, `{сумма}`/`{amount}`, `{за что}`/`{for}`, `{дата}`/`{date}`; a phrase in
/// brackets is dropped when a field of it has no value.
pub struct NudgeText;

/// The values a template is filled with.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct NudgeValues {
    pub name: String,
    pub amount: String,
    pub reason: Option<String>,
    pub day: Option<String>,
}

const NUDGE_FIELDS: [(&str, &str); 4] =
    [("{имя}", "{name}"), ("{сумма}", "{amount}"), ("{за что}", "{for}"), ("{дата}", "{date}")];

impl NudgeText {
    pub fn make(template: &str, name: &str, amount: &str, reason: Option<&str>, day: Option<&str>) -> String {
        let values: Vec<String> = [name, amount, reason.unwrap_or(""), day.unwrap_or("")]
            .iter()
            .map(|v| text::trimmed(v).to_string())
            .collect();
        let fill = |part: &str| -> (String, bool) {
            let mut result = part.to_string();
            let mut missing = false;
            for (index, (ru, en)) in NUDGE_FIELDS.iter().enumerate() {
                for token in [ru, en] {
                    if result.contains(token) {
                        if values[index].is_empty() {
                            missing = true;
                        }
                        result = result.replace(token, &values[index]);
                    }
                }
            }
            (result, missing)
        };
        let mut output = String::new();
        let mut rest: &str = template;
        while let Some(open) = rest.find('[') {
            output.push_str(&fill(&rest[..open]).0);
            let Some(close_offset) = rest[open..].find(']') else {
                rest = &rest[open..];
                break;
            };
            let close = open + close_offset;
            let (phrase, missing) = fill(&rest[open + 1..close]);
            if !missing {
                output.push_str(&phrase);
            }
            rest = &rest[close + 1..];
        }
        output.push_str(&fill(rest).0);
        Self::tidy(&output)
    }

    /// The template an edited text stands for: each value found in it is put back as its field,
    /// in Russian when the text has Cyrillic letters, in English otherwise.
    pub fn template_from_edited(edited: &str, values: &NudgeValues) -> String {
        let russian = edited.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c));
        let all = [
            values.name.as_str(),
            values.amount.as_str(),
            values.reason.as_deref().unwrap_or(""),
            values.day.as_deref().unwrap_or(""),
        ];
        let mut pairs: Vec<(String, usize)> = all
            .iter()
            .enumerate()
            .map(|(index, value)| (text::trimmed(value).to_string(), index))
            .filter(|(value, _)| !value.is_empty())
            .collect();
        pairs.sort_by_key(|pair| std::cmp::Reverse(text::count(&pair.0)));
        let mut result = edited.to_string();
        let mut placed: Vec<(String, &str)> = Vec::new();
        for (value, index) in pairs {
            if result.contains(&value) {
                let mark = format!("\u{1}{index}\u{1}");
                result = result.replace(&value, &mark);
                placed.push((mark, if russian { NUDGE_FIELDS[index].0 } else { NUDGE_FIELDS[index].1 }));
            }
        }
        for (mark, field) in placed {
            result = result.replace(&mark, field);
        }
        result
    }

    pub fn tidy(value: &str) -> String {
        let mut result = value.to_string();
        while result.contains("  ") {
            result = result.replace("  ", " ");
        }
        for mark in [",", ".", "!", "?", ":", ";", ")"] {
            result = result.replace(&format!(" {mark}"), mark);
        }
        text::trimmed_spaces(&result).to_string()
    }
}
