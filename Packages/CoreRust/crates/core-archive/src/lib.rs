//! The transfer archive of the OhMyMoney core and what lives beside it: the zip container, its
//! manifest, the encryption envelope (PBKDF2-HMAC-SHA256 and AES-256-GCM), the key of the
//! exchange between devices and its recovery code, the files of attachments, the rules of
//! keeping backups and the rules of privacy. A port of the Swift target `CoreArchive`: the same
//! bytes, the same refusals, the same names.
//!
//! Nothing here panics on data, and nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod archive_builder;
pub mod archive_error;
pub mod archive_manifest;
pub mod archive_opener;
pub mod archive_peek;
pub mod attachments;
pub mod backups;
pub mod cipher;
pub mod crc32;
pub mod encryption_header;
pub mod hkdf;
pub mod hmac_sha256;
pub mod json;
pub mod pbkdf2;
pub mod privacy;
pub mod sha256;
pub mod sync_key;
pub mod zip_reader;
pub mod zip_writer;

pub use archive_builder::{ArchiveBuilder, Metadata};
pub use archive_error::ArchiveError;
pub use archive_manifest::{ArchiveManifest, Problem, Unreadable, archive_paths};
pub use archive_opener::OpenedArchive;
pub use cipher::{Aes256GcmCipher, ArchiveCipher, CipherError};
pub use encryption_header::EncryptionHeader;
pub use zip_writer::{ZipWriter, ZipWriterError};
