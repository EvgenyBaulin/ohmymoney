//! Assembles a transfer archive: the caller hands over the files, the builder computes the
//! digests, writes `manifest.json` and seals the container if a password was given.
//!
//! The result is deterministic. `manifest.json` comes first, the remaining entries follow in
//! sorted path order, so the same data exported twice yields the same bytes and a difference
//! between two archives always means a difference in the data.

use std::collections::BTreeMap;

use core_kit::DateOnly;
use core_kit::model::seams::RandomSource;

use crate::archive_error::ArchiveError;
use crate::archive_manifest::{ArchiveManifest, archive_paths};
use crate::cipher::ArchiveCipher;
use crate::encryption_header::EncryptionHeader;
use crate::sha256;
use crate::zip_writer::{ZipWriter, ZipWriterError};

/// Everything about the archive that the files themselves do not say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub app_version: String,
    pub schema_version: i64,
    pub created_at: DateOnly,
    pub platform: String,
    /// Row count per table, as counted in the database that produced the CSV files.
    pub row_counts: BTreeMap<String, i64>,
}

#[derive(Debug, Clone)]
pub struct ArchiveBuilder {
    pub metadata: Metadata,
    files: BTreeMap<String, Vec<u8>>,
}

impl ArchiveBuilder {
    pub fn new(metadata: Metadata) -> Self {
        ArchiveBuilder { metadata, files: BTreeMap::new() }
    }

    /// The paths added so far, sorted.
    pub fn paths(&self) -> Vec<String> {
        self.files.keys().cloned().collect()
    }

    /// `manifest.json` is produced by the builder and cannot be supplied.
    pub fn add(&mut self, path: &str, data: Vec<u8>) -> Result<(), ZipWriterError> {
        if path == archive_paths::MANIFEST {
            return Err(ZipWriterError::InvalidPath(path.to_string()));
        }
        if self.files.contains_key(path) {
            return Err(ZipWriterError::DuplicatePath(path.to_string()));
        }
        self.files.insert(path.to_string(), data);
        Ok(())
    }

    pub fn add_text(&mut self, path: &str, text: &str) -> Result<(), ZipWriterError> {
        self.add(path, text.as_bytes().to_vec())
    }

    pub fn add_files(&mut self, files: BTreeMap<String, Vec<u8>>) -> Result<(), ZipWriterError> {
        for (path, data) in files {
            self.add(&path, data)?;
        }
        Ok(())
    }

    /// The manifest exactly as it will be written, useful for verifying an export in place.
    pub fn manifest(&self) -> ArchiveManifest {
        let checksums = self.files.iter().map(|(path, data)| (path.clone(), sha256::hex_digest(data))).collect();
        ArchiveManifest::new(
            &self.metadata.app_version,
            self.metadata.schema_version,
            self.metadata.created_at,
            &self.metadata.platform,
            self.metadata.row_counts.clone(),
            checksums,
        )
    }

    /// The plain container. Everything inside is readable by any zip tool: without a password
    /// the data lies in the open, which the application has to say out loud.
    pub fn build(&self) -> Result<Vec<u8>, ZipWriterError> {
        let mut writer = ZipWriter::new(self.metadata.created_at);
        writer.add(archive_paths::MANIFEST, self.manifest().encoded())?;
        for (path, data) in &self.files {
            writer.add(path, data.clone())?;
        }
        writer.finish()
    }

    /// The sealed container: `EncryptionHeader` followed by the sealed zip.
    pub fn build_sealed(
        &self,
        password: &str,
        cipher: &dyn ArchiveCipher,
        salt: &[u8],
        nonce: &[u8],
        iterations: i64,
    ) -> Result<Vec<u8>, ArchiveError> {
        EncryptionHeader::seal(&self.build()?, password, cipher, salt, nonce, iterations)
    }

    /// Same, with salt and nonce drawn from the caller's generator. A nonce must never be reused
    /// with the same key, so the source has to be a real random source in the app.
    pub fn build_sealed_random(
        &self,
        password: &str,
        cipher: &dyn ArchiveCipher,
        random: &mut dyn RandomSource,
        iterations: i64,
    ) -> Result<Vec<u8>, ArchiveError> {
        let salt = EncryptionHeader::make_salt(random);
        let nonce = EncryptionHeader::make_nonce(random);
        self.build_sealed(password, cipher, &salt, &nonce, iterations)
    }
}
