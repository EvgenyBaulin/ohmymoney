//! The clear-text header of an encrypted archive, and the envelope around the sealed zip.
//!
//! An encrypted archive is `header || ciphertext || tag`: 48 bytes that say how the key was
//! derived and which cipher was used, followed by whatever `ArchiveCipher::seal` returned for
//! the zip container. The header is authenticated by nothing on its own — changing it makes the
//! tag check fail, which is reported as a wrong password.
//!
//! Byte layout, little-endian, fixed size:
//!
//! ```text
//!     0   8   magic "OHMYARC1"
//!     8   2   header version (currently 1)
//!     10  2   key derivation identifier (1 = PBKDF2-HMAC-SHA256)
//!     12  2   cipher identifier (1 = AES-256-GCM)
//!     14  2   reserved, must be zero
//!     16  4   PBKDF2 iteration count
//!     20  16  salt
//!     36  12  nonce
//!     48      end of header
//! ```

use core_kit::model::seams::RandomSource;
use core_kit::{ArchiveProblem, CoreError};
use unicode_normalization::UnicodeNormalization;

use crate::archive_error::ArchiveError;
use crate::cipher::ArchiveCipher;
use crate::pbkdf2;
use crate::zip_reader::{uint16, uint32};

pub const MAGIC: &[u8; 8] = b"OHMYARC1";
pub const BYTE_COUNT: usize = 48;
pub const CURRENT_VERSION: u16 = 1;
pub const SALT_BYTE_COUNT: usize = 16;
pub const NONCE_BYTE_COUNT: usize = 12;
pub const KEY_BYTE_COUNT: usize = 32;
/// AES-GCM appends a 128-bit authentication tag to the ciphertext.
pub const TAG_BYTE_COUNT: usize = 16;
/// OWASP's Password Storage Cheat Sheet recommends 600 000 iterations for PBKDF2-HMAC-SHA256.
/// The count travels inside the header, so raising it later keeps old archives readable.
pub const RECOMMENDED_ITERATIONS: i64 = 600_000;
/// Guard rail for a header that arrives from outside: below one PBKDF2 is undefined, and an
/// absurdly large count would only be a way to make the application hang (50 million take a
/// minute or more). Our format always writes 600 000.
pub const ITERATION_BOUNDS: std::ops::RangeInclusive<i64> = 1..=10_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDerivation {
    Pbkdf2HmacSha256 = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CipherSuite {
    Aes256Gcm = 1,
}

fn invalid(reason: ArchiveProblem) -> CoreError {
    CoreError::InvalidArchive { reason }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptionHeader {
    pub version: u16,
    pub key_derivation: KeyDerivation,
    pub cipher_suite: CipherSuite,
    pub iterations: i64,
    pub salt: Vec<u8>,
    pub nonce: Vec<u8>,
}

impl EncryptionHeader {
    /// A header of the current version, PBKDF2 and AES-256-GCM.
    pub fn new(iterations: i64, salt: &[u8], nonce: &[u8]) -> Result<Self, CoreError> {
        Self::with(CURRENT_VERSION, KeyDerivation::Pbkdf2HmacSha256, CipherSuite::Aes256Gcm, iterations, salt, nonce)
    }

    pub fn with(
        version: u16,
        key_derivation: KeyDerivation,
        cipher_suite: CipherSuite,
        iterations: i64,
        salt: &[u8],
        nonce: &[u8],
    ) -> Result<Self, CoreError> {
        if salt.len() != SALT_BYTE_COUNT
            || nonce.len() != NONCE_BYTE_COUNT
            || !ITERATION_BOUNDS.contains(&iterations)
            || version != CURRENT_VERSION
        {
            return Err(invalid(ArchiveProblem::UnsupportedFormatVersion));
        }
        Ok(EncryptionHeader {
            version,
            key_derivation,
            cipher_suite,
            iterations,
            salt: salt.to_vec(),
            nonce: nonce.to_vec(),
        })
    }

    pub fn encoded(&self) -> Vec<u8> {
        let mut output = Vec::with_capacity(BYTE_COUNT);
        output.extend_from_slice(MAGIC);
        output.extend_from_slice(&self.version.to_le_bytes());
        output.extend_from_slice(&(self.key_derivation as u16).to_le_bytes());
        output.extend_from_slice(&(self.cipher_suite as u16).to_le_bytes());
        output.extend_from_slice(&0u16.to_le_bytes()); // reserved
        output.extend_from_slice(&(self.iterations as u32).to_le_bytes());
        output.extend_from_slice(&self.salt);
        output.extend_from_slice(&self.nonce);
        output
    }

    /// Recognises the magic without parsing anything else, so the application can ask for a
    /// password before it tries to open the file.
    pub fn looks_encrypted(data: &[u8]) -> bool {
        data.starts_with(MAGIC)
    }

    pub fn decode(data: &[u8]) -> Result<EncryptionHeader, CoreError> {
        if !Self::looks_encrypted(data) {
            return Err(invalid(ArchiveProblem::NotAZipContainer));
        }
        if data.len() < BYTE_COUNT {
            return Err(invalid(ArchiveProblem::Truncated));
        }
        let bytes = &data[..BYTE_COUNT];
        let version = uint16(bytes, 8);
        let derivation = match uint16(bytes, 10) {
            1 => KeyDerivation::Pbkdf2HmacSha256,
            _ => return Err(invalid(ArchiveProblem::UnsupportedFormatVersion)),
        };
        let suite = match uint16(bytes, 12) {
            1 => CipherSuite::Aes256Gcm,
            _ => return Err(invalid(ArchiveProblem::UnsupportedFormatVersion)),
        };
        if version != CURRENT_VERSION || uint16(bytes, 14) != 0 {
            return Err(invalid(ArchiveProblem::UnsupportedFormatVersion));
        }
        let iterations = i64::from(uint32(bytes, 16));
        Self::with(version, derivation, suite, iterations, &bytes[20..36], &bytes[36..48])
    }

    /// Stretches the password into the 256-bit content key. The password is the UTF-8 of its NFC
    /// form: «й» typed on the keyboard and «й» pasted from a file name as «и» with a combining
    /// breve are one password, and have to be one key on every machine and in every
    /// implementation.
    pub fn derive_key(&self, password: &str) -> Vec<u8> {
        self.derive_key_from_bytes(&password_bytes(password))
    }

    fn derive_key_from_bytes(&self, password: &[u8]) -> Vec<u8> {
        match self.key_derivation {
            // The header keeps the count within its bounds, so the key is always there.
            KeyDerivation::Pbkdf2HmacSha256 => {
                pbkdf2::derive_key(password, &self.salt, self.iterations as u32, KEY_BYTE_COUNT).unwrap_or_default()
            }
        }
    }

    // MARK: - Envelope

    /// Wraps `payload` into `header || sealed`.
    pub fn seal(
        payload: &[u8],
        password: &str,
        cipher: &dyn ArchiveCipher,
        salt: &[u8],
        nonce: &[u8],
        iterations: i64,
    ) -> Result<Vec<u8>, ArchiveError> {
        let header = EncryptionHeader::new(iterations, salt, nonce)?;
        let key = header.derive_key(password);
        let sealed = cipher.seal(payload, &key, nonce)?;
        let mut output = header.encoded();
        output.extend_from_slice(&sealed);
        Ok(output)
    }

    /// Unwraps `header || sealed`. A failing tag cannot tell a wrong password from a tampered
    /// file, and both deserve the same answer, so anything the cipher rejects is reported as
    /// `wrongPassword`. Only damage that is visible without the key — a file too short to hold
    /// a header and a tag — is reported as `truncated`.
    pub fn open(container: &[u8], password: &str, cipher: &dyn ArchiveCipher) -> Result<Vec<u8>, CoreError> {
        let header = Self::decode(container)?;
        if container.len() < BYTE_COUNT + TAG_BYTE_COUNT {
            return Err(invalid(ArchiveProblem::Truncated));
        }
        let sealed = &container[BYTE_COUNT..];
        let normalized = password_bytes(password);
        // Archives written before 24.09.2026 hashed the password as it was typed. When that was
        // not NFC, those bytes are tried as well, so such an archive still opens with it.
        let mut candidates = vec![normalized.clone()];
        let as_typed = password.as_bytes().to_vec();
        if as_typed != normalized {
            candidates.push(as_typed);
        }
        for bytes in candidates {
            let key = header.derive_key_from_bytes(&bytes);
            if let Ok(payload) = cipher.open(sealed, &key, &header.nonce) {
                return Ok(payload);
            }
        }
        Err(invalid(ArchiveProblem::WrongPassword))
    }

    // MARK: - Random material

    /// Fresh salt for one archive.
    pub fn make_salt(source: &mut dyn RandomSource) -> Vec<u8> {
        random_bytes(SALT_BYTE_COUNT, source)
    }

    /// Fresh nonce for one archive. AES-GCM breaks if a nonce is ever reused with the same key,
    /// so it is drawn again for every single export.
    pub fn make_nonce(source: &mut dyn RandomSource) -> Vec<u8> {
        random_bytes(NONCE_BYTE_COUNT, source)
    }
}

/// The bytes the format hashes for `password`: UTF-8 of Unicode Normalization Form C.
pub fn password_bytes(password: &str) -> Vec<u8> {
    password.nfc().collect::<String>().into_bytes()
}

/// Bytes from 64-bit words, the low byte of each word first.
pub(crate) fn random_bytes(count: usize, source: &mut dyn RandomSource) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(count);
    while bytes.len() < count {
        let mut word = source.next_u64();
        for _ in 0..8 {
            if bytes.len() == count {
                break;
            }
            bytes.push(word as u8);
            word >>= 8;
        }
    }
    bytes
}
