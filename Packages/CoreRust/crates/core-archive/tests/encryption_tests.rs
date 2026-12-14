//! The encrypted archive envelope.
#![allow(non_snake_case)]

mod common;

use common::{SplitMix64, TestCipher, bytes, repeated, sample_builder, sample_builder_with};
use core_archive::archive_opener;
use core_archive::cipher::ArchiveCipher;
use core_archive::encryption_header::{self as header_constants, CipherSuite, EncryptionHeader, KeyDerivation};
use core_archive::pbkdf2;
use core_archive::{ArchiveError, zip_reader};
use core_kit::{ArchiveProblem, CoreError, DateOnly};

const SUPPORTED: i64 = 7;
/// The real default is 600 000; the tests use a small count so the suite stays quick.
const ITERATIONS: i64 = 1_000;

fn salt() -> Vec<u8> {
    repeated(0xA5, 16)
}

fn nonce() -> Vec<u8> {
    repeated(0x5A, 12)
}

fn invalid(reason: ArchiveProblem) -> CoreError {
    CoreError::InvalidArchive { reason }
}

fn archive_invalid(reason: ArchiveProblem) -> ArchiveError {
    ArchiveError::Core(invalid(reason))
}

fn header() -> EncryptionHeader {
    EncryptionHeader::new(header_constants::RECOMMENDED_ITERATIONS, &salt(), &nonce()).unwrap()
}

fn sealed_sample(password: &str) -> Vec<u8> {
    sample_builder().build_sealed(password, &TestCipher, &salt(), &nonce(), ITERATIONS).unwrap()
}

#[test]
fn headerParametersFollowTheCurrentRecommendation() {
    // OWASP: 600 000 iterations for PBKDF2-HMAC-SHA256.
    assert_eq!(header_constants::RECOMMENDED_ITERATIONS, 600_000);
    assert_eq!(header_constants::SALT_BYTE_COUNT, 16);
    assert_eq!(header_constants::NONCE_BYTE_COUNT, 12);
    assert_eq!(header_constants::KEY_BYTE_COUNT, 32);
    assert_eq!(header_constants::TAG_BYTE_COUNT, 16);
    assert_eq!(header_constants::BYTE_COUNT, 48);
}

#[test]
fn headerRoundTripsThroughItsBytes() {
    let header = EncryptionHeader::new(600_000, &salt(), &nonce()).unwrap();
    let encoded = header.encoded();
    assert_eq!(encoded.len(), header_constants::BYTE_COUNT);
    assert_eq!(&encoded[..8], b"OHMYARC1");
    assert_eq!(EncryptionHeader::decode(&encoded).unwrap(), header);
    let decoded = EncryptionHeader::decode(&encoded).unwrap();
    assert_eq!(decoded.version, 1);
    assert_eq!(decoded.key_derivation, KeyDerivation::Pbkdf2HmacSha256);
    assert_eq!(decoded.cipher_suite, CipherSuite::Aes256Gcm);
    assert_eq!(decoded.iterations, 600_000);
    assert_eq!(decoded.salt, salt());
    assert_eq!(decoded.nonce, nonce());
}

#[test]
fn headerRejectsMaterialOfTheWrongSize() {
    let refused = Err(invalid(ArchiveProblem::UnsupportedFormatVersion));
    assert_eq!(EncryptionHeader::new(600_000, &repeated(0x01, 15), &repeated(0x02, 12)), refused);
    assert_eq!(EncryptionHeader::new(600_000, &repeated(0x01, 16), &repeated(0x02, 16)), refused);
    assert_eq!(EncryptionHeader::new(0, &repeated(0x01, 16), &repeated(0x02, 12)), refused);
}

#[test]
fn headerRejectsAnUnknownKeyDerivationOrCipher() {
    let mut encoded = header().encoded();
    encoded[10] = 9; // unknown key derivation identifier
    assert_eq!(EncryptionHeader::decode(&encoded), Err(invalid(ArchiveProblem::UnsupportedFormatVersion)));
    let mut other = header().encoded();
    other[12] = 9; // unknown cipher identifier
    assert_eq!(EncryptionHeader::decode(&other), Err(invalid(ArchiveProblem::UnsupportedFormatVersion)));
}

#[test]
fn aFileWithoutTheMagicIsNotAnEncryptedArchive() {
    let plain = sample_builder().build().unwrap();
    assert!(!archive_opener::is_encrypted(&plain));
    assert_eq!(EncryptionHeader::decode(&plain), Err(invalid(ArchiveProblem::NotAZipContainer)));
}

