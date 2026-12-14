//! A journal file or a snapshot sealed with AES-256-GCM under a key of the sync key.
//!
//! ```text
//! "OMMSEAL1" (8 bytes) · nonce (12 bytes) · ciphertext · tag (16 bytes)
//! "OMMSEAL2" (8 bytes) · nonce (12 bytes) · ciphertext · tag (16 bytes)
//! ```
//!
//! The second envelope is the first with the file's name (UTF-8) as associated data: the tag
//! covers the name, so the file opens under its own name and nowhere else. Both are read for
//! ever: a file of the first envelope opens without a name, one of the second only with the name
//! it was found under.
//!
//! The format is the core's, so every platform reads the same bytes with its own AES-GCM; the
//! Rust core seals with its own (`core_archive::Aes256GcmCipher`). Every file takes a fresh
//! random nonce. Opening checks the tag first: a wrong key, a changed byte and another name are
//! the same failure, and nothing of such a file is used.
//!
//! A file that does not start with a magic is read as it is when it is plain JSON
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
    /// The first envelope, without the name.
    pub const MAGIC: &'static [u8; 8] = b"OMMSEAL1";
    /// The second envelope, the name in the tag.
    pub const NAMED_MAGIC: &'static [u8; 8] = b"OMMSEAL2";
    /// The newest envelope this build opens, as a journal file announces it.
    pub const NEWEST_ENVELOPE: i64 = 2;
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

    /// Which envelope `data` is sealed in: 1, 2, or `None` for a file that is not sealed.
    pub fn envelope(data: &[u8]) -> Option<i64> {
        if data.starts_with(Self::MAGIC) {
            Some(1)
        } else if data.starts_with(Self::NAMED_MAGIC) {
            Some(2)
        } else {
            None
        }
    }

    /// Whether `data` is sealed by this format, in either envelope (whatever the key).
    pub fn is_sealed(data: &[u8]) -> bool {
        Self::envelope(data).is_some()
    }

    fn seal(&self, plain: &[u8], magic: &[u8; 8], aad: &[u8]) -> Result<Vec<u8>, SeamError> {
        let nonce = (self.make_nonce)();
        if nonce.len() != Self::NONCE_BYTE_COUNT || self.key.len() != 32 {
            return Err(Box::new(SyncError::Codec));
        }
        let sealed = if aad.is_empty() {
            self.cipher.seal(plain, &self.key, &nonce)
        } else {
            self.cipher.seal_authenticating(plain, &self.key, &nonce, aad)
        }
        .map_err(|_| Box::new(SyncError::Codec) as SeamError)?;
        let mut out = magic.to_vec();
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    fn open(&self, stored: &[u8], name: Option<&str>) -> Result<Vec<u8>, SeamError> {
        let Some(envelope) = Self::envelope(stored) else {
            // A file of before sealing: JSON, which always opens with a brace.
            if self.accepts_plain && stored.first() == Some(&b'{') {
                return Ok(stored.to_vec());
            }
            return Err(Box::new(SyncError::Codec));
        };
        let body = &stored[Self::MAGIC.len()..];
        if body.len() < Self::NONCE_BYTE_COUNT + Self::TAG_BYTE_COUNT || self.key.len() != 32 {
            return Err(Box::new(SyncError::Codec));
        }
        let (nonce, sealed) = body.split_at(Self::NONCE_BYTE_COUNT);
        let opened = match (envelope, name) {
            (1, _) => self.cipher.open(sealed, &self.key, nonce),
            // Without the name there is nothing to check the tag against.
            (_, None) => return Err(Box::new(SyncError::Codec)),
            (_, Some(name)) => self.cipher.open_authenticating(sealed, &self.key, nonce, name.as_bytes()),
        };
        opened.map_err(|_| Box::new(SyncError::Codec) as SeamError)
    }
}

impl PayloadCodec for SealedPayloadCodec {
    /// The first envelope: for snapshots, and for journals while some device can not read the
    /// second.
    fn encode(&self, plain: &[u8]) -> Result<Vec<u8>, SeamError> {
        self.seal(plain, Self::MAGIC, &[])
    }

    /// Opens the first envelope; the second needs its name (`decode_named`).
    fn decode(&self, stored: &[u8]) -> Result<Vec<u8>, SeamError> {
        self.open(stored, None)
    }

    /// The second envelope, bound to `name`.
    fn encode_named(&self, plain: &[u8], name: &str) -> Result<Vec<u8>, SeamError> {
        self.seal(plain, Self::NAMED_MAGIC, name.as_bytes())
    }

    /// Opens either envelope of a file found under `name`.
    fn decode_named(&self, stored: &[u8], name: &str) -> Result<Vec<u8>, SeamError> {
        self.open(stored, Some(name))
    }
}
