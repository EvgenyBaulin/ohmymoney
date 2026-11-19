//! SHA-256 matches the RFC 6234 vectors (section 8.5, the same digests FIPS 180-4 publishes).
#![allow(non_snake_case)]

mod common;

use common::repeated;
use core_archive::sha256::{self, Sha256};

#[test]
fn hashesTheEmptyMessage() {
    assert_eq!(sha256::hex_digest_text(""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
}

#[test]
fn hashesABC() {
    assert_eq!(sha256::hex_digest_text("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

#[test]
fn hashesA448BitMessage() {
    let message = "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(sha256::hex_digest_text(message), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
}

#[test]
fn hashesAn896BitMessageThatSpansTwoPaddedBlocks() {
    let message = concat!(
        "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmn",
        "hijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"
    );
    assert_eq!(sha256::hex_digest_text(message), "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1");
}

#[test]
fn hashesOneMillionLettersA() {
    let message = vec![0x61u8; 1_000_000];
    assert_eq!(sha256::hex_digest(&message), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
}

#[test]
fn hashesAMessageOfExactlyOneBlock() {
    // 64 bytes: the padding has to spill into a second block.
    let message = vec![0x61u8; 64];
    let mut reference = Sha256::new();
    reference.update(&message);
    assert_eq!(sha256::hex_string(&reference.finalize()), sha256::hex_digest(&message));
    assert_eq!(sha256::hash(&message).len(), sha256::DIGEST_BYTE_COUNT);
}

#[test]
fn incrementalUpdatesMatchTheOneShotDigest() {
    let message: Vec<u8> = (0..500).map(|i| (i % 251) as u8).collect();
    for chunk in [1, 7, 31, 64, 65, 199] {
        let mut hasher = Sha256::new();
        for piece in message.chunks(chunk) {
            hasher.update(piece);
        }
        assert_eq!(sha256::hex_string(&hasher.finalize()), sha256::hex_digest(&message));
    }
}

#[test]
fn digestsDataAndBytesAlike() {
    let data = "итого".as_bytes().to_vec();
    assert_eq!(sha256::hex_digest(&data), sha256::hex_digest_text("итого"));
}

#[test]
fn hexStringIsLowerCaseAndFullWidth() {
    assert_eq!(sha256::hex_string(&[0x00, 0x0F, 0xA0, 0xFF]), "000fa0ff");
}

/// The lengths where the padding changes behaviour: 55 still fits the length field in its own
/// block, 56 does not, and 63/64/65 and 119/120 straddle the block boundaries.
#[test]
fn hashesEveryLengthAroundABlockBoundary() {
    let expected = [
        (0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        (55, "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"),
        (56, "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"),
        (63, "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34"),
        (64, "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"),
        (65, "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0"),
        (119, "31eba51c313a5c08226adf18d4a359cfdfd8d2e816b13f4af952f7ea6584dcfb"),
        (120, "2f3d335432c70b580af0e8e1b3674a7c020d683aa5f73aaaedfdc55af904c21c"),
    ];
    for (length, digest) in expected {
        assert_eq!(sha256::hex_digest(&repeated(0x61, length)), digest, "length {length}");
    }
}

#[test]
fn anEmptyUpdateDoesNotDisturbTheState() {
    let mut hasher = Sha256::new();
    hasher.update(&[]);
    hasher.update(b"abc");
    hasher.update(&[]);
    assert_eq!(
        sha256::hex_string(&hasher.finalize()),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
