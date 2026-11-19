//! The files inside a zip, read from its central directory: what an `.xlsx` is made of. Only
//! stored and deflated entries are read — the two methods every spreadsheet program writes. Sizes
//! come from the central directory, because Excel writes the local headers with the «sizes follow
//! the data» flag and zeros in them.

use std::collections::BTreeMap;
use std::fmt;

use super::inflate::{self, InflateError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZipFailure {
    NotAZip,
    Corrupt,
    UnsupportedMethod,
    /// The deflated body could not be read back.
    Inflate(InflateError),
}

impl fmt::Display for ZipFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ZipFailure::NotAZip => f.write_str("notAZip"),
            ZipFailure::Corrupt => f.write_str("corrupt"),
            ZipFailure::UnsupportedMethod => f.write_str("unsupportedMethod"),
            ZipFailure::Inflate(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ZipFailure {}

impl From<InflateError> for ZipFailure {
    fn from(error: InflateError) -> Self {
        ZipFailure::Inflate(error)
    }
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    method: usize,
    compressed_size: usize,
    size: usize,
    local_offset: usize,
}

#[derive(Debug, Clone)]
pub struct ZipEntries {
    bytes: Vec<u8>,
    entries: BTreeMap<String, Entry>,
}

impl ZipEntries {
    pub fn new(data: Vec<u8>) -> Result<Self, ZipFailure> {
        let entries = directory(&data)?;
        Ok(ZipEntries { bytes: data, entries })
    }

    /// The names of the files, sorted.
    pub fn names(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// The contents of one file, `None` when the zip has no such file.
    pub fn data(&self, name: &str, limit: usize) -> Result<Option<Vec<u8>>, ZipFailure> {
        let Some(entry) = self.entries.get(name) else { return Ok(None) };
        let bytes = &self.bytes;
        let offset = entry.local_offset;
        if offset + 30 > bytes.len() || u32(bytes, offset) != 0x0403_4B50 {
            return Err(ZipFailure::Corrupt);
        }
        let start = offset + 30 + u16(bytes, offset + 26) + u16(bytes, offset + 28);
        if start + entry.compressed_size > bytes.len() {
            return Err(ZipFailure::Corrupt);
        }
        let body = &bytes[start..start + entry.compressed_size];
        match entry.method {
            0 => Ok(Some(body.to_vec())),
            8 => {
                if entry.size > limit {
                    return Err(ZipFailure::Inflate(InflateError::TooLarge));
                }
                Ok(Some(inflate::decompress(body, limit)?))
            }
            _ => Err(ZipFailure::UnsupportedMethod),
        }
    }

    /// Whether the bytes start like a zip.
    pub fn looks_like_zip(data: &[u8]) -> bool {
        data.len() >= 4 && u32(data, 0) == 0x0403_4B50
    }
}

fn directory(data: &[u8]) -> Result<BTreeMap<String, Entry>, ZipFailure> {
    if !ZipEntries::looks_like_zip(data) || data.len() < 22 {
        return Err(ZipFailure::NotAZip);
    }
    // The end record sits in the last 22 bytes plus a comment of at most 64 KiB.
    let lowest = data.len().saturating_sub(22 + 0xFFFF);
    let mut end = None;
    let mut index = data.len() - 22;
    loop {
        if u32(data, index) == 0x0605_4B50 {
            end = Some(index);
            break;
        }
        if index == lowest {
            break;
        }
        index -= 1;
    }
    let end = end.ok_or(ZipFailure::Corrupt)?;
    let count = u16(data, end + 10);
    let mut cursor = u32(data, end + 16);
    let mut result = BTreeMap::new();
    for _ in 0..count {
        if cursor + 46 > data.len() || u32(data, cursor) != 0x0201_4B50 {
            return Err(ZipFailure::Corrupt);
        }
        let name_length = u16(data, cursor + 28);
        let extra_length = u16(data, cursor + 30);
        let comment_length = u16(data, cursor + 32);
        if cursor + 46 + name_length > data.len() {
            return Err(ZipFailure::Corrupt);
        }
        let name = String::from_utf8_lossy(&data[cursor + 46..cursor + 46 + name_length]).into_owned();
        result.insert(
            name,
            Entry {
                method: u16(data, cursor + 10),
                compressed_size: u32(data, cursor + 20),
                size: u32(data, cursor + 24),
                local_offset: u32(data, cursor + 42),
            },
        );
        cursor += 46 + name_length + extra_length + comment_length;
    }
    Ok(result)
}

pub(crate) fn u16(data: &[u8], at: usize) -> usize {
    match data.get(at..at + 2) {
        Some(b) => usize::from(b[0]) | usize::from(b[1]) << 8,
        None => 0,
    }
}

pub(crate) fn u32(data: &[u8], at: usize) -> usize {
    match data.get(at..at + 4) {
        Some(b) => usize::from(b[0]) | usize::from(b[1]) << 8 | usize::from(b[2]) << 16 | usize::from(b[3]) << 24,
        None => 0,
    }
}
