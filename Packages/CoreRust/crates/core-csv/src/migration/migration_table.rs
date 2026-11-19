//! A table read from another application's export: the row of column names and the rows under it,
//! every cell as text. A spreadsheet's date cell arrives already written as `YYYY-MM-DD HH:MM`, a
//! number as a plain decimal, so the rest of the reading does not care where the table came from.

use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;

use super::migration_dates::{self, Order};
use super::xlsx_reader;
use super::zip_entries::ZipEntries;
use crate::statements::statement_text::{Decoded, collapse, decode, delimited_rows, fnv1a, parse_amount};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct MigrationTable {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Rows above the header that were skipped (a title, an export date).
    pub skipped_above: usize,
}

impl MigrationTable {
    pub fn new(header: Vec<String>, rows: Vec<Vec<String>>, skipped_above: usize) -> Self {
        MigrationTable { header, rows, skipped_above }
    }

    /// The cell of a row, empty when the row is shorter than the header.
    pub fn cell(&self, row: &[String], column: Option<usize>) -> String {
        match column.and_then(|c| row.get(c)) {
            Some(value) => text::trimmed(value).to_string(),
            None => String::new(),
        }
    }

    /// What identifies a layout of columns, for remembering how it was mapped: the names folded
    /// (case, «ё», blanks) and joined, then hashed. Two exports of one application share it.
    pub fn signature(&self) -> String {
        let folded: Vec<String> = self.header.iter().map(|h| NameKey::fold(&collapse(h))).collect();
        format!("h1:{}", fnv1a(&folded.join("\u{1F}")))
    }
}

/// What a file turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationFileReading {
    Table {
        table: MigrationTable,
        used_legacy_encoding: bool,
    },
    /// A Numbers document: its format is closed. The person exports it to CSV or Excel first.
    Numbers,
    /// An Excel file of before 2007 (`.xls`): saved again as `.xlsx` or CSV, it reads.
    LegacyExcel,
    /// Nothing that reads as a table with a header.
    Unreadable,
}

/// The extension of the last path component (`NSString.pathExtension`), lowercased.
fn path_extension(file_name: &str) -> String {
    let name = file_name.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    match name.rfind('.') {
        Some(dot) if dot > 0 => text::lowercased(&name[dot + 1..]),
        _ => String::new(),
    }
}

/// Reads a file of another application. `file_name` only tells a Numbers document from an Excel
/// one; the content decides everything else.
pub fn read(bytes: &[u8], file_name: &str) -> MigrationFileReading {
    if path_extension(file_name) == "numbers" {
        return MigrationFileReading::Numbers;
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return MigrationFileReading::LegacyExcel;
    }
    if ZipEntries::looks_like_zip(bytes) {
        let Ok(zip) = ZipEntries::new(bytes.to_vec()) else { return MigrationFileReading::Unreadable };
        if zip.contains("Index/Document.iwa") || zip.names().iter().any(|n| n.starts_with("Index/")) {
            return MigrationFileReading::Numbers;
        }
        let Ok(cells) = xlsx_reader::first_sheet(&zip) else { return MigrationFileReading::Unreadable };
        return match table(&cells) {
            Some(table) => MigrationFileReading::Table { table, used_legacy_encoding: false },
            None => MigrationFileReading::Unreadable,
        };
    }
    let decoded = decode_text(bytes);
    let rows = delimited_rows(&decoded.text, delimiter(&decoded.text));
    match table(&rows) {
        Some(table) => MigrationFileReading::Table { table, used_legacy_encoding: decoded.used_legacy_encoding },
        None => MigrationFileReading::Unreadable,
    }
}

/// UTF-16 with a byte-order mark (Excel's «Unicode text»), else UTF-8, else windows-1251.
pub fn decode_text(bytes: &[u8]) -> Decoded {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        return Decoded { text: utf16(&bytes[2..], true), used_legacy_encoding: false };
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        return Decoded { text: utf16(&bytes[2..], false), used_legacy_encoding: false };
    }
    decode(bytes)
}

fn utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if little_endian { u16::from_le_bytes([pair[0], pair[1]]) } else { u16::from_be_bytes([pair[0], pair[1]]) }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

/// The separator the first lines use most outside quotes: comma, semicolon or tab. A tie between
/// semicolon and tab goes to the semicolon.
pub fn delimiter(text: &str) -> char {
    let candidates = [',', ';', '\t'];
    let mut counts = [0usize; 3];
    let mut in_quotes = false;
    let mut lines = 0;
    for c in text.chars() {
        if c == '"' {
            in_quotes = !in_quotes;
        }
        if in_quotes {
            continue;
        }
        if c == '\n' {
            lines += 1;
            if lines >= 20 {
                break;
            }
        }
        if let Some(index) = candidates.iter().position(|x| *x == c) {
            counts[index] += 1;
        }
    }
    // The comma wins a tie; otherwise the first of the most used.
    let mut best = 0;
    for index in 1..3 {
        if counts[index] > counts[best] {
            best = index;
        }
    }
    if counts[best] > 0 { candidates[best] } else { ',' }
}

/// Finds the header among the first rows: the first row with at least two filled cells, most of
/// them words rather than numbers or dates, and a row of data under it. Rows above it are a title
/// or an export date and are skipped; empty rows below are dropped.
pub fn table(rows: &[Vec<String>]) -> Option<MigrationTable> {
    let trimmed: Vec<Vec<String>> =
        rows.iter().map(|row| row.iter().map(|c| text::trimmed(c).to_string()).collect()).collect();
    for (index, row) in trimmed.iter().take(15).enumerate() {
        let filled: Vec<&String> = row.iter().filter(|c| !c.is_empty()).collect();
        if filled.len() < 2 {
            continue;
        }
        let words = filled
            .iter()
            .filter(|cell| parse_amount(cell).is_none() && migration_dates::parse(cell, Order::DayFirst).is_none())
            .count();
        if words * 3 < filled.len() * 2 {
            continue;
        }
        let below: Vec<Vec<String>> =
            trimmed[index + 1..].iter().filter(|r| r.iter().any(|c| !c.is_empty())).cloned().collect();
        if below.is_empty() {
            continue;
        }
        let mut header = row.clone();
        while header.last().is_some_and(|h| h.is_empty()) {
            header.pop();
        }
        return Some(MigrationTable::new(header, below, index));
    }
    None
}
