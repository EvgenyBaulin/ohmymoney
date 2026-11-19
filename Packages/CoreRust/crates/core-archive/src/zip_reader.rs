//! Reads the zip containers `ZipWriter` produces, and any other plain zip whose entries are
//! stored without compression.
//!
//! The central directory is the source of truth, exactly as the specification asks: the reader
//! walks it and then visits each local header to find the payload. Every entry is verified
//! against its CRC-32 before it is handed back, so a container that survived the structural
//! checks still cannot deliver a silently damaged file.

use std::collections::BTreeMap;

use core_kit::{ArchiveProblem, CoreError};

use crate::crc32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub data: Vec<u8>,
    pub checksum: u32,
}

const LOCAL_HEADER_SIGNATURE: u32 = 0x0403_4B50;
const CENTRAL_HEADER_SIGNATURE: u32 = 0x0201_4B50;
const END_OF_DIRECTORY_SIGNATURE: u32 = 0x0605_4B50;
const ZIP64_LOCATOR_SIGNATURE: u32 = 0x0706_4B50;
const ZIP64_LOCATOR_SIZE: usize = 20;
/// What a zip64 container puts in a classic field whose value lives in a zip64 record
/// (APPNOTE 4.4.1.4). No classic container of ours can hold it: `ZipWriter` refuses 4 GiB.
const ZIP64_MARKER: u32 = u32::MAX;
const END_OF_DIRECTORY_SIZE: usize = 22;
const CENTRAL_HEADER_SIZE: usize = 46;
const LOCAL_HEADER_SIZE: usize = 30;
/// The end record may be followed by a comment of at most 64 KiB.
const MAXIMUM_COMMENT_SIZE: usize = u16::MAX as usize;

fn invalid(reason: ArchiveProblem) -> CoreError {
    CoreError::InvalidArchive { reason }
}

pub(crate) fn uint16(bytes: &[u8], offset: usize) -> u16 {
    u16::from(bytes[offset]) | (u16::from(bytes[offset + 1]) << 8)
}

pub(crate) fn uint32(bytes: &[u8], offset: usize) -> u32 {
    u32::from(bytes[offset])
        | (u32::from(bytes[offset + 1]) << 8)
        | (u32::from(bytes[offset + 2]) << 16)
        | (u32::from(bytes[offset + 3]) << 24)
}

