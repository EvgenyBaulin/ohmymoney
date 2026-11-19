//! `CSVWriter` and `CSVReader` round-trip RFC 4180 data.
#![allow(non_snake_case)]

mod common;

use common::{map, rows};
use core_csv::csv_reader::{self, CsvError};
use core_csv::csv_writer::CsvWriter;

fn written(columns: &[&str], data: &[&[&str]]) -> Vec<u8> {
    let mut writer = CsvWriter::new(columns);
    for row in data {
        writer.append(row).unwrap();
    }
    writer.data()
}

#[test]
fn roundTripsPlainValues() {
    let data = written(&["name", "amount"], &[&["Coffee", "150.5"], &["Groceries", "0"]]);
    assert_eq!(
        csv_reader::rows(&data).unwrap(),
        rows(&[&["name", "amount"], &["Coffee", "150.5"], &["Groceries", "0"]])
    );
}

#[test]
fn roundTripsAValueContainingAComma() {
    let data = written(&["note"], &[&["milk, bread and eggs"]]);
    assert_eq!(csv_reader::rows(&data).unwrap(), rows(&[&["note"], &["milk, bread and eggs"]]));
}

#[test]
fn roundTripsAValueContainingAQuote() {
    let data = written(&["note"], &[&["she said \"hello\""]]);
    assert!(String::from_utf8(data.clone()).unwrap().contains("\"\"hello\"\""));
    assert_eq!(csv_reader::rows(&data).unwrap()[1], vec!["she said \"hello\"".to_string()]);
}

#[test]
fn roundTripsAValueContainingANewline() {
    let data = written(&["note"], &[&["first line\nsecond line"], &["plain"]]);
    assert_eq!(csv_reader::rows(&data).unwrap(), rows(&[&["note"], &["first line\nsecond line"], &["plain"]]));
}

#[test]
fn roundTripsRussianLetters() {
    let data = written(&["категория", "заметка"], &[&["Продукты", "молоко, хлеб"]]);
    assert_eq!(csv_reader::rows(&data).unwrap(), rows(&[&["категория", "заметка"], &["Продукты", "молоко, хлеб"]]));
}

#[test]
fn roundTripsEmptyFields() {
    let data = written(&["a", "b", "c"], &[&["", "middle", ""]]);
    assert_eq!(csv_reader::rows(&data).unwrap(), rows(&[&["a", "b", "c"], &["", "middle", ""]]));
}

#[test]
fn writesNoByteOrderMark() {
    let data = written(&["a"], &[&["1"]]);
    assert!(!data.starts_with(&[0xEF, 0xBB, 0xBF]));
}

#[test]
fn skipsAByteOrderMarkOnInput() {
    let mut data = vec![0xEF, 0xBB, 0xBF];
    data.extend_from_slice(b"a,b\n1,2\n");
    assert_eq!(csv_reader::rows(&data).unwrap(), rows(&[&["a", "b"], &["1", "2"]]));
}

#[test]
fn readsCRLFAndLoneCRAsLineEndings() {
    assert_eq!(csv_reader::rows(b"a,b\r\n1,2\r3,4\n").unwrap(), rows(&[&["a", "b"], &["1", "2"], &["3", "4"]]));
}

#[test]
fn everyRowHasTheSameColumnCountAsTheHeader() {
    let data = written(
        &["id", "name", "amount"],
        &[&["1", "Coffee", "150"], &["2", "", "0"], &["3", "Tea, black", "\"quoted\""]],
    );
    let read = csv_reader::rows(&data).unwrap();
    for row in &read[1..] {
        assert_eq!(row.len(), read[0].len());
    }
}

#[test]
fn dictionariesAreKeyedByHeader() {
    let data = written(&["id", "name"], &[&["1", "Coffee"], &["2", "Tea"]]);
    let maps = csv_reader::dictionaries(&data).unwrap();
    assert_eq!(maps.len(), 2);
    assert_eq!(maps[0], map(&[("id", "1"), ("name", "Coffee")]));
    assert_eq!(maps[1], map(&[("id", "2"), ("name", "Tea")]));
}

#[test]
fn dictionariesThrowOnAMismatchedRowLength() {
    assert!(matches!(
        csv_reader::dictionaries(b"id,name,amount\n1,Coffee\n"),
        Err(CsvError::ColumnCountMismatch { expected: 3, found: 2, row: 0 })
    ));
}

/// A hand-edited copy can name a column twice: an error to report, not a crash.
#[test]
fn dictionariesRefuseAColumnNamedTwice() {
    let data = b"id,note,id\n1,Coffee,2\n";
    assert_eq!(csv_reader::dictionaries(data), Err(CsvError::DuplicateColumn { name: "id".into() }));
    assert_eq!(csv_reader::rows(data).unwrap(), rows(&[&["id", "note", "id"], &["1", "Coffee", "2"]]));
}

