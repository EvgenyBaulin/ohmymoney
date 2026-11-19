//! Helpers the tests share: base64 of fixtures, synthetic records.
#![allow(dead_code)]

/// Standard base64 (RFC 4648) to bytes; `None` for text that is not base64.
pub fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

/// A header-keyed row as the reader gives it.
pub fn map(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Rows of string literals.
pub fn rows(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
}

/// A deterministic source of draws, the same on every platform (SplitMix64, as the Swift tests).
pub struct CsvDraws {
    state: u64,
}

impl CsvDraws {
    pub fn new(seed: u64) -> Self {
        // Mixed once, so neighbouring seeds do not give one stream shifted by a step.
        let mut draws = CsvDraws { state: seed };
        draws.state = draws.next();
        draws
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn int(&mut self, low: i64, high: i64) -> i64 {
        low + (self.next() % ((high - low + 1) as u64)) as i64
    }

    pub fn chance(&mut self, numerator: i64, denominator: i64) -> bool {
        self.int(1, denominator) <= numerator
    }

    pub fn pick<T: Clone>(&mut self, values: &[T]) -> T {
        values[self.int(0, values.len() as i64 - 1) as usize].clone()
    }

    /// A text made of what a CSV file has to carry through: separators, quotes, every kind of line
    /// break, combining marks, emoji, a byte-order mark inside, spaces, nothing at all.
    pub fn text(&mut self) -> String {
        let pieces = [
            "a", "Б", ",", "\"", "\n", "\r", "\r\n", " ", "\t", "e\u{301}", "\u{301}", "🎂", "🇷🇺", "\u{FEFF}", ";",
            "'", "\\", "0", "-1.5", "\u{0}", "\u{2028}", "ё", "",
        ];
        let count = self.int(0, 6);
        (0..count).map(|_| self.pick(&pieces)).collect::<Vec<_>>().concat()
    }
}

/// Writes one table with a single data row, reads it back, and checks that the row has as many
/// cells as the header.
pub fn round_trip(table: core_csv::ExportTable, row: Vec<String>) -> std::collections::BTreeMap<String, String> {
    assert_eq!(row.len(), table.columns.len(), "{}", table.file_name);
    let mut writer = core_csv::CsvWriter::new(table.columns);
    writer.append(&row).unwrap();
    let mut maps = core_csv::csv_reader::dictionaries(&writer.data()).unwrap();
    assert_eq!(maps.len(), 1);
    maps.remove(0)
}

/// The last `n` items of a list.
pub fn last<T: Clone>(items: &[T], n: usize) -> Vec<T> {
    items[items.len().saturating_sub(n)..].to_vec()
}

pub mod migration_fixtures;
pub mod statement_fixtures;
pub mod statement_ops;
