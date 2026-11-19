//! Reads the first sheet of an Excel workbook (`.xlsx`, Office Open XML) into rows of text.
//!
//! Cells are placed by their reference (`C5`), not by their order, because Excel leaves empty
//! cells out. Shared strings, inline strings, formula results and booleans read as text; a number
//! in a date format becomes `YYYY-MM-DD HH:MM` (the workbook's 1900 or 1904 epoch); any other
//! number becomes a plain decimal rounded to four places, read as a decimal so no binary fraction
//! creeps into an amount.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use core_kit::Decimal;
use core_kit::kit::decimal_math::{self, RoundingMode};
use core_kit::kit::text;
use unicode_segmentation::UnicodeSegmentation;

use super::inflate::DEFAULT_LIMIT;
use super::xml_scanner::{XmlEvent, scan};
use super::zip_entries::{ZipEntries, ZipFailure};
use crate::csv_value::swift_int;
use crate::statements::statement_text::civil;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XlsxFailure {
    NoSheet,
    Zip(ZipFailure),
}

impl fmt::Display for XlsxFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            XlsxFailure::NoSheet => f.write_str("noSheet"),
            XlsxFailure::Zip(failure) => write!(f, "{failure}"),
        }
    }
}

impl std::error::Error for XlsxFailure {}

impl From<ZipFailure> for XlsxFailure {
    fn from(failure: ZipFailure) -> Self {
        XlsxFailure::Zip(failure)
    }
}

pub fn first_sheet(zip: &ZipEntries) -> Result<Vec<Vec<String>>, XlsxFailure> {
    let workbook = zip.data("xl/workbook.xml", DEFAULT_LIMIT)?.unwrap_or_default();
    let mut date1904 = false;
    let mut first_sheet_relation: Option<String> = None;
    scan(&workbook, &mut |event| {
        let XmlEvent::Open { name, attributes, .. } = event else { return };
        if name == "workbookPr"
            && let Some(flag) = attributes.get("date1904")
        {
            date1904 = flag == "1" || flag == "true";
        }
        if name == "sheet" && first_sheet_relation.is_none() {
            first_sheet_relation = attributes.get("id").cloned();
        }
    });
    let path = sheet_path(zip, first_sheet_relation.as_deref())?;
    let Some(sheet) = zip.data(&path, DEFAULT_LIMIT)? else { return Err(XlsxFailure::NoSheet) };
    let strings = shared_strings(zip)?;
    let date_styles = date_style_indices(zip)?;
    Ok(cells(&sheet, &strings, &date_styles, date1904))
}

fn sheet_path(zip: &ZipEntries, relation: Option<&str>) -> Result<String, XlsxFailure> {
    if let Some(relation) = relation
        && let Some(rels) = zip.data("xl/_rels/workbook.xml.rels", DEFAULT_LIMIT)?
    {
        let mut target: Option<String> = None;
        scan(&rels, &mut |event| {
            if let XmlEvent::Open { name, attributes, .. } = event
                && name == "Relationship"
                && attributes.get("Id").map(String::as_str) == Some(relation)
            {
                target = attributes.get("Target").cloned();
            }
        });
        if let Some(target) = target {
            let path = match target.strip_prefix('/') {
                Some(rest) => rest.to_string(),
                None => format!("xl/{target}"),
            };
            if zip.contains(&path) {
                return Ok(path);
            }
        }
    }
    zip.names()
        .into_iter()
        .find(|name| name.starts_with("xl/worksheets/") && name.ends_with(".xml"))
        .ok_or(XlsxFailure::NoSheet)
}