#[test]
fn keyDerivationIsPbkdf2OverThePasswordAndSalt() {
    let header = EncryptionHeader::new(ITERATIONS, &salt(), &nonce()).unwrap();
    let expected = pbkdf2::derive_key_text("correct horse", &salt(), ITERATIONS as u32, 32).unwrap();
    assert_eq!(header.derive_key("correct horse"), expected);
    assert_eq!(header.derive_key("correct horse").len(), 32);
    assert_ne!(header.derive_key("wrong horse"), expected);
}

/// «й» typed on the keyboard is one scalar (NFC); pasted from a file name it can be «и» and a
/// combining breve (NFD). Both look the same and are the same password.
const COMPOSED: &str = "\u{043F}\u{0430}\u{0440}\u{043E}\u{043B}\u{044C} \u{0439}";
const DECOMPOSED: &str = "\u{043F}\u{0430}\u{0440}\u{043E}\u{043B}\u{044C} \u{0438}\u{0306}";

#[test]
fn theKeyComesFromTheNFCFormOfThePassword() {
    assert_ne!(COMPOSED.as_bytes(), DECOMPOSED.as_bytes());
    let header = EncryptionHeader::new(ITERATIONS, &salt(), &nonce()).unwrap();
    let nfc = pbkdf2::derive_key(COMPOSED.as_bytes(), &salt(), ITERATIONS as u32, 32).unwrap();
    assert_eq!(header.derive_key(COMPOSED), nfc);
    assert_eq!(header.derive_key(DECOMPOSED), nfc);
    // The bytes the archive format gives for the Windows reader.
    assert_eq!(header_constants::password_bytes(DECOMPOSED), bytes("d0 bf d0 b0 d1 80 d0 be d0 bb d1 8c 20 d0 b9"));
}

#[test]
fn anArchiveLockedWithOneFormOpensWithTheOther() {
    let builder = sample_builder();
    for (written, typed) in [(DECOMPOSED, COMPOSED), (COMPOSED, DECOMPOSED)] {
        let sealed = builder.build_sealed(written, &TestCipher, &salt(), &nonce(), ITERATIONS).unwrap();
        let archive = archive_opener::open_sealed(&sealed, typed, &TestCipher, SUPPORTED).unwrap();
        assert_eq!(archive.manifest, builder.manifest());
    }
}

/// An archive written before the password was normalised has its key from the bytes as they
/// were typed. When they were not NFC, the opening tries them too, so it still opens.
#[test]
fn anArchiveLockedWithTheBytesOfADecomposedPasswordStillOpens() {
    let payload = sample_builder().build().unwrap();
    let header = EncryptionHeader::new(ITERATIONS, &salt(), &nonce()).unwrap();
    let as_typed = pbkdf2::derive_key(DECOMPOSED.as_bytes(), &salt(), ITERATIONS as u32, 32).unwrap();
    let mut container = header.encoded();
    container.extend(TestCipher.seal(&payload, &as_typed, &nonce()).unwrap());
    assert_eq!(EncryptionHeader::open(&container, DECOMPOSED, &TestCipher).unwrap(), payload);
    assert_eq!(EncryptionHeader::open(&container, "parol", &TestCipher), Err(invalid(ArchiveProblem::WrongPassword)));
}

#[test]
fn sealedArchiveOpensWithTheRightPassword() {
    let builder = sample_builder();
    let sealed = builder.build_sealed("пароль", &TestCipher, &salt(), &nonce(), ITERATIONS).unwrap();
    assert!(archive_opener::is_encrypted(&sealed));
    assert_eq!(sealed.len(), header_constants::BYTE_COUNT + builder.build().unwrap().len() + 16);
    let archive = archive_opener::open_sealed(&sealed, "пароль", &TestCipher, SUPPORTED).unwrap();
    assert_eq!(archive.manifest, builder.manifest());
    assert_eq!(archive.database(), Some(&vec![0x53, 0x51, 0x4C, 0x69, 0x74, 0x65]));
    assert_eq!(archive.settings(), Some(&b"{\"language\":\"ru\"}".to_vec()));
}

#[test]
fn theContainerIsNotReadableWithoutTheKey() {
    let sealed = sealed_sample("пароль");
    assert!(zip_reader::entries(&sealed[header_constants::BYTE_COUNT..]).is_err());
}

