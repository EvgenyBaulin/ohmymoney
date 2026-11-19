//! Opens a transfer archive and refuses everything that is not exactly what it claims to be:
//! unknown format version, wrong password, damaged container, digest that does not match, row
//! count that does not match.
//!
//! A schema older than the running application is fine — the migration happens outside, on the
//! extracted database. A newer schema is refused: the application cannot invent tables it does
//! not know about yet.

use std::collections::BTreeMap;

use core_kit::{ArchiveProblem, CoreError};

use crate::archive_error::ArchiveError;
use crate::archive_manifest::{ArchiveManifest, CURRENT_FORMAT_VERSION, archive_paths};
use crate::cipher::ArchiveCipher;
use crate::encryption_header::EncryptionHeader;
use crate::{sha256, zip_reader};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedArchive {
    pub manifest: ArchiveManifest,
    /// Every entry except `manifest.json`, keyed by its path inside the container.
    pub files: BTreeMap<String, Vec<u8>>,
}

impl OpenedArchive {
    pub fn database(&self) -> Option<&Vec<u8>> {
        self.files.get(archive_paths::DATABASE)
    }

    pub fn settings(&self) -> Option<&Vec<u8>> {
        self.files.get(archive_paths::SETTINGS)
    }

    pub fn csv(&self, table: &str) -> Option<&Vec<u8>> {
        self.files.get(&archive_paths::csv(table))
    }

    pub fn csv_tables(&self) -> Vec<String> {
        let mut tables: Vec<String> = self.files.keys().filter_map(|p| archive_paths::table_for_csv_path(p)).collect();
        tables.sort();
        tables
    }
}

fn invalid(reason: ArchiveProblem) -> CoreError {
    CoreError::InvalidArchive { reason }
}

/// True when the file starts with the encrypted-archive magic, so the application knows to ask
/// for a password before it does anything else.
pub fn is_encrypted(data: &[u8]) -> bool {
    EncryptionHeader::looks_encrypted(data)
}

/// Opens a container that is not encrypted. `supported_schema_version` is the newest schema
/// this build understands.
pub fn open(data: &[u8], supported_schema_version: i64) -> Result<OpenedArchive, ArchiveError> {
    if is_encrypted(data) {
        // The file is fine, the password is simply not there yet: the caller asks for one and
        // comes back through the other entry point.
        return Err(invalid(ArchiveProblem::WrongPassword).into());
    }
    verify(data, supported_schema_version)
}

/// Opens an encrypted container. A password that does not match, and a file somebody edited
/// after it was written, both end as `wrongPassword`: the authentication tag cannot tell them
/// apart and neither can we.
pub fn open_sealed(
    data: &[u8],
    password: &str,
    cipher: &dyn ArchiveCipher,
    supported_schema_version: i64,
) -> Result<OpenedArchive, ArchiveError> {
    let payload = EncryptionHeader::open(data, password, cipher)?;
    verify(&payload, supported_schema_version)
}

/// Checks a plain zip payload against its own manifest.
/// A manifest that does not decode is reported with its field (`ArchiveError::Manifest`), so
/// the journal of a refused archive can say what another writer got wrong.
fn verify(container: &[u8], supported_schema_version: i64) -> Result<OpenedArchive, ArchiveError> {
    let mut files = zip_reader::files(container)?;
    let manifest_data = files.remove(archive_paths::MANIFEST).ok_or(invalid(ArchiveProblem::ManifestMissing))?;
    let manifest = ArchiveManifest::decode(&manifest_data)?;

    if manifest.format_version < 1 {
        return Err(invalid(ArchiveProblem::ManifestUnreadable).into());
    }
    if manifest.format_version > CURRENT_FORMAT_VERSION {
        return Err(invalid(ArchiveProblem::UnsupportedFormatVersion).into());
    }
    if manifest.schema_version > supported_schema_version {
        return Err(CoreError::UnsupportedSchemaVersion {
            found: manifest.schema_version,
            supported: supported_schema_version,
        }
        .into());
    }
    verify_checksums(&manifest, &files)?;
    verify_row_counts(&manifest, &files)?;
    Ok(OpenedArchive { manifest, files })
}

/// Every file must be listed, and every listed file must be there with the right digest. An
/// entry nobody vouched for is as suspicious as one that changed.
pub fn verify_checksums(manifest: &ArchiveManifest, files: &BTreeMap<String, Vec<u8>>) -> Result<(), CoreError> {
    if manifest.checksums.len() != files.len() {
        return Err(invalid(ArchiveProblem::ChecksumMismatch));
    }
    for (path, expected) in &manifest.checksums {
        let data = files.get(path).ok_or(invalid(ArchiveProblem::ChecksumMismatch))?;
        if sha256::hex_digest(data) != swift_lowercased(expected) {
            return Err(invalid(ArchiveProblem::ChecksumMismatch));
        }
    }
    Ok(())
}

/// `String.lowercased()`: full Unicode lower case, which for a hex digest is the ASCII one.
fn swift_lowercased(text: &str) -> String {
    text.to_lowercase()
}

/// Compares the row counts in the manifest with the CSV files that are actually there. A
/// counted table without a CSV file in the container is not checked: its rows live only in the
/// database snapshot, which its digest vouches for as a whole.
pub fn verify_row_counts(manifest: &ArchiveManifest, files: &BTreeMap<String, Vec<u8>>) -> Result<(), CoreError> {
    for (table, expected) in &manifest.row_counts {
        let Some(csv) = files.get(&archive_paths::csv(table)) else { continue };
        if *expected < 0 || count_csv_rows(csv) != *expected {
            return Err(invalid(ArchiveProblem::RowCountMismatch));
        }
    }
    Ok(())
}

/// Counts data rows in an RFC 4180 file: records separated by line breaks, with breaks inside
/// quoted fields not counting, minus the header row. A trailing line break does not open a
/// record of its own, and neither does a blank line — nothing between two breaks, not even
/// quotes — which the CSV reader and `pandas.read_csv` skip as well. A UTF-8 byte-order mark at
/// the very start is skipped, as the reader skips it.
pub fn count_csv_rows(data: &[u8]) -> i64 {
    let mut records: i64 = 0;
    let mut quoted = false;
    let mut saw_content = false;
    let mut previous_was_carriage_return = false;
    let body = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    for &byte in body {
        if quoted {
            if byte == 0x22 {
                quoted = false;
            }
            saw_content = true;
            previous_was_carriage_return = false;
            continue;
        }
        match byte {
            0x22 => {
                // quotation mark opens a field that may contain line breaks
                quoted = true;
                saw_content = true;
                previous_was_carriage_return = false;
            }
            0x0D => {
                if saw_content {
                    records += 1;
                }
                saw_content = false;
                previous_was_carriage_return = true;
            }
            0x0A => {
                if previous_was_carriage_return {
                    previous_was_carriage_return = false; // the line feed of a CRLF pair
                } else {
                    if saw_content {
                        records += 1;
                    }
                    saw_content = false;
                }
            }
            _ => {
                saw_content = true;
                previous_was_carriage_return = false;
            }
        }
    }
    if saw_content {
        records += 1; // last record without a trailing break
    }
    (records - 1).max(0) // the header is not data
}