/// Entries in central-directory order, which is the order they were written in.
pub fn entries(bytes: &[u8]) -> Result<Vec<Entry>, CoreError> {
    if bytes.len() < END_OF_DIRECTORY_SIZE {
        return Err(invalid(ArchiveProblem::NotAZipContainer));
    }
    let end_offset = locate_end_of_directory(bytes)?;

    // A zip64 container from another writer is a format this reader does not follow, like a
    // compressed one — not a damaged file. Its counts and offsets are elsewhere, so reading on
    // would only end in «truncated».
    let has_zip64_locator =
        end_offset >= ZIP64_LOCATOR_SIZE && uint32(bytes, end_offset - ZIP64_LOCATOR_SIZE) == ZIP64_LOCATOR_SIGNATURE;
    let classic_fields_held_elsewhere =
        uint16(bytes, end_offset + 10) == u16::MAX || uint16(bytes, end_offset + 8) == u16::MAX;
    if uint32(bytes, end_offset + 12) == ZIP64_MARKER
        || uint32(bytes, end_offset + 16) == ZIP64_MARKER
        || (has_zip64_locator && classic_fields_held_elsewhere)
    {
        return Err(invalid(ArchiveProblem::UnsupportedFormatVersion));
    }

    let entry_count = usize::from(uint16(bytes, end_offset + 10));
    let directory_size = uint32(bytes, end_offset + 12) as usize;
    let directory_offset = uint32(bytes, end_offset + 16) as usize;
    let directory_end = directory_offset + directory_size;
    if directory_end > bytes.len() || directory_end > end_offset {
        return Err(invalid(ArchiveProblem::Truncated));
    }

    let mut found = Vec::with_capacity(entry_count);
    let mut cursor = directory_offset;
    for _ in 0..entry_count {
        if cursor + CENTRAL_HEADER_SIZE > directory_end {
            return Err(invalid(ArchiveProblem::Truncated));
        }
        if uint32(bytes, cursor) != CENTRAL_HEADER_SIGNATURE {
            return Err(invalid(ArchiveProblem::NotAZipContainer));
        }
        let flags = uint16(bytes, cursor + 8);
        let method = uint16(bytes, cursor + 10);
        let checksum = uint32(bytes, cursor + 16);
        let stored_size = uint32(bytes, cursor + 20) as usize;
        let name_length = usize::from(uint16(bytes, cursor + 28));
        let extra_length = usize::from(uint16(bytes, cursor + 30));
        let comment_length = usize::from(uint16(bytes, cursor + 32));
        let local_offset = uint32(bytes, cursor + 42) as usize;
        let header_end = cursor + CENTRAL_HEADER_SIZE + name_length + extra_length + comment_length;
        if header_end > directory_end {
            return Err(invalid(ArchiveProblem::Truncated));
        }
        // Bit 0 marks the legacy per-entry encryption, which this format never uses. Sizes or an
        // offset of -1 live in the entry's zip64 extra field, which this reader does not follow.
        if flags & 0x0001 != 0
            || method != 0
            || uint32(bytes, cursor + 20) == ZIP64_MARKER
            || uint32(bytes, cursor + 24) == ZIP64_MARKER
            || uint32(bytes, cursor + 42) == ZIP64_MARKER
        {
            return Err(invalid(ArchiveProblem::UnsupportedFormatVersion));
        }

        let name_start = cursor + CENTRAL_HEADER_SIZE;
        let path = String::from_utf8_lossy(&bytes[name_start..name_start + name_length]).into_owned();
        cursor = header_end;

        // Directory markers carry no payload; the archive format stores files only.
        if path.ends_with('/') && stored_size == 0 {
            continue;
        }

        if local_offset + LOCAL_HEADER_SIZE > bytes.len() {
            return Err(invalid(ArchiveProblem::Truncated));
        }
        if uint32(bytes, local_offset) != LOCAL_HEADER_SIGNATURE {
            return Err(invalid(ArchiveProblem::NotAZipContainer));
        }
        let local_name_length = usize::from(uint16(bytes, local_offset + 26));
        let local_extra_length = usize::from(uint16(bytes, local_offset + 28));
        let payload_start = local_offset + LOCAL_HEADER_SIZE + local_name_length + local_extra_length;
        if payload_start + stored_size > bytes.len() {
            return Err(invalid(ArchiveProblem::Truncated));
        }
        let payload = bytes[payload_start..payload_start + stored_size].to_vec();
        if crc32::checksum(&payload) != checksum {
            return Err(invalid(ArchiveProblem::ChecksumMismatch));
        }
        found.push(Entry { path, data: payload, checksum });
    }
    Ok(found)
}

/// Every entry as a lookup table. A path repeated inside one container is a malformed archive,
/// not a merge: it is rejected rather than silently resolved.
pub fn files(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, CoreError> {
    let mut files = BTreeMap::new();
    for entry in entries(bytes)? {
        if files.insert(entry.path, entry.data).is_some() {
            return Err(invalid(ArchiveProblem::NotAZipContainer));
        }
    }
    Ok(files)
}

/// Scans backwards for the end-of-central-directory record, which is the only structure a zip
/// can be found by: it sits at the tail, after an optional comment.
fn locate_end_of_directory(bytes: &[u8]) -> Result<usize, CoreError> {
    let lowest = bytes.len().saturating_sub(END_OF_DIRECTORY_SIZE + MAXIMUM_COMMENT_SIZE);
    let mut offset = bytes.len() - END_OF_DIRECTORY_SIZE;
    loop {
        if uint32(bytes, offset) == END_OF_DIRECTORY_SIGNATURE {
            let comment_length = usize::from(uint16(bytes, offset + 20));
            if offset + END_OF_DIRECTORY_SIZE + comment_length == bytes.len() {
                return Ok(offset);
            }
        }
        if offset == lowest {
            break;
        }
        offset -= 1;
    }
    // A container that starts like a zip but has lost its tail was cut short; anything else
    // was never a zip to begin with.
    if bytes.len() >= 4 && uint32(bytes, 0) == LOCAL_HEADER_SIGNATURE {
        return Err(invalid(ArchiveProblem::Truncated));
    }
    Err(invalid(ArchiveProblem::NotAZipContainer))
}
