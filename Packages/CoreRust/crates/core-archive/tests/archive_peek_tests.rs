//! The preview of Finder reads only the start of an archive: the manifest of one without a
//! password, nothing but «encrypted» of one with a password.
#![allow(non_snake_case)]

mod common;

use common::{TestCipher, counts, repeated};
use core_archive::archive_peek::{self, Facts, PeekResult};
use core_archive::attachments::{attachment_archive, attachment_hash};
use core_archive::{ArchiveBuilder, Metadata, ZipWriter, archive_paths};
use core_kit::DateOnly;

fn archive(row_counts: &[(&str, i64)], extra: usize) -> ArchiveBuilder {
    let mut builder = ArchiveBuilder::new(Metadata {
        app_version: "2.7.0".into(),
        schema_version: 19,
        created_at: DateOnly::new(2026, 11, 1),
        platform: "macOS".into(),
        row_counts: counts(row_counts),
    });
    for (table, rows) in row_counts {
        let body: Vec<String> = (0..*rows).map(|i| i.to_string()).collect();
        builder.add_text(&archive_paths::csv(table), &format!("id\n{}\n", body.join("\n"))).unwrap();
    }
    if extra > 0 {
        builder.add(archive_paths::DATABASE, vec![7; extra]).unwrap();
    }
    builder
}

#[test]
fn aPlainArchiveTellsItsDayVersionAndOperations() {
    let data = archive(&[("transactions", 3), ("categories", 2)], 0).build().unwrap();
    assert_eq!(
        archive_peek::read(&data),
        PeekResult::Plain(Facts {
            created_at: DateOnly::new(2026, 11, 1),
            app_version: "2.7.0".into(),
            schema_version: 19,
            operations: Some(3),
            tables: 2,
        })
    );
}

/// Only the start of a big file is read: the database after the manifest is never needed.
#[test]
fn theStartOfABigArchiveIsEnough() {
    let data = archive(&[("transactions", 1)], 600_000).build().unwrap();
    assert!(data.len() > 4_096);
    let PeekResult::Plain(facts) = archive_peek::read(&data[..4_096]) else {
        panic!("the manifest was not read from the start of the file")
    };
    assert_eq!(facts.operations, Some(1));
}

/// Every file of an archive is listed in the manifest with its digest, attachments included.
#[test]
fn aManifestWithManyAttachmentsIsStillReadFromThePrefix() {
    let mut builder = archive(&[("transactions", 4)], 0);
    for index in 0..3_000 {
        let hash = attachment_hash::hex_digest(format!("photo {index}").as_bytes());
        builder.add(&attachment_archive::path_for_hash(&hash).unwrap(), b"p".to_vec()).unwrap();
    }
    let data = builder.build().unwrap();
    let result = archive_peek::read(&data[..data.len().min(archive_peek::PREFIX_BYTE_COUNT)]);
    let PeekResult::Plain(facts) = result else { panic!("the manifest did not fit in the prefix: {result:?}") };
    assert_eq!(facts.operations, Some(4));
}

/// An export of a report has tables, no operations: no number is made up for it.
#[test]
fn aFileWithoutOperationsSaysNoCount() {
    let data = archive(&[("report", 4)], 0).build().unwrap();
    let PeekResult::Plain(facts) = archive_peek::read(&data) else { panic!("not read") };
    assert_eq!(facts.operations, None);
    assert_eq!(facts.tables, 1);
}

#[test]
fn aFileWithAPasswordIsOnlyEncrypted() {
    let data = archive(&[("transactions", 3)], 0)
        .build_sealed("secret", &TestCipher, &repeated(1, 16), &repeated(2, 12), 1)
        .unwrap();
    assert_eq!(archive_peek::read(&data), PeekResult::Encrypted);
    assert_eq!(archive_peek::read(&data[..8]), PeekResult::Encrypted);
}

#[test]
fn anythingElseIsUnreadable() {
    assert_eq!(archive_peek::read(&[]), PeekResult::Unreadable);
    assert_eq!(archive_peek::read(b"id,name\n1,A\n"), PeekResult::Unreadable);
    // A zip whose first entry is not the manifest is not one of ours.
    let mut writer = ZipWriter::default();
    writer.add_text("notes.txt", "hello").unwrap();
    assert_eq!(archive_peek::read(&writer.finish().unwrap()), PeekResult::Unreadable);
    // The start of an archive cut inside its manifest.
    let data = archive(&[("transactions", 3)], 0).build().unwrap();
    assert_eq!(archive_peek::read(&data[..40]), PeekResult::Unreadable);
}
