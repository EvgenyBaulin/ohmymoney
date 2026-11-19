//! AES-256-GCM, the cipher of the sealed archive: the published GCM vectors (McGrew and Viega,
//! «The Galois/Counter Mode of Operation», test cases 13–16, the 256-bit keys of NIST's
//! validation), the bytes CryptoKit gives for the same seal, and the refusals the envelope
//! relies on.
#![allow(non_snake_case)]

mod common;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use common::{bytes, sample_builder};
use core_archive::archive_opener;
use core_archive::cipher::{Aes256GcmCipher, ArchiveCipher, CipherError};
use core_archive::sha256::hex_string;
use core_kit::{ArchiveProblem, CoreError};

const K15: &str = "feffe9928665731c6d6a8f9467308308feffe9928665731c6d6a8f9467308308";
const IV15: &str = "cafebabefacedbaddecaf888";
const P15: &str = concat!(
    "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a72",
    "1c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b391aafd255"
);
const C15: &str = concat!(
    "522dc1f099567d07f47f37a32a84427d643a8cdcbfe5c0c97598a2bd2555d1aa",
    "8cb08e48590dbb3da7b08b1056828838c5f61e6393ba7a0abcc9f662898015ad"
);

fn sealed(key: &str, nonce: &str, plaintext: &str) -> String {
    hex_string(&Aes256GcmCipher.seal(&bytes(plaintext), &bytes(key), &bytes(nonce)).unwrap())
}

#[test]
fn testCase13EmptyPlaintextIsOnlyATag() {
    let zero_key = "00".repeat(32);
    let zero_nonce = "00".repeat(12);
    assert_eq!(sealed(&zero_key, &zero_nonce, ""), "530f8afbc74536b9a963b4f1c4cb738b");
}

#[test]
fn testCase14OneZeroBlock() {
    let zero_key = "00".repeat(32);
    let zero_nonce = "00".repeat(12);
    assert_eq!(
        sealed(&zero_key, &zero_nonce, &"00".repeat(16)),
        "cea7403d4d606b6e074ec5d3baf39d18d0d1c8a799996bf0265b98b5d48ab919"
    );
}

#[test]
fn testCase15FourBlocks() {
    assert_eq!(sealed(K15, IV15, P15), format!("{C15}b094dac5d93471bdec1a502270e3cc6c"));
    let opened =
        Aes256GcmCipher.open(&bytes(&format!("{C15}b094dac5d93471bdec1a502270e3cc6c")), &bytes(K15), &bytes(IV15));
    assert_eq!(opened, Ok(bytes(P15)));
}

/// With associated data: the archive does not use it, the primitive is checked with it anyway.
#[test]
fn testCase16WithAssociatedData() {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&bytes(K15)));
    let plaintext = bytes(&P15[..120]);
    let aad = bytes("feedfacedeadbeeffeedfacedeadbeefabaddad2");
    let output = cipher.encrypt(Nonce::from_slice(&bytes(IV15)), Payload { msg: &plaintext, aad: &aad }).unwrap();
    assert_eq!(hex_string(&output), format!("{}76fc6ece0f4e1768cddf8853bb2d551b", &C15[..120]));
}

/// The same key, nonce and payload sealed by CryptoKit's `AES.GCM.seal` (`ciphertext + tag`, as
/// the app's cipher writes it), recorded once on macOS with an independent build: the two cores
/// seal the same archive into the same bytes.
#[test]
fn theSealIsTheOneCryptoKitMakes() {
    let key: Vec<u8> = (0u8..32).collect();
    let nonce: Vec<u8> = (100u8..112).collect();
    let payload = "OhMyMoney archive payload — the same bytes in both cores.".as_bytes();
    let output = Aes256GcmCipher.seal(payload, &key, &nonce).unwrap();
    assert_eq!(
        hex_string(&output),
        concat!(
            "0773931f348638fb47423e9ab90d038b27e2766bf2009c13c3f14ec86f83d120f1c933a12177bb6684871d4cdd",
            "2ba4ef7934ec8f00292e5a9f8282c017ac26311d3aa77d738a1703dee26c"
        )
    );
    assert_eq!(Aes256GcmCipher.open(&output, &key, &nonce), Ok(payload.to_vec()));
}

#[test]
fn aChangedByteOrAnotherKeyIsRefused() {
    let key = bytes(K15);
    let nonce = bytes(IV15);
    let output = Aes256GcmCipher.seal(&bytes(P15), &key, &nonce).unwrap();
    for index in [0, 31, output.len() - 1] {
        let mut damaged = output.clone();
        damaged[index] ^= 0x01;
        assert_eq!(Aes256GcmCipher.open(&damaged, &key, &nonce), Err(CipherError::AuthenticationFailed));
    }
    let mut other = key.clone();
    other[0] ^= 0x01;
    assert_eq!(Aes256GcmCipher.open(&output, &other, &nonce), Err(CipherError::AuthenticationFailed));
    assert_eq!(Aes256GcmCipher.open(&output[..15], &key, &nonce), Err(CipherError::SealedTooShort));
    assert_eq!(Aes256GcmCipher.seal(b"x", &key[..16], &nonce), Err(CipherError::BadParameters));
    assert_eq!(Aes256GcmCipher.seal(b"x", &key, &nonce[..8]), Err(CipherError::BadParameters));
}

/// The real cipher in the envelope: the archive opens with its password and refuses another.
#[test]
fn anArchiveSealedWithAesOpensWithItsPasswordOnly() {
    let builder = sample_builder();
    let sealed = builder.build_sealed("пароль", &Aes256GcmCipher, &[0xA5; 16], &[0x5A; 12], 1_000).unwrap();
    let archive = archive_opener::open_sealed(&sealed, "пароль", &Aes256GcmCipher, 7).unwrap();
    assert_eq!(archive.manifest, builder.manifest());
    assert_eq!(
        archive_opener::open_sealed(&sealed, "parol", &Aes256GcmCipher, 7),
        Err(core_archive::ArchiveError::Core(CoreError::InvalidArchive { reason: ArchiveProblem::WrongPassword }))
    );
}
