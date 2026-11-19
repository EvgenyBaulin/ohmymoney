//! Shared pictures, PDFs and bank messages.
#![allow(non_snake_case)]

use core_parse::shared_import::{SharedImportFailure, SharedImportItem, SharedImportKind};

#[test]
fn everySupportedKindComesBackByteForByte() {
    for (kind, data, filename) in [
        (SharedImportKind::Image, vec![1u8, 2, 3], "receipt.heic"),
        (SharedImportKind::Pdf, b"%PDF-synthetic".to_vec(), "receipt.pdf"),
        (SharedImportKind::Text, "Покупка 450 ₽, карта *7788".as_bytes().to_vec(), "message.txt"),
    ] {
        let item = SharedImportItem::new(kind, data.clone(), filename).unwrap();
        let bytes = item.encoded();
        assert_eq!(SharedImportItem::decode(&bytes), Ok(item.clone()));
        assert_eq!(item.data(), data.as_slice());
    }
}

#[test]
fn textIsDecodedAsUTF8AndEmptyInputIsRefused() {
    let text = "Покупка 450 ₽\nКарта *7788";
    let item =
        SharedImportItem::new(SharedImportKind::Text, text.as_bytes().to_vec(), SharedImportItem::DEFAULT_FILENAME);
    assert_eq!(item.unwrap().text().as_deref(), Some(text));
    for bytes in [Vec::new(), " \n ".as_bytes().to_vec(), vec![0xff, 0xfe]] {
        assert_eq!(
            SharedImportItem::new(SharedImportKind::Text, bytes, SharedImportItem::DEFAULT_FILENAME),
            Err(SharedImportFailure::Invalid)
        );
    }
    assert_eq!(
        SharedImportItem::new(SharedImportKind::Image, Vec::new(), SharedImportItem::DEFAULT_FILENAME),
        Err(SharedImportFailure::Invalid)
    );
}

#[test]
fn filenamesCannotEscapeTheInbox() {
    for name in ["../receipt.jpg", "/tmp/receipt.jpg", "..", "a\\b.jpg", "a\0b.jpg"] {
        assert_eq!(
            SharedImportItem::new(SharedImportKind::Image, vec![1], name),
            Err(SharedImportFailure::Invalid),
            "{name:?}"
        );
    }
}

#[test]
fn unknownVersionsAndInvalidDecodedFieldsAreRefused() {
    let item = SharedImportItem::new(SharedImportKind::Text, b"synthetic".to_vec(), SharedImportItem::DEFAULT_FILENAME)
        .unwrap();
    let mut object: serde_json::Value = serde_json::from_slice(&item.encoded()).unwrap();
    object["version"] = 2.into();
    assert_eq!(SharedImportItem::decode(&serde_json::to_vec(&object).unwrap()), Err(SharedImportFailure::NewerVersion));
    object["version"] = 1.into();
    object["filename"] = "../outside".into();
    assert_eq!(SharedImportItem::decode(&serde_json::to_vec(&object).unwrap()), Err(SharedImportFailure::Invalid));
}
