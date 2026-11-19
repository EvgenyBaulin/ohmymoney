//! What a glance at an archive file can tell without a password and without reading it whole:
//! the preview of Finder (space bar) shows this, and nothing else.
//!
//! An archive without a password starts with its manifest — the builder writes `manifest.json`
//! first, stored, sizes in the local header — so the first few kilobytes say the day it was
//! made, the version that made it and how many operations it carries. A file with a password
//! starts with the 48 bytes of `EncryptionHeader`, which hold only how the key is made: the
//! preview says «encrypted». The format is not changed for the preview.

use core_kit::DateOnly;

use crate::archive_manifest::{ArchiveManifest, archive_paths};
use crate::encryption_header::EncryptionHeader;
use crate::zip_reader::{uint16, uint32};

/// How many bytes from the start of the file `read` needs at most: the local header of the
/// manifest and the manifest itself. The manifest lists every entry of the archive with its
/// digest, so it grows with the attachments: about 170 bytes each, and a plain zip holds at most
/// 65 535 entries — some 11 MB.
pub const PREFIX_BYTE_COUNT: usize = 16 * 1024 * 1024;

/// The table whose rows are the operations, as the export names it.
pub const OPERATIONS_TABLE: &str = "transactions";

const LOCAL_HEADER_SIGNATURE: u32 = 0x0403_4B50;
const LOCAL_HEADER_SIZE: usize = 30;

/// What the manifest of an archive without a password says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub created_at: DateOnly,
    pub app_version: String,
    pub schema_version: i64,
    /// Rows of the operations table; `None` for a file that has no such table.
    pub operations: Option<i64>,
    /// How many tables the file carries.
    pub tables: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeekResult {
    /// A password protects the file: what is inside cannot be seen without it.
    Encrypted,
    Plain(Facts),
    /// Not an archive this app writes, or the start of one that is damaged.
    Unreadable,
}

/// Reads the facts from the first bytes of a file (`PREFIX_BYTE_COUNT` of them, or the whole file
/// when it is shorter).
pub fn read(data: &[u8]) -> PeekResult {
    if EncryptionHeader::looks_encrypted(data) {
        return PeekResult::Encrypted;
    }
    let bytes = &data[..data.len().min(PREFIX_BYTE_COUNT)];
    if bytes.len() < LOCAL_HEADER_SIZE || uint32(bytes, 0) != LOCAL_HEADER_SIGNATURE {
        return PeekResult::Unreadable;
    }
    let flags = uint16(bytes, 6);
    let method = uint16(bytes, 8);
    let size = uint32(bytes, 18) as usize;
    let name_length = usize::from(uint16(bytes, 26));
    let extra_length = usize::from(uint16(bytes, 28));
    // Bit 3: the sizes follow the data instead of the header. The app never writes it; a file
    // that does is not one of ours, and its size cannot be known from here.
    if method != 0 || flags & 0x0008 != 0 {
        return PeekResult::Unreadable;
    }
    let name_end = LOCAL_HEADER_SIZE + name_length;
    let data_start = name_end + extra_length;
    if name_end > bytes.len()
        || String::from_utf8_lossy(&bytes[LOCAL_HEADER_SIZE..name_end]) != archive_paths::MANIFEST
        || data_start + size > bytes.len()
    {
        return PeekResult::Unreadable;
    }
    let Ok(manifest) = ArchiveManifest::decode(&bytes[data_start..data_start + size]) else {
        return PeekResult::Unreadable;
    };
    PeekResult::Plain(Facts {
        created_at: manifest.created_at,
        app_version: manifest.app_version.clone(),
        schema_version: manifest.schema_version,
        operations: manifest.row_counts.get(OPERATIONS_TABLE).copied(),
        tables: manifest.row_counts.len() as i64,
    })
}
