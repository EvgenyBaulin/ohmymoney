//! Everything building or opening an archive can fail with: the core's own errors, the writer's
//! and the cipher's.

use std::fmt;

use core_kit::CoreError;

use crate::archive_manifest::Unreadable;
use crate::cipher::CipherError;
use crate::zip_writer::ZipWriterError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    Core(CoreError),
    Zip(ZipWriterError),
    Cipher(CipherError),
    /// `manifest.json` did not decode: which field, and why.
    Manifest(Unreadable),
}

impl From<CoreError> for ArchiveError {
    fn from(error: CoreError) -> Self {
        ArchiveError::Core(error)
    }
}

impl From<ZipWriterError> for ArchiveError {
    fn from(error: ZipWriterError) -> Self {
        ArchiveError::Zip(error)
    }
}

impl From<CipherError> for ArchiveError {
    fn from(error: CipherError) -> Self {
        ArchiveError::Cipher(error)
    }
}

impl From<Unreadable> for ArchiveError {
    fn from(error: Unreadable) -> Self {
        ArchiveError::Manifest(error)
    }
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArchiveError::Core(error) => write!(f, "{error}"),
            ArchiveError::Zip(error) => write!(f, "{error}"),
            ArchiveError::Cipher(error) => write!(f, "{error:?}"),
            ArchiveError::Manifest(error) => write!(f, "manifest {} {}", error.field, error.problem.raw_value()),
        }
    }
}

impl std::error::Error for ArchiveError {}