/// A blank line makes no record, as for `pandas.read_csv`; a quoted empty field is a record.
#[test]
fn blankLinesAreSkippedAsPandasSkipsThem() {
    assert_eq!(
        csv_reader::dictionaries(b"id,name\n1,Coffee\n\n2,Tea\n\n").unwrap(),
        vec![map(&[("id", "1"), ("name", "Coffee")]), map(&[("id", "2"), ("name", "Tea")])]
    );
    assert_eq!(
        csv_reader::rows(b"id,name\r\n\r\n1,Coffee\r\n\r\n").unwrap(),
        rows(&[&["id", "name"], &["1", "Coffee"]])
    );
    assert_eq!(csv_reader::rows(b"note\n\"\"\n\n").unwrap(), rows(&[&["note"], &[""]]));
}

/// A one-column row whose value is empty is written quoted, so it reads back.
#[test]
fn aLoneEmptyFieldIsWrittenQuoted() {
    let data = written(&["note"], &[&[""], &["x"]]);
    assert_eq!(String::from_utf8(data.clone()).unwrap(), "note\n\"\"\nx\n");
    assert_eq!(csv_reader::dictionaries(&data).unwrap(), vec![map(&[("note", "")]), map(&[("note", "x")])]);
}

#[test]
fn headerOnlyFileHasNoDictionaries() {
    assert!(csv_reader::dictionaries(&CsvWriter::new(&["id", "name"]).data()).unwrap().is_empty());
}

#[test]
fn fileWithoutATrailingNewlineStillParses() {
    assert_eq!(csv_reader::rows(b"a,b\n1,2").unwrap(), rows(&[&["a", "b"], &["1", "2"]]));
}

/// A value carrying "\r\n" is quoted, or every note pasted from a Windows program splits in two.
#[test]
fn quotesAValueThatCarriesAWindowsLineBreak() {
    let data = written(&["idx", "note"], &[&["1", "first line\r\nsecond line"], &["2", "plain"]]);
    assert_eq!(
        csv_reader::rows(&data).unwrap(),
        rows(&[&["idx", "note"], &["1", "first line\r\nsecond line"], &["2", "plain"]])
    );
}

/// "," followed by a combining mark is still a comma in the bytes, so the field is quoted.
#[test]
fn quotesASeparatorThatCarriesACombiningMark() {
    let data = written(&["note"], &[&["a,\u{0301}b"]]);
    let read = csv_reader::rows(&data).unwrap();
    assert_eq!(read.len(), 2);
    assert_eq!(read[1].len(), 1);
    assert_eq!(read[1][0], "a,\u{0301}b");
}

#[test]
fn escapesAQuoteThatCarriesACombiningMark() {
    let data = written(&["note"], &[&["a\"\u{0301}b"]]);
    let read = csv_reader::rows(&data).unwrap();
    assert_eq!(read.len(), 2);
    assert_eq!(read[1][0], "a\"\u{0301}b");
}

/// `""` at the end of a file without a final break is a row, as Python's csv reads it.
#[test]
fn aQuotedEmptyFieldIsARowEvenWithoutATrailingBreak() {
    assert_eq!(csv_reader::rows(b"note\n\"\"").unwrap(), rows(&[&["note"], &[""]]));
    assert_eq!(csv_reader::dictionaries(b"note\n\"\"").unwrap(), vec![map(&[("note", "")])]);
}

#[test]
fn keepsValuesMadeOfSpacesAndDistinguishesThemFromEmpty() {
    let data = written(&["a", "b", "c"], &[&["", " ", "   "]]);
    assert_eq!(csv_reader::rows(&data).unwrap()[1], vec!["".to_string(), " ".to_string(), "   ".to_string()]);
}

#[test]
fn readsAFieldOfAMegabyte() {
    let long = "x".repeat(1_048_576);
    let data = written(&["id", "note"], &[&["1", &long]]);
    let read = csv_reader::rows(&data).unwrap();
    assert_eq!(read[1][1].chars().count(), 1_048_576);
    assert_eq!(read[1][1], long);
}

#[test]
fn aFileWithNothingButAByteOrderMarkHasNoRows() {
    assert!(csv_reader::rows(&[0xEF, 0xBB, 0xBF]).unwrap().is_empty());
    assert!(csv_reader::dictionaries(&[0xEF, 0xBB, 0xBF]).unwrap().is_empty());
}

#[test]
fn bytesThatAreNotUTF8AreRejected() {
    assert_eq!(csv_reader::rows(&[0x61, 0xFF, 0x62]), Err(CsvError::InvalidEncoding));
}

/// Decomposed text survives unchanged: normalising it would rewrite what the owner typed.
#[test]
fn writtenBytesKeepTheExactScalarsTheyWereGiven() {
    let decomposed = "e\u{0301}clair";
    let data = written(&["name"], &[&[decomposed]]);
    assert_eq!(csv_reader::rows(&data).unwrap()[1][0].as_bytes(), decomposed.as_bytes());
}

#[test]
fn aTableWithNoRowsIsJustItsHeader() {
    let data = CsvWriter::new(&["id", "name"]).data();
    assert_eq!(String::from_utf8(data.clone()).unwrap(), "id,name\n");
    assert_eq!(csv_reader::rows(&data).unwrap(), rows(&[&["id", "name"]]));
}

/// A row of the wrong width is an error the caller sees (the Swift writer traps on it).
#[test]
fn aRowOfTheWrongWidthIsRefused() {
    let mut writer = CsvWriter::new(&["a", "b"]);
    assert!(writer.append(&["1"]).is_err());
    assert_eq!(writer.data(), b"a,b\n");
}