#[test]
fn theWrongPasswordIsReportedAsSuch() {
    let sealed = sealed_sample("пароль");
    for password in ["parol", ""] {
        assert_eq!(
            archive_opener::open_sealed(&sealed, password, &TestCipher, SUPPORTED),
            Err(archive_invalid(ArchiveProblem::WrongPassword))
        );
    }
}

#[test]
fn anEditedCiphertextFailsTheSameWayAWrongPasswordDoes() {
    let mut sealed = sealed_sample("пароль");
    sealed[header_constants::BYTE_COUNT + 5] ^= 0x01;
    assert_eq!(
        archive_opener::open_sealed(&sealed, "пароль", &TestCipher, SUPPORTED),
        Err(archive_invalid(ArchiveProblem::WrongPassword))
    );
}

#[test]
fn anEditedHeaderAlsoFails() {
    let mut sealed = sealed_sample("пароль");
    sealed[20] ^= 0x01; // first byte of the salt
    assert_eq!(
        archive_opener::open_sealed(&sealed, "пароль", &TestCipher, SUPPORTED),
        Err(archive_invalid(ArchiveProblem::WrongPassword))
    );
}

#[test]
fn aTruncatedEncryptedFileSaysSoInsteadOfBlamingThePassword() {
    let sealed = sealed_sample("пароль");
    for length in [header_constants::BYTE_COUNT - 1, header_constants::BYTE_COUNT + 15] {
        assert_eq!(
            archive_opener::open_sealed(&sealed[..length], "пароль", &TestCipher, SUPPORTED),
            Err(archive_invalid(ArchiveProblem::Truncated))
        );
    }
}

#[test]
fn anEncryptedArchiveOpenedWithoutAPasswordAsksForOne() {
    let sealed = sealed_sample("пароль");
    assert_eq!(archive_opener::open(&sealed, SUPPORTED), Err(archive_invalid(ArchiveProblem::WrongPassword)));
}

#[test]
fn saltAndNonceComeFromTheCallersRandomSource() {
    let mut first = SplitMix64::new(20_260_918);
    let mut second = SplitMix64::new(20_260_918);
    let mut third = SplitMix64::new(1);
    let salt_a = EncryptionHeader::make_salt(&mut first);
    let nonce_a = EncryptionHeader::make_nonce(&mut first);
    assert_eq!(salt_a.len(), 16);
    assert_eq!(nonce_a.len(), 12);
    assert_eq!(EncryptionHeader::make_salt(&mut second), salt_a);
    assert_ne!(EncryptionHeader::make_salt(&mut third), salt_a);

    let builder = sample_builder();
    let mut source = SplitMix64::new(7);
    let sealed = builder.build_sealed_random("пароль", &TestCipher, &mut source, ITERATIONS).unwrap();
    let header = EncryptionHeader::decode(&sealed).unwrap();
    assert_eq!(header.iterations, ITERATIONS);
    assert_eq!(header.salt.len(), 16);
    assert_eq!(header.nonce.len(), 12);
    let archive = archive_opener::open_sealed(&sealed, "пароль", &TestCipher, SUPPORTED).unwrap();
    assert_eq!(archive.manifest, builder.manifest());
}

#[test]
fn aNewerSchemaIsStillRefusedInsideAnEncryptedArchive() {
    let sealed = sample_builder_with(99, DateOnly::new(2026, 9, 18))
        .build_sealed("пароль", &TestCipher, &salt(), &nonce(), ITERATIONS)
        .unwrap();
    assert_eq!(
        archive_opener::open_sealed(&sealed, "пароль", &TestCipher, SUPPORTED),
        Err(ArchiveError::Core(CoreError::UnsupportedSchemaVersion { found: 99, supported: SUPPORTED }))
    );
}

#[test]
fn aHeaderCutShortAtAnyLengthIsReportedAsTruncated() {
    let encoded = header().encoded();
    for length in 8..header_constants::BYTE_COUNT {
        assert_eq!(EncryptionHeader::decode(&encoded[..length]), Err(invalid(ArchiveProblem::Truncated)));
    }
    // Below the magic there is nothing to recognise at all.
    for length in 0..8 {
        assert_eq!(EncryptionHeader::decode(&encoded[..length]), Err(invalid(ArchiveProblem::NotAZipContainer)));
    }
}

#[test]
fn aForeignMagicIsNotThisFormat() {
    let mut encoded = header().encoded();
    encoded[7] = b'2'; // "OHMYARC2"
    assert!(!EncryptionHeader::looks_encrypted(&encoded));
    assert_eq!(EncryptionHeader::decode(&encoded), Err(invalid(ArchiveProblem::NotAZipContainer)));
}

