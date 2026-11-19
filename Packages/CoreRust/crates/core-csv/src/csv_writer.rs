//! Builds one RFC 4180 CSV file: comma-separated, `\n` line endings, UTF-8 without a BOM. A field
//! is quoted only when it needs to be — it holds a comma, a quote, `\n` or `\r`, or it is the only
//! field of its row and empty, which would otherwise be a blank line readers skip — and an
//! embedded quote is doubled. Every row has as many fields as the header, so the file always
//! opens in `pandas.read_csv` with no parameters.

use std::fmt;

/// A row whose width is not the header's. The Swift writer traps on it (a programming error);
/// here it is an error the caller sees, because the core never panics on data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnCountError {
    pub expected: usize,
    pub found: usize,
}

impl fmt::Display for ColumnCountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CSVWriter: expected {} columns, got {}", self.expected, self.found)
    }
}

impl std::error::Error for ColumnCountError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvWriter {
    column_count: usize,
    lines: Vec<String>,
}

impl CsvWriter {
    /// Starts a new file with the given header row.
    pub fn new<S: AsRef<str>>(columns: &[S]) -> Self {
        CsvWriter { column_count: columns.len(), lines: vec![encode_row(columns)] }
    }

    /// Appends one data row of exactly as many fields as the header.
    pub fn append<S: AsRef<str>>(&mut self, row: &[S]) -> Result<(), ColumnCountError> {
        if row.len() != self.column_count {
            return Err(ColumnCountError { expected: self.column_count, found: row.len() });
        }
        self.lines.push(encode_row(row));
        Ok(())
    }

    /// The finished file: UTF-8, no byte-order mark, one `\n` at the end.
    pub fn data(&self) -> Vec<u8> {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text.into_bytes()
    }
}

fn encode_row<S: AsRef<str>>(row: &[S]) -> String {
    if row.len() == 1 && row[0].as_ref().is_empty() {
        return "\"\"".to_string();
    }
    row.iter().map(|field| encode_field(field.as_ref())).collect::<Vec<_>>().join(",")
}

/// Quoting looks at Unicode scalars: a "\r\n" pair or a combining mark after a comma must not hide
/// the separator the bytes of the file still hold.
fn encode_field(field: &str) -> String {
    if !field.chars().any(|c| matches!(c, ',' | '"' | '\n' | '\r')) {
        return field.to_string();
    }
    let mut escaped = String::with_capacity(field.len() + 2);
    escaped.push('"');
    for c in field.chars() {
        if c == '"' {
            escaped.push('"');
        }
        escaped.push(c);
    }
    escaped.push('"');
    escaped
}
