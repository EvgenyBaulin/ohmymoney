//! Writes a zip container with the "stored" method only: no compression, no zip64, no
//! encryption of individual entries. The database snapshot and the CSV files are already the
//! bulk of an archive and the whole file is optionally sealed as one blob, so entry compression
//! would only buy complexity.
//!
//! The output is deterministic: entries appear in the order they were added, timestamps come
//! from `modified` (default 1980-01-01, the start of the DOS epoch) and no extra fields are
//! written. The same input always produces the same bytes.

use std::collections::BTreeSet;
use std::fmt;

use core_kit::DateOnly;

use crate::crc32;

/// Problems that can only happen while writing a container. Reading reports through
/// `CoreError::InvalidArchive`; writing has its own reasons, none of which a valid archive can
/// ever reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZipWriterError {
    /// A single entry does not fit in the 32-bit size fields of a plain zip.
    EntryTooLarge {
        path: String,
    },
    /// The finished container would cross the 4 GiB line where zip64 becomes mandatory.
    ContainerTooLarge,
    /// More entries than the 16-bit counter of the end-of-central-directory record holds.
    TooManyEntries,
    DuplicatePath(String),
    InvalidPath(String),
}

impl ZipWriterError {
    /// English one-liner for logs. It names archive-internal paths only, never user data.
    pub fn message(&self) -> String {
        match self {
            Self::EntryTooLarge { path } => {
                format!("Entry {path} is larger than 4 GiB, which plain zip cannot address")
            }
            Self::ContainerTooLarge => "The archive would be larger than 4 GiB, which plain zip cannot address".into(),
            Self::TooManyEntries => "The archive would hold more than 65535 entries".into(),
            Self::DuplicatePath(path) => format!("Entry {path} was added twice"),
            Self::InvalidPath(path) => format!("Entry path {path} is not usable inside a zip container"),
        }
    }

    /// The case name, as the Swift core spells it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::EntryTooLarge { .. } => "entryTooLarge",
            Self::ContainerTooLarge => "containerTooLarge",
            Self::TooManyEntries => "tooManyEntries",
            Self::DuplicatePath(_) => "duplicatePath",
            Self::InvalidPath(_) => "invalidPath",
        }
    }
}

impl fmt::Display for ZipWriterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for ZipWriterError {}

/// Plain zip addresses offsets and sizes with 32 bits.
pub const MAXIMUM_CONTAINER_SIZE: u64 = u32::MAX as u64;
pub const MAXIMUM_ENTRY_COUNT: usize = u16::MAX as usize;

/// Bit 11 declares the entry name to be UTF-8, which is the only spelling written here.
const GENERAL_PURPOSE_FLAGS: u16 = 0x0800;
/// Upper byte 3 = UNIX, lower byte 20 = version 2.0 of the specification.
const VERSION_MADE_BY: u16 = 0x0314;
/// UNIX mode 0o100644 in the upper 16 bits: a regular, owner-writable file.
const EXTERNAL_ATTRIBUTES: u32 = 0x81A4_0000;

#[derive(Debug, Clone)]
struct PendingEntry {
    path: String,
    data: Vec<u8>,
    checksum: u32,
}

#[derive(Debug, Clone)]
pub struct ZipWriter {
    entries: Vec<PendingEntry>,
    paths: BTreeSet<String>,
    dos_date: u16,
    dos_time: u16,
}

impl Default for ZipWriter {
    fn default() -> Self {
        Self::new(DateOnly::new(1980, 1, 1))
    }
}