#[test]
fn aHeaderVersionThisBuildDoesNotKnowIsRefused() {
    let mut encoded = header().encoded();
    encoded[8] = 2; // header version 2
    assert_eq!(EncryptionHeader::decode(&encoded), Err(invalid(ArchiveProblem::UnsupportedFormatVersion)));
}

#[test]
fn theReservedFieldHasToBeZero() {
    let mut encoded = header().encoded();
    encoded[14] = 1;
    assert_eq!(EncryptionHeader::decode(&encoded), Err(invalid(ArchiveProblem::UnsupportedFormatVersion)));
}

/// The archive format lets a reader accept any count from 1 to 10 000 000; a foreign header asking for 50 million would hang the open for a minute.
#[test]
fn theIterationCountIsAcceptedOnlyInsideTheDocumentedRange() {
    assert_eq!(header_constants::ITERATION_BOUNDS, 1..=10_000_000);
    for count in [1, 600_000, 10_000_000] {
        let header = EncryptionHeader::new(count, &salt(), &nonce()).unwrap();
        assert_eq!(EncryptionHeader::decode(&header.encoded()).unwrap().iterations, count);
    }
    for count in [0u32, 10_000_001, 50_000_000, u32::MAX] {
        let mut encoded = header().encoded();
        encoded[16..20].copy_from_slice(&count.to_le_bytes());
        assert_eq!(EncryptionHeader::decode(&encoded), Err(invalid(ArchiveProblem::UnsupportedFormatVersion)));
    }
}

#[test]
fn theHeaderSitsAtTheDocumentedOffsets() {
    let bytes = EncryptionHeader::new(600_000, &salt(), &nonce()).unwrap().encoded();
    assert_eq!(&bytes[0..8], b"OHMYARC1");
    assert!(bytes[8] == 1 && bytes[9] == 0); // header version, little-endian
    assert!(bytes[10] == 1 && bytes[11] == 0); // PBKDF2-HMAC-SHA256
    assert!(bytes[12] == 1 && bytes[13] == 0); // AES-256-GCM
    assert!(bytes[14] == 0 && bytes[15] == 0); // reserved
    assert_eq!(&bytes[16..20], &[0xC0, 0x27, 0x09, 0x00]); // 600000, little-endian
    assert_eq!(bytes[20..36].to_vec(), salt());
    assert_eq!(bytes[36..48].to_vec(), nonce());
}

#[test]
fn anEmptyPasswordStillSealsAndOpens() {
    let builder = sample_builder();
    let sealed = builder.build_sealed("", &TestCipher, &salt(), &nonce(), ITERATIONS).unwrap();
    let archive = archive_opener::open_sealed(&sealed, "", &TestCipher, SUPPORTED).unwrap();
    assert_eq!(archive.manifest, builder.manifest());
    assert_eq!(
        archive_opener::open_sealed(&sealed, " ", &TestCipher, SUPPORTED),
        Err(archive_invalid(ArchiveProblem::WrongPassword))
    );
}

#[test]
fn passwordsWithNullBytesAndEmojiAreTakenAsUTF8() {
    let password = "па\u{0000}роль🙂";
    let builder = sample_builder();
    let sealed = builder.build_sealed(password, &TestCipher, &salt(), &nonce(), ITERATIONS).unwrap();
    let archive = archive_opener::open_sealed(&sealed, password, &TestCipher, SUPPORTED).unwrap();
    assert_eq!(archive.manifest, builder.manifest());
    // The null byte is part of the password, not a terminator.
    assert_eq!(
        archive_opener::open_sealed(&sealed, "па", &TestCipher, SUPPORTED),
        Err(archive_invalid(ArchiveProblem::WrongPassword))
    );
}

#[test]
fn theSealedFileIsExactlyHeaderCiphertextAndTag() {
    let builder = sample_builder();
    let plain = builder.build().unwrap();
    let sealed = builder.build_sealed("пароль", &TestCipher, &salt(), &nonce(), ITERATIONS).unwrap();
    assert_eq!(sealed.len(), header_constants::BYTE_COUNT + plain.len() + header_constants::TAG_BYTE_COUNT);
    let header = EncryptionHeader::new(ITERATIONS, &salt(), &nonce()).unwrap();
    assert_eq!(sealed[..header_constants::BYTE_COUNT].to_vec(), header.encoded());
    // Nothing of the container leaks through the envelope.
    assert!(!sealed[header_constants::BYTE_COUNT..].starts_with(&[0x50, 0x4B, 0x03, 0x04]));
}
