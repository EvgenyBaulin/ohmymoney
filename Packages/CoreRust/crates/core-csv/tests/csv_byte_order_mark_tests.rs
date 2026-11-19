//! One byte-order mark at the very start of a file is skipped; any other is a character of the file.
#![allow(non_snake_case)]

mod common;

use common::rows;
use core_csv::csv_reader::{self, CsvError};

#[test]
fn onlyTheFirstMarkIsSkipped() {
    assert_eq!(csv_reader::rows("\u{FEFF}id\n1".as_bytes()).unwrap(), rows(&[&["id"], &["1"]]));
    assert_eq!(csv_reader::rows("\u{FEFF}\u{FEFF}id\n1".as_bytes()).unwrap(), rows(&[&["\u{FEFF}id"], &["1"]]));
    assert_eq!(
        csv_reader::rows("\u{FEFF}\u{FEFF}\nid\n1".as_bytes()).unwrap(),
        rows(&[&["\u{FEFF}"], &["id"], &["1"]])
    );
    assert_eq!(csv_reader::rows("id\n\u{FEFF}1".as_bytes()).unwrap(), rows(&[&["id"], &["\u{FEFF}1"]]));
    assert!(csv_reader::rows("\u{FEFF}".as_bytes()).unwrap().is_empty());
}

/// Bytes that are no UTF-8 after the mark are still refused.
#[test]
fn bytesThatAreNoUTF8AreRefused() {
    assert_eq!(csv_reader::rows(&[0xEF, 0xBB, 0xBF, 0x41, 0xFF, 0x0A]), Err(CsvError::InvalidEncoding));
    assert_eq!(csv_reader::rows(&[0xC3]), Err(CsvError::InvalidEncoding));
}
