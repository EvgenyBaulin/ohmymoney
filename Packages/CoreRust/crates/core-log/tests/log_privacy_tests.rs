//! The filter a journal is checked with, and the rotation of its files.
#![allow(non_snake_case)]

use core_log::*;

#[test]
fn aNameACategoryAndANoteAreFound() {
    let line = "2026-09-20T09:28:43.456+03:00 info db operation.saved \"saved Coffee for Alex\"";
    let mut found = LogPrivacy::offences(line, &["Alex", "Coffee", "Groceries"]);
    found.sort();
    assert_eq!(found, vec!["Alex", "Coffee"]);
}

#[test]
fn spacingDoesNotHideAValue() {
    assert_eq!(LogPrivacy::offences("… note=CoffeeAndABun", &["Coffee and a bun"]), vec!["Coffee and a bun"]);
}

#[test]
fn anAmountIsFoundByItsDigits() {
    assert_eq!(LogPrivacy::offences("… total=1234567", &["12 345,67"]), vec!["12 345,67"]);
}

#[test]
fn theDigitsOfUnrelatedNumbersDoNotMakeAnAmount() {
    let counts = "2026-09-20T09:28:43.456+03:00 info db store.wrote \"the store wrote\" upserted=15 removed=0 ms=0ms";
    let stamp = "2026-09-20T09:28:15.004+03:00 info app app.started \"the application started\"";
    assert!(LogPrivacy::offences(counts, &["1500"]).is_empty());
    assert!(LogPrivacy::offences(stamp, &["1 500"]).is_empty());
}

#[test]
fn anAmountIsFoundWhateverSeparatesItsDigits() {
    for line in ["… total=1500", "… 1 500,00 …", "… 1\u{00A0}500 …", "… 1\u{202F}500.00 …"] {
        assert_eq!(LogPrivacy::offences(line, &["1 500"]), vec!["1 500"], "{line}");
    }
}

#[test]
fn aLineOfIdentifiersAndCountsIsClean() {
    let line = "2026-09-20T09:28:43.456+03:00 info db operation.saved \"an operation was saved\" \
                parts=2 category=6C7B5E1A-0000-0000-0000-000000000000 ms=12";
    assert!(LogPrivacy::offences(line, &["Alex", "Coffee", "12 345,67", "Groceries"]).is_empty());
}

#[test]
fn aValueTooShortToMeanAnythingIsNotReported() {
    assert!(LogPrivacy::offences("info db saved", &["Jo", "5"]).is_empty());
}

#[test]
fn aWholeJournalIsCheckedAtOnce() {
    let lines = ["nothing here", "… place=Пятёрочка", "… ms=12"];
    assert_eq!(LogPrivacy::offences_in_lines(&lines, &["Пятёрочка", "Alex"]), vec!["Пятёрочка"]);
}

// Five files of two megabytes, the oldest thrown away.

#[test]
fn theLiveFileHasNoNumberAndTheOlderOnesDo() {
    assert_eq!(
        LogRotation::default().names(),
        vec!["ohmymoney.log", "ohmymoney.1.log", "ohmymoney.2.log", "ohmymoney.3.log", "ohmymoney.4.log"]
    );
}

#[test]
fn aFileIsRolledOnlyWhenTheLineWouldNotFit() {
    let rotation = LogRotation { maximum_bytes: 100, ..LogRotation::default() };
    assert!(!rotation.should_roll(0, 4_000), "an empty file takes the line");
    assert!(!rotation.should_roll(40, 60));
    assert!(rotation.should_roll(41, 60));
}

#[test]
fn theRenamesGoFromTheOldestDown() {
    let renames = LogRotation { keep: 3, ..LogRotation::default() }.renames();
    assert_eq!(renames.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), vec!["ohmymoney.1.log", "ohmymoney.log"]);
    assert_eq!(renames.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), vec!["ohmymoney.2.log", "ohmymoney.1.log"]);
}

#[test]
fn theOldestFileIsDroppedBeforeTheRenames() {
    assert_eq!(LogRotation { keep: 3, ..LogRotation::default() }.dropped(), vec!["ohmymoney.2.log"]);
}
