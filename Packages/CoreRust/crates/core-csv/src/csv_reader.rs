//! Reads RFC 4180 CSV: quoted fields may hold commas, quotes and line breaks, a quote inside a
//! quoted field is doubled, and `\n`, `\r\n` and `\r` all end a line. One leading UTF-8
//! byte-order mark is skipped, so files from tools that add one (Numbers, Excel) still read. A
//! blank line is no record, as for `pandas.read_csv` (a quoted empty field, `""`, is one). An
//! unterminated quote is no error: the field runs to the end of the file.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Problems of reading a CSV byte stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CsvError {
    /// The bytes are not valid UTF-8 once a leading BOM (if any) is removed.
    InvalidEncoding,
    /// A data row has a different number of fields than the header row (`row` counts data rows
    /// from zero).
    ColumnCountMismatch { expected: usize, found: usize, row: usize },
    /// The header names a column twice, so a row cannot be read by column name.
    DuplicateColumn { name: String },
}

impl fmt::Display for CsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CsvError::InvalidEncoding => write!(f, "invalidEncoding"),
            CsvError::ColumnCountMismatch { expected, found, row } => {
                write!(f, "columnCountMismatch(expected: {expected}, found: {found}, row: {row})")
            }
            CsvError::DuplicateColumn { name } => write!(f, "duplicateColumn(name: {name})"),
        }
    }
}

impl std::error::Error for CsvError {}

const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// Splits the file into rows of raw fields, header included.
pub fn rows(data: &[u8]) -> Result<Vec<Vec<String>>, CsvError> {
    let bytes = data.strip_prefix(&BOM[..]).unwrap_or(data);
    // Decoded as it is: a second mark is text.
    let text = std::str::from_utf8(bytes).map_err(|_| CsvError::InvalidEncoding)?;
    Ok(parse(text))
}

/// The file as maps keyed by the header row. A row of the wrong width is an error, not something
/// to pad or cut; so is a column named twice — the file may be a hand-edited copy.
pub fn dictionaries(data: &[u8]) -> Result<Vec<BTreeMap<String, String>>, CsvError> {
    let all = rows(data)?;
    let Some(header) = all.first() else { return Ok(Vec::new()) };
    let mut seen = BTreeSet::new();
    for name in header {
        if !seen.insert(name.as_str()) {
            return Err(CsvError::DuplicateColumn { name: name.clone() });
        }
    }
    let mut result = Vec::with_capacity(all.len() - 1);
    for (offset, row) in all.iter().skip(1).enumerate() {
        if row.len() != header.len() {
            return Err(CsvError::ColumnCountMismatch { expected: header.len(), found: row.len(), row: offset });
        }
        result.push(header.iter().cloned().zip(row.iter().cloned()).collect());
    }
    Ok(result)
}

/// Parses over Unicode scalars, so "\r\n" stays two scalars a switch can see.
fn parse(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    // A field that carried quotes exists even when it ends up empty.
    let mut field_was_quoted = false;
    let mut scalars = text.chars().peekable();

    fn end_field(row: &mut Vec<String>, field: &mut String, quoted: &mut bool) {
        row.push(std::mem::take(field));
        *quoted = false;
    }
    fn end_row(rows: &mut Vec<Vec<String>>, row: &mut Vec<String>, field: &mut String, quoted: &mut bool) {
        if row.is_empty() && field.is_empty() && !*quoted {
            return;
        }
        end_field(row, field, quoted);
        rows.push(std::mem::take(row));
    }

    while let Some(c) = scalars.next() {
        if in_quotes {
            if c == '"' {
                if scalars.peek() == Some(&'"') {
                    scalars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' => {
                in_quotes = true;
                field_was_quoted = true;
            }
            ',' => end_field(&mut row, &mut field, &mut field_was_quoted),
            '\n' => end_row(&mut rows, &mut row, &mut field, &mut field_was_quoted),
            '\r' => {
                if scalars.peek() == Some(&'\n') {
                    scalars.next();
                }
                end_row(&mut rows, &mut row, &mut field, &mut field_was_quoted);
            }
            other => field.push(other),
        }
    }
    if !field.is_empty() || !row.is_empty() || field_was_quoted {
        end_row(&mut rows, &mut row, &mut field, &mut field_was_quoted);
    }
    rows
}