fn shared_strings(zip: &ZipEntries) -> Result<Vec<String>, XlsxFailure> {
    let Some(bytes) = zip.data("xl/sharedStrings.xml", DEFAULT_LIMIT)? else { return Ok(Vec::new()) };
    let mut result = Vec::new();
    let mut current = String::new();
    let mut in_text = false;
    // Phonetic hints (`rPh`) repeat a reading of East Asian text and are not part of it.
    let mut in_phonetic = false;
    scan(&bytes, &mut |event| match event {
        XmlEvent::Open { name, self_closing, .. } => match name.as_str() {
            "si" => current.clear(),
            "rPh" => in_phonetic = !self_closing,
            "t" => in_text = !self_closing,
            _ => {}
        },
        XmlEvent::Close { name } => match name.as_str() {
            "si" => result.push(current.clone()),
            "rPh" => in_phonetic = false,
            "t" => in_text = false,
            _ => {}
        },
        XmlEvent::Text(text) => {
            if in_text && !in_phonetic {
                current.push_str(&text);
            }
        }
    });
    Ok(result)
}

/// Positions in `cellXfs` whose number format shows a date.
fn date_style_indices(zip: &ZipEntries) -> Result<BTreeSet<usize>, XlsxFailure> {
    let Some(bytes) = zip.data("xl/styles.xml", DEFAULT_LIMIT)? else { return Ok(BTreeSet::new()) };
    let mut custom: BTreeMap<i64, String> = BTreeMap::new();
    let mut formats: Vec<i64> = Vec::new();
    let mut in_cell_formats = false;
    scan(&bytes, &mut |event| match event {
        XmlEvent::Open { name, attributes, self_closing } => match name.as_str() {
            "numFmt" => {
                if let Some(id) = attributes.get("numFmtId").and_then(|v| swift_int(v)) {
                    custom.insert(id, attributes.get("formatCode").cloned().unwrap_or_default());
                }
            }
            "cellXfs" => in_cell_formats = !self_closing,
            "xf" if in_cell_formats => formats.push(attributes.get("numFmtId").and_then(|v| swift_int(v)).unwrap_or(0)),
            _ => {}
        },
        XmlEvent::Close { name } if name == "cellXfs" => in_cell_formats = false,
        _ => {}
    });
    Ok(formats
        .iter()
        .enumerate()
        .filter(|(_, id)| is_date_format(**id, custom.get(id).map(String::as_str)))
        .map(|(index, _)| index)
        .collect())
}

/// Built-in date formats (14–22, 27–36, 45–47, 50–58) or a format code that writes a day or a year
/// once quoted text and `[…]` sections (colours, locales) are taken out.
pub fn is_date_format(id: i64, code: Option<&str>) -> bool {
    if let Some(code) = code {
        let mut plain = String::new();
        let mut in_quote = false;
        let mut in_bracket = false;
        for g in code.graphemes(true) {
            match g {
                "\"" => in_quote = !in_quote,
                "[" if !in_quote => in_bracket = true,
                "]" if !in_quote => in_bracket = false,
                _ => {
                    if !in_quote && !in_bracket {
                        plain.push_str(g);
                    }
                }
            }
        }
        let lower = text::lowercased(&plain);
        return lower.contains('y') || lower.contains('d');
    }
    (14..=22).contains(&id) || (27..=36).contains(&id) || (45..=47).contains(&id) || (50..=58).contains(&id)
}

