//! The rows of an archived CSV file are counted as they are read: a byte-order mark at the very
//! start of a file is skipped, as the reader skips it; one further in is text like any other.
#![allow(non_snake_case)]

mod common;

use common::counts;
use core_archive::archive_opener::{self, count_csv_rows};
use core_archive::{ArchiveBuilder, Metadata, archive_paths};
use core_kit::DateOnly;

/// A leading mark opens no record — not on a line of its own, not before the header.
#[test]
fn aLeadingByteOrderMarkIsNoRow() {
    let files = [
        ("\u{FEFF}id,name\n1,A", 1),
        ("\u{FEFF}\nid,name\n1,A", 1),
        ("\u{FEFF}\r\nid,name\r\n1,A\r\n", 1),
        ("\u{FEFF}", 0),
        ("\u{FEFF}id\n", 0),
        ("\u{FEFF}\n\n", 0),
        ("id,name\n\u{FEFF}\n", 1),
        ("id,name\n1,\u{FEFF}\n", 1),
        ("\u{FEFF}\u{FEFF}\nid\n", 1),
    ];
    for (text, rows) in files {
        assert_eq!(count_csv_rows(text.as_bytes()), rows, "«{text:?}»");
    }
}

/// An archive whose file starts with the mark and whose manifest counts the rows the reader
/// reads opens; one row more or less is refused.
#[test]
fn aFileThatStartsWithTheMarkIsCheckedByItsRows() {
    let text = "\u{FEFF}\nid,name\n1,A\n2,B\n";
    for count in [1, 2, 3] {
        let mut builder = ArchiveBuilder::new(Metadata {
            app_version: "1.1.0".into(),
            schema_version: 4,
            created_at: DateOnly::new(2026, 9, 26),
            platform: "macOS".into(),
            row_counts: counts(&[("notes", count)]),
        });
        builder.add_text(&archive_paths::csv("notes"), text).unwrap();
        let opens = archive_opener::open(&builder.build().unwrap(), 4).is_ok();
        assert_eq!(opens, count == 2, "counted {count}");
    }
}
