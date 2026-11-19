//! What is wrong with a format before it is accepted: the pattern, the columns, the examples it
//! must read, and the formats of the same bank its examples would also match.

use std::collections::{BTreeMap, HashSet};

use core_kit::kit::text;
use core_kit::{CurrencyCode, DateOnly};

use super::format::{SmsColumn, SmsFormat, SmsFormatProblem};
use super::sms_format_reading::{SmsCompiledFormat, SmsFormatNumbers};

pub struct SmsFormatValidator;

impl SmsFormatValidator {
    /// The day examples without a year are read on.
    pub(crate) const CHECK_DAY: DateOnly = DateOnly::new(2026, 6, 15);

    pub fn problems(format: &SmsFormat, others: &[SmsFormat]) -> Vec<SmsFormatProblem> {
        let mut found = Vec::new();
        if text::trimmed_spaces(&format.pattern).is_empty() {
            return vec![SmsFormatProblem::MissingPattern];
        }
        let Some(compiled) = SmsCompiledFormat::new(format.clone()) else {
            return vec![SmsFormatProblem::InvalidPattern];
        };
        if format.columns.is_empty() {
            return vec![SmsFormatProblem::MissingColumns];
        }
        let mut seen = HashSet::new();
        for column in format.columns.iter().filter(|c| **c != SmsColumn::Skip) {
            if !seen.insert(column.name()) {
                found.push(SmsFormatProblem::DuplicateColumn(column.name()));
            }
            if let SmsColumn::Date(pattern) = column
                && !SmsFormatNumbers::is_valid_date_pattern(pattern)
            {
                found.push(SmsFormatProblem::BadDateFormat(pattern.clone()));
            }
        }
        if compiled.group_count() != format.columns.len() {
            found.push(SmsFormatProblem::GroupCountMismatch {
                groups: compiled.group_count(),
                columns: format.columns.len(),
            });
        }
        if format.examples.is_empty() {
            found.push(SmsFormatProblem::NoExamples);
        }
        // A format that cannot be read is not tried against its examples: every one would fail.
        if !found.is_empty() {
            return found;
        }
        let rivals: Vec<SmsCompiledFormat> = others
            .iter()
            .filter(|o| o.id != format.id && o.bank == format.bank)
            .filter_map(|o| SmsCompiledFormat::new(o.clone()))
            .collect();
        for (index, example) in format.examples.iter().enumerate() {
            let number = index + 1;
            let Some(result) = compiled.read(example, &CurrencyCode::rub(), Some(Self::CHECK_DAY)) else {
                found.push(SmsFormatProblem::ExampleDoesNotMatch(number));
                continue;
            };
            if let Err(failure) = result {
                found.push(SmsFormatProblem::ExampleUnreadable { number, column: failure.column });
            }
            for rival in rivals.iter().filter(|r| r.matches(example)) {
                found.push(SmsFormatProblem::ExampleMatchesOther { number, other: rival.format.id.clone() });
            }
        }
        found
    }

    pub fn problems_of_set(formats: &[SmsFormat]) -> BTreeMap<String, Vec<SmsFormatProblem>> {
        let mut out = BTreeMap::new();
        for format in formats {
            let found = Self::problems(format, formats);
            if !found.is_empty() {
                out.insert(format.id.clone(), found);
            }
        }
        out
    }
}
