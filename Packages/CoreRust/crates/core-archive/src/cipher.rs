//! The cipher of the sealed archive. The Swift core takes it from the platform (CryptoKit on
//! Apple systems) through this seam; the Rust core has its own AES-256-GCM (RustCrypto's
//! `aes-gcm`), checked against the published GCM vectors, and keeps the seam so a test can put a
//! stand-in in its place.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use core_kit::{ArchiveProblem, CoreError};

use crate::encryption_header::{KEY_BYTE_COUNT, NONCE_BYTE_COUNT, TAG_BYTE_COUNT};

/// Why a cipher refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CipherError {
    /// The key or the nonce has the wrong length.
    BadParameters,
    /// What was sealed is shorter than its tag.
    SealedTooShort,
    /// The tag does not match: a wrong key, or an edited file.
    AuthenticationFailed,
    /// A refusal of a cipher with reasons of its own.
    Other(String),
}

/// Seals and opens one blob: the output of `seal` is `ciphertext || tag`, the tag 16 bytes.
pub trait ArchiveCipher {
    fn seal(&self, plaintext: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, CipherError>;
    fn open(&self, sealed: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, CipherError>;

    /// The same with associated data: bytes the tag covers without being in the ciphertext (the
    /// name of a journal file). A cipher written before associated data refuses any.
    fn seal_authenticating(
        &self,
        plaintext: &[u8],
        key: &[u8],
        nonce: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, CipherError> {
        if !aad.is_empty() {
            return Err(CipherError::Other("associated data unsupported".into()));
        }
        self.seal(plaintext, key, nonce)
    }

    fn open_authenticating(&self, sealed: &[u8], key: &[u8], nonce: &[u8], aad: &[u8]) -> Result<Vec<u8>, CipherError> {
        if !aad.is_empty() {
            return Err(CipherError::Other("associated data unsupported".into()));
        }
        self.open(sealed, key, nonce)
    }
}

/// AES-256-GCM with a 96-bit nonce and a 128-bit tag, no associated data: the cipher of the
/// format, the same bytes CryptoKit's `AES.GCM.seal` gives as `ciphertext + tag`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Aes256GcmCipher;

impl Aes256GcmCipher {
    fn cipher(key: &[u8], nonce: &[u8]) -> Result<Aes256Gcm, CipherError> {
        if key.len() != KEY_BYTE_COUNT || nonce.len() != NONCE_BYTE_COUNT {
            return Err(CipherError::BadParameters);
        }
        Ok(Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key)))
    }
}

impl ArchiveCipher for Aes256GcmCipher {
    fn seal(&self, plaintext: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, CipherError> {
        let cipher = Self::cipher(key, nonce)?;
        cipher.encrypt(Nonce::from_slice(nonce), plaintext).map_err(|_| CipherError::BadParameters)
    }

    fn open(&self, sealed: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, CipherError> {
        if sealed.len() < TAG_BYTE_COUNT {
            return Err(CipherError::SealedTooShort);
        }
        let cipher = Self::cipher(key, nonce)?;
        cipher.decrypt(Nonce::from_slice(nonce), sealed).map_err(|_| CipherError::AuthenticationFailed)
    }

    fn seal_authenticating(
        &self,
        plaintext: &[u8],
        key: &[u8],
        nonce: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, CipherError> {
        let cipher = Self::cipher(key, nonce)?;
        cipher
            .encrypt(Nonce::from_slice(nonce), Payload { msg: plaintext, aad })
            .map_err(|_| CipherError::BadParameters)
    }

    fn open_authenticating(&self, sealed: &[u8], key: &[u8], nonce: &[u8], aad: &[u8]) -> Result<Vec<u8>, CipherError> {
        if sealed.len() < TAG_BYTE_COUNT {
            return Err(CipherError::SealedTooShort);
        }
        let cipher = Self::cipher(key, nonce)?;
        cipher
            .decrypt(Nonce::from_slice(nonce), Payload { msg: sealed, aad })
            .map_err(|_| CipherError::AuthenticationFailed)
    }
}

impl From<CipherError> for CoreError {
    /// A wrong password and a tampered file are indistinguishable by design.
    fn from(error: CipherError) -> Self {
        match error {
            CipherError::SealedTooShort => CoreError::InvalidArchive { reason: ArchiveProblem::Truncated },
            _ => CoreError::InvalidArchive { reason: ArchiveProblem::WrongPassword },
        }
    }
}