fn cells(sheet: &[u8], strings: &[String], date_styles: &BTreeSet<usize>, date1904: bool) -> Vec<Vec<String>> {
    let mut rows: BTreeMap<i64, BTreeMap<i64, String>> = BTreeMap::new();
    let mut row_number: i64 = 0;
    let mut next_column: i64 = 0;
    let mut column: i64 = 0;
    let mut kind = String::new();
    let mut style: i64 = 0;
    let mut value = String::new();
    let mut in_value = false;
    let mut in_cell = false;
    scan(sheet, &mut |event| match event {
        XmlEvent::Open { name, attributes, self_closing } => match name.as_str() {
            "row" => {
                row_number = attributes.get("r").and_then(|v| swift_int(v)).unwrap_or(row_number + 1);
                next_column = 0;
            }
            "c" => {
                column = attributes.get("r").and_then(|v| column_index(v)).unwrap_or(next_column);
                next_column = column + 1;
                kind = attributes.get("t").cloned().unwrap_or_else(|| "n".to_string());
                style = attributes.get("s").and_then(|v| swift_int(v)).unwrap_or(0);
                value.clear();
                in_cell = !self_closing;
            }
            "v" | "t" => in_value = in_cell && !self_closing,
            _ => {}
        },
        XmlEvent::Close { name } => match name.as_str() {
            "v" | "t" => in_value = false,
            "c" => {
                in_cell = false;
                let is_date = usize::try_from(style).is_ok_and(|s| date_styles.contains(&s));
                let text = cell_text(&value, &kind, is_date, strings, date1904);
                if !text.is_empty() {
                    rows.entry(row_number).or_default().insert(column, text);
                }
            }
            _ => {}
        },
        XmlEvent::Text(text) => {
            if in_value {
                value.push_str(&text);
            }
        }
    });
    rows.values()
        .map(|cells| {
            let width = cells.keys().max().map(|m| m + 1).unwrap_or(0);
            (0..width).map(|i| cells.get(&i).cloned().unwrap_or_default()).collect()
        })
        .collect()
}

fn cell_text(raw: &str, kind: &str, is_date: bool, strings: &[String], date1904: bool) -> String {
    match kind {
        "s" => match swift_int(text::trimmed_spaces(raw)) {
            Some(index) if index >= 0 && (index as usize) < strings.len() => strings[index as usize].clone(),
            _ => String::new(),
        },
        "inlineStr" | "str" | "e" => raw.to_string(),
        "b" => if raw == "1" { "TRUE" } else { "FALSE" }.to_string(),
        _ => {
            let trimmed = text::trimmed_spaces(raw);
            let Some(number) = decimal_math::foundation_decimal(trimmed) else { return trimmed.to_string() };
            if is_date {
                return serial_date(number, date1904).unwrap_or_else(|| trimmed.to_string());
            }
            decimal_math::plain_description(decimal_math::round(number, 4))
        }
    }
}

/// `C5` → 2 (columns from zero).
pub fn column_index(reference: &str) -> Option<i64> {
    let mut index: i64 = 0;
    let mut saw_letter = false;
    for c in reference.chars() {
        let value = match c {
            'A'..='Z' => i64::from(c as u8 - 64),
            'a'..='z' => i64::from(c as u8 - 96),
            _ if !c.is_ascii() => return None,
            _ => break,
        };
        // A reference this long overflows; there is no such column.
        index = index.checked_mul(26)?.checked_add(value)?;
        saw_letter = true;
    }
    if saw_letter { Some(index - 1) } else { None }
}

fn to_i64(value: Decimal) -> i64 {
    i64::try_from(value.trunc().mantissa() / 10i128.pow(value.trunc().scale())).unwrap_or(0)
}

/// A spreadsheet serial day (with its fraction for the time) as `YYYY-MM-DD HH:MM`, or
/// `YYYY-MM-DD` at midnight. The 1900 system counts from 1899-12-30 (which absorbs Excel's
/// fictitious 29 February 1900 for every date after it); the 1904 system from 1904-01-01.
pub fn serial_date(serial: Decimal, date1904: bool) -> Option<String> {
    if serial < Decimal::ONE || serial >= Decimal::from(2_958_466) {
        return None;
    }
    let whole = decimal_math::round_with(serial, 0, RoundingMode::Down);
    let days = to_i64(whole);
    let minutes = to_i64(decimal_math::round((serial - whole) * Decimal::from(1440), 0));
    let epoch = if date1904 { -24_107 } else { -25_569 };
    let day = civil::date(epoch + days + minutes / 1440);
    let minute = minutes % 1440;
    if minute == 0 {
        return Some(day.iso());
    }
    Some(format!("{} {:02}:{:02}", day.iso(), minute / 60, minute % 60))
}