impl ZipWriter {
    /// `modified` is the calendar day stamped on every entry. Zip inherits the DOS epoch, so
    /// days before 1980-01-01 are clamped to it. The time of day is always midnight: an archive
    /// must not become a record of when its owner was at the machine.
    pub fn new(modified: DateOnly) -> Self {
        let year = modified.year.max(1980);
        let month = modified.month.clamp(1, 12);
        let day = modified.day.clamp(1, 31);
        // Truncated to 16 bits, as the Swift core truncates a year past 2107.
        let dos_date = (((year - 1980) << 9) | (month << 5) | day) as u16;
        ZipWriter { entries: Vec::new(), paths: BTreeSet::new(), dos_date, dos_time: 0 }
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn added_paths(&self) -> Vec<String> {
        self.entries.iter().map(|entry| entry.path.clone()).collect()
    }

    pub fn add(&mut self, path: &str, data: Vec<u8>) -> Result<(), ZipWriterError> {
        let name = path.as_bytes();
        if path.is_empty()
            || name.len() > usize::from(u16::MAX)
            || path.starts_with('/')
            || path.ends_with('/')
            || path.contains('\\')
            || name.contains(&0)
            || path.split('/').any(|piece| piece == "..")
        {
            return Err(ZipWriterError::InvalidPath(path.to_string()));
        }
        if self.paths.contains(path) {
            return Err(ZipWriterError::DuplicatePath(path.to_string()));
        }
        if data.len() as u64 > MAXIMUM_CONTAINER_SIZE {
            return Err(ZipWriterError::EntryTooLarge { path: path.to_string() });
        }
        if self.entries.len() >= MAXIMUM_ENTRY_COUNT {
            return Err(ZipWriterError::TooManyEntries);
        }
        self.paths.insert(path.to_string());
        let checksum = crc32::checksum(&data);
        self.entries.push(PendingEntry { path: path.to_string(), data, checksum });
        Ok(())
    }

    pub fn add_text(&mut self, path: &str, text: &str) -> Result<(), ZipWriterError> {
        self.add(path, text.as_bytes().to_vec())
    }

    /// Serialises the container: local headers and payloads first, then the central directory,
    /// then the end-of-central-directory record.
    pub fn finish(&self) -> Result<Vec<u8>, ZipWriterError> {
        let mut output: Vec<u8> = Vec::new();
        let mut directory: Vec<u8> = Vec::new();
        for entry in &self.entries {
            let local_offset = output.len() as u64;
            if local_offset > MAXIMUM_CONTAINER_SIZE {
                return Err(ZipWriterError::ContainerTooLarge);
            }
            let size = entry.data.len() as u32;
            let name = entry.path.as_bytes();
            let name_length = name.len() as u16;

            put32(&mut output, 0x0403_4B50); // local file header signature
            put16(&mut output, 20); // version needed to extract: 2.0
            put16(&mut output, GENERAL_PURPOSE_FLAGS);
            put16(&mut output, 0); // method 0: stored
            put16(&mut output, self.dos_time);
            put16(&mut output, self.dos_date);
            put32(&mut output, entry.checksum);
            put32(&mut output, size); // compressed size
            put32(&mut output, size); // uncompressed size
            put16(&mut output, name_length);
            put16(&mut output, 0); // no extra field
            output.extend_from_slice(name);
            output.extend_from_slice(&entry.data);

            put32(&mut directory, 0x0201_4B50); // central file header signature
            put16(&mut directory, VERSION_MADE_BY);
            put16(&mut directory, 20); // version needed to extract: 2.0
            put16(&mut directory, GENERAL_PURPOSE_FLAGS);
            put16(&mut directory, 0); // method 0: stored
            put16(&mut directory, self.dos_time);
            put16(&mut directory, self.dos_date);
            put32(&mut directory, entry.checksum);
            put32(&mut directory, size);
            put32(&mut directory, size);
            put16(&mut directory, name_length);
            put16(&mut directory, 0); // no extra field
            put16(&mut directory, 0); // no comment
            put16(&mut directory, 0); // disk number start
            put16(&mut directory, 0); // internal attributes
            put32(&mut directory, EXTERNAL_ATTRIBUTES);
            put32(&mut directory, local_offset as u32);
            directory.extend_from_slice(name);
        }

        let directory_offset = output.len() as u64;
        if directory_offset > MAXIMUM_CONTAINER_SIZE
            || directory_offset + directory.len() as u64 + 22 > MAXIMUM_CONTAINER_SIZE
        {
            return Err(ZipWriterError::ContainerTooLarge);
        }
        let count = self.entries.len() as u16;
        output.extend_from_slice(&directory);
        put32(&mut output, 0x0605_4B50); // end of central directory signature
        put16(&mut output, 0); // this disk
        put16(&mut output, 0); // disk holding the central directory
        put16(&mut output, count);
        put16(&mut output, count);
        put32(&mut output, directory.len() as u32);
        put32(&mut output, directory_offset as u32);
        put16(&mut output, 0); // no archive comment
        Ok(output)
    }
}

pub(crate) fn put16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn put32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_le_bytes());
}
