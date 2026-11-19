//! A journal file or a snapshot sealed with AES-256-GCM under a key of the sync key.
//!
//! ```text
//! "OMMSEAL1" (8 bytes) · nonce (12 bytes) · ciphertext · tag (16 bytes)
//! ```
//!
//! The format is the core's, so every platform reads the same bytes with its own AES-GCM; the
//! Rust core seals with its own (`core_archive::Aes256GcmCipher`). Every file takes a fresh
//! random nonce. Opening checks the tag first: a wrong key and a changed byte are the same
//! failure, and nothing of such a file is used.
//!
//! A file that does not start with the magic is read as it is when it is plain JSON
//! (`accepts_plain`): the journal files written before sealing existed stay readable for ever.

use core_archive::ArchiveCipher;

use crate::sync_format::{PayloadCodec, SeamError, SyncError};

/// Where a sealed file takes its nonce from: the system's generator in the app, a fixed one in a
/// test.
pub type NonceSource = Box<dyn Fn() -> Vec<u8> + Send + Sync>;

pub struct SealedPayloadCodec {
    cipher: Box<dyn ArchiveCipher + Send + Sync>,
    key: Vec<u8>,
    accepts_plain: bool,
    make_nonce: NonceSource,
}

impl SealedPayloadCodec {
    pub const MAGIC: &'static [u8; 8] = b"OMMSEAL1";
    pub const NONCE_BYTE_COUNT: usize = 12;
    pub const TAG_BYTE_COUNT: usize = 16;

    /// `key` is 32 bytes (`SyncKey::key(for:)`), the nonce from the system's generator.
    pub fn new(cipher: Box<dyn ArchiveCipher + Send + Sync>, key: &[u8], accepts_plain: bool) -> SealedPayloadCodec {
        Self::with_nonces(cipher, key, accepts_plain, Box::new(Self::random_nonce))
    }

    /// The same with the nonces of `make_nonce`: for tests.
    pub fn with_nonces(
        cipher: Box<dyn ArchiveCipher + Send + Sync>,
        key: &[u8],
        accepts_plain: bool,
        make_nonce: NonceSource,
    ) -> SealedPayloadCodec {
        SealedPayloadCodec { cipher, key: key.to_vec(), accepts_plain, make_nonce }
    }

    /// Twelve bytes of the system's generator.
    pub fn random_nonce() -> Vec<u8> {
        let mut nonce = vec![0u8; Self::NONCE_BYTE_COUNT];
        if getrandom::fill(&mut nonce).is_err() {
            // No generator: a nonce of the wrong length, which `encode` refuses rather than
            // sealing with a predictable one.
            return Vec::new();
        }
        nonce
    }

    /// Whether `data` is sealed by this format (whatever the key).
    pub fn is_sealed(data: &[u8]) -> bool {
        data.starts_with(Self::MAGIC)
    }
}

impl PayloadCodec for SealedPayloadCodec {
    fn encode(&self, plain: &[u8]) -> Result<Vec<u8>, SeamError> {
        let nonce = (self.make_nonce)();
        if nonce.len() != Self::NONCE_BYTE_COUNT || self.key.len() != 32 {
            return Err(Box::new(SyncError::Codec));
        }
        let sealed = self.cipher.seal(plain, &self.key, &nonce).map_err(|error| format!("{error:?}"))?;
        let mut out = Self::MAGIC.to_vec();
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    fn decode(&self, stored: &[u8]) -> Result<Vec<u8>, SeamError> {
        if !Self::is_sealed(stored) {
            // A file of before sealing: JSON, which always opens with a brace.
            if self.accepts_plain && stored.first() == Some(&b'{') {
                return Ok(stored.to_vec());
            }
            return Err(Box::new(SyncError::Codec));
        }
        let body = &stored[Self::MAGIC.len()..];
        if body.len() < Self::NONCE_BYTE_COUNT + Self::TAG_BYTE_COUNT || self.key.len() != 32 {
            return Err(Box::new(SyncError::Codec));
        }
        let (nonce, sealed) = body.split_at(Self::NONCE_BYTE_COUNT);
        self.cipher.open(sealed, &self.key, nonce).map_err(|_| Box::new(SyncError::Codec) as SeamError)
    }
}
