//! HKDF-SHA256 against RFC 5869; the recovery code is BIP-39 with 256 bits (the published list
//! and vectors); the sync key is random, given back by its words, and never seals anything.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeSet;

use common::{SplitMix64, bytes};
use core_archive::hkdf;
use core_archive::sha256::{self, hex_string};
use core_archive::sync_key::recovery_code::{self, Problem};
use core_archive::sync_key::{Purpose, SyncKey, recovery_word_list};

// MARK: HKDF-SHA256 (RFC 5869, appendix A, test cases 1 and 3)

#[test]
fn rfc5869TestCase1() {
    let ikm = vec![0x0bu8; 22];
    let salt = bytes("000102030405060708090a0b0c");
    let info = bytes("f0f1f2f3f4f5f6f7f8f9");
    let prk = hkdf::extract(&salt, &ikm);
    assert_eq!(hex_string(&prk), "077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5");
    let okm = hkdf::expand(&prk, &info, 42).unwrap();
    assert_eq!(
        hex_string(&okm),
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
    );
}

#[test]
fn rfc5869TestCase3EmptySaltAndInfo() {
    let ikm = vec![0x0bu8; 22];
    let prk = hkdf::extract(&[], &ikm);
    assert_eq!(hex_string(&prk), "19ef24a32c717b167f33a91d6f648bdf96596776afdb6377ac434c1c293ccb04");
    let okm = hkdf::derive_key(&ikm, &[], &[], 42).unwrap();
    assert_eq!(
        hex_string(&okm),
        "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8"
    );
}

#[test]
fn theLengthIsBounded() {
    let prk = vec![1u8; 32];
    assert_eq!(hkdf::expand(&prk, &[], 0), Some(Vec::new()));
    assert_eq!(hkdf::expand(&prk, &[], 255 * 32).map(|k| k.len()), Some(255 * 32));
    assert_eq!(hkdf::expand(&prk, &[], 255 * 32 + 1), None);
    assert_eq!(hkdf::expand(&prk, &[], -1), None);
}

// MARK: Recovery code

/// The 24-word vectors of the reference implementation (trezor/python-mnemonic, English).
const VECTORS: [(&str, &str); 8] = [
    (
        "0000000000000000000000000000000000000000000000000000000000000000",
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art",
    ),
    (
        "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f",
        "legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth title",
    ),
    (
        "8080808080808080808080808080808080808080808080808080808080808080",
        "letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount doctor acoustic avoid letter advice cage absurd amount doctor acoustic bless",
    ),
    (
        "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo vote",
    ),
    (
        "68a79eaca2324873eacc50cb9c6eca8cc68ea5d936f98787c60c7ebc74e6ce7c",
        "hamster diagram private dutch cause delay private meat slide toddler razor book happy fancy gospel tennis maple dilemma loan word shrug inflict delay length",
    ),
    (
        "9f6a2878b2520799a44ef18bc7df394e7061a224d2c33cd015b157d746869863",
        "panda eyebrow bullet gorilla call smoke muffin taste mesh discover soft ostrich alcohol speed nation flash devote level hobby quick inner drive ghost inside",
    ),
    (
        "066dca1a2bb7e8a1db2832148ce9933eea0f3ac9548d793112d9a95c9407efad",
        "all hour make first leader extend hole alien behind guard gospel lava path output census museum junior mass reopen famous sing advance salt reform",
    ),
    (
        "f585c11aec520db57dd353c69554b21a89b20fb0650966fa0a9d6f74fd989d8f",
        "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold",
    ),
];

#[test]
fn theWordListIsThePublishedOne() {
    let words = recovery_word_list();
    assert_eq!(words.len(), 2048);
    assert_eq!(words[0], "abandon");
    assert_eq!(words[2047], "zoo");
    // SHA-256 of bip-0039/english.txt (one word per line, a newline after each).
    let file: String = words.iter().map(|w| format!("{w}\n")).collect();
    assert_eq!(sha256::hex_digest_text(&file), "2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda");
    // Four letters name one word: what lets the owner type a word short.
    let prefixes: BTreeSet<String> = words.iter().map(|w| w.chars().take(4).collect()).collect();
    assert_eq!(prefixes.len(), 2048);
}

