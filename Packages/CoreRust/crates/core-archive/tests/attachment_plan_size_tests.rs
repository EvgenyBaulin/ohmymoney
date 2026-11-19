//! The plan of attachments counts the zip bytes of an entry exactly.
#![allow(non_snake_case)]

use core_archive::ZipWriter;
use core_archive::attachments::{attachment_archive, attachment_hash};
use core_kit::model::{AttachedFile, AttachmentKind, AttachmentOwnerKind};
use core_kit::{Instant, Uuid};

/// An entry costs its local header, its central-directory record and its name twice; if the
/// plan counts one byte short per name, a container planned to the limit overflows when written.
#[test]
fn theOverheadOfAnEntryIsWhatTheZipWriterWrites() {
    let hash = "ab".repeat(32);
    let content = vec![7u8; 100];
    let empty = ZipWriter::default().finish().unwrap().len();
    let mut writer = ZipWriter::default();
    writer.add(&attachment_archive::path_for_hash(&hash).unwrap(), content.clone()).unwrap();
    let written = writer.finish().unwrap().len() - empty;
    assert_eq!(written as i64, content.len() as i64 + attachment_archive::PER_ENTRY_OVERHEAD);
}

/// A plan filled to the last byte it allows must be a container the writer still accepts.
#[test]
fn aPlanToTheLimitFitsTheWriter() {
    let rows: Vec<AttachedFile> = (0..50)
        .map(|index| AttachedFile {
            owner_kind: AttachmentOwnerKind::Transaction,
            owner_id: Uuid::new_v4(),
            content_hash: attachment_hash::hex_digest(format!("file {index}").as_bytes()),
            file_name: "x.jpg".into(),
            byte_size: 10,
            kind: AttachmentKind::Receipt,
            added_at: Instant::from_seconds(1_800_000_000 + index),
            ..AttachedFile::default()
        })
        .collect();
    let empty = ZipWriter::default().finish().unwrap().len() as i64;
    let limit = empty + 50 * (10 + attachment_archive::PER_ENTRY_OVERHEAD);
    let plan = attachment_archive::plan(&rows, 0, 0, limit, 65_535);
    assert!(plan.is_complete());
    let mut writer = ZipWriter::default();
    for entry in &plan.included {
        writer
            .add(&attachment_archive::path_for_hash(&entry.hash).unwrap(), vec![0; entry.byte_size as usize])
            .unwrap();
    }
    assert!(writer.finish().unwrap().len() as i64 <= limit);
}