#[test]
fn thePublishedVectors() {
    for (entropy, phrase) in VECTORS {
        assert_eq!(recovery_code::words(&bytes(entropy)).map(|w| w.join(" ")).as_deref(), Some(phrase));
        assert_eq!(recovery_code::entropy(phrase), Ok(bytes(entropy)));
    }
}

#[test]
fn typingIsForgiving() {
    let (entropy, phrase) = VECTORS[4];
    let shouted = phrase.to_uppercase().replace(' ', ",\n  ");
    assert_eq!(recovery_code::entropy(&shouted), Ok(bytes(entropy)));
    let short: Vec<String> = phrase.split(' ').map(|w| w.chars().take(4).collect()).collect();
    assert_eq!(recovery_code::entropy(&short.join(" ")), Ok(bytes(entropy)));
}

#[test]
fn whatIsNotACode() {
    let words: Vec<&str> = VECTORS[4].1.split(' ').collect();
    assert_eq!(recovery_code::entropy(&words[..23].join(" ")), Err(Problem::WrongCount { found: 23 }));
    let mut unknown = words.clone();
    unknown[5] = "bitcoinz";
    assert_eq!(recovery_code::entropy(&unknown.join(" ")), Err(Problem::UnknownWord { index: 5 }));
    let mut short_word = words.clone();
    short_word[2] = "abc";
    assert_eq!(recovery_code::entropy(&short_word.join(" ")), Err(Problem::UnknownWord { index: 2 }));
    let mut swapped = words.clone();
    swapped.swap(0, 1);
    assert_eq!(recovery_code::entropy(&swapped.join(" ")), Err(Problem::Checksum));
    assert_eq!(recovery_code::words(&[1, 2, 3]), None);
}

// MARK: Sync key

#[test]
fn aKeyComesBackFromItsWords() {
    let mut generator = SplitMix64::new(2026);
    for _ in 0..50 {
        let key = SyncKey::generate(&mut generator);
        assert_eq!(key.bytes.len(), 32);
        assert_eq!(key.recovery_words().len(), 24);
        let back = SyncKey::recover(&key.recovery_words().join(" ")).unwrap();
        assert_eq!(back, key);
        assert_eq!(back.fingerprint(), key.fingerprint());
    }
}

#[test]
fn theSameSeedGivesTheSameKeyAndTheSystemGivesNewOnes() {
    let mut a = SplitMix64::new(7);
    let mut b = SplitMix64::new(7);
    assert_eq!(SyncKey::generate(&mut a), SyncKey::generate(&mut b));
    assert_ne!(SyncKey::generate_system(), SyncKey::generate_system());
}

#[test]
fn eachUseHasItsOwnKey() {
    let key = SyncKey::new(&bytes(VECTORS[4].0)).unwrap();
    let journal = key.key(Purpose::Journal);
    let snapshot = key.key(Purpose::Snapshot);
    assert_eq!(journal.len(), 32);
    assert_eq!(snapshot.len(), 32);
    assert_ne!(journal, snapshot);
    assert_ne!(journal, key.bytes.to_vec());
    // Fixed by the format: the same key always seals with the same derived keys.
    let expected = hkdf::derive_key(&key.bytes, b"OhMyMoney sync key", b"ohmymoney sync journal v1", 32).unwrap();
    assert_eq!(journal, expected);
    assert_eq!(key.fingerprint().len(), 8);
}

#[test]
fn theDescriptionNamesNoByte() {
    let key = SyncKey::new(&[0xab; 32]).unwrap();
    assert!(!key.to_string().contains("ab, "));
    assert!(key.to_string().starts_with("SyncKey("));
    assert!(!format!("{key:?}").contains("171"));
    assert!(SyncKey::new(&[1, 2]).is_none());
    assert!(SyncKey::new(&[0; 32]).is_some());
}
