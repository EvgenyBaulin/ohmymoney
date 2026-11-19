//! The model on disk. It is a cache — the truth is the database — so the only thing that matters
//! here is that a file is either exactly what was written or refused.
#![allow(non_snake_case)]

use core_kit::model::CategoryKind;
use core_kit::{DateOnly, Instant, Uuid};
use core_model::category_model::FORMAT_VERSION;
use core_model::category_model_file::{self, FORMAT, Refusal};
use core_model::{CategoryExample, CategoryModel, CategoryModelOptions, CategoryQuery, category_features};

const STANDARD: CategoryModelOptions = CategoryModelOptions::STANDARD;

fn anchor() -> DateOnly {
    DateOnly::new(2026, 9, 20)
}

fn trained_at() -> Instant {
    Instant::from_seconds(1_789_000_000)
}

fn example(index: i64) -> CategoryExample {
    let groceries_turn = index % 2 == 0;
    let text =
        if groceries_turn { format!("продукты {}", index % 4) } else { format!("такси {}", index % 3) };
    CategoryExample {
        query: CategoryQuery::new(
            DateOnly::new(2026, 9, 1 + index % 19),
            1 + index % 7,
            CategoryKind::Expense,
            &text,
            100 + index * 13,
        ),
        part_id: Uuid::new_v4(),
        category_id: Uuid::parse(if groceries_turn {
            "11111111-1111-1111-1111-111111111111"
        } else {
            "22222222-2222-2222-2222-222222222222"
        })
        .unwrap(),
    }
}

fn examples(count: i64) -> Vec<CategoryExample> {
    (0..count).map(example).collect()
}

fn model() -> CategoryModel {
    CategoryModel::train(&examples(60), anchor(), STANDARD)
}

fn text_of(model: &CategoryModel) -> String {
    String::from_utf8(category_model_file::data(model, trained_at())).unwrap()
}

/// `replacingOccurrences(of:with:options: .regularExpression)` for the one pattern the tests use:
/// `"documents":<digits>,"key"`.
fn replace_documents_before_key(text: &str, replacement: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    let marker = "\"documents\":";
    while let Some(start) = rest.find(marker) {
        let after = &rest[start + marker.len()..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && after[digits..].starts_with(",\"key\"") {
            out.push_str(&rest[..start]);
            out.push_str(replacement);
            rest = &after[digits + ",\"key\"".len()..];
        } else {
            out.push_str(&rest[..start + marker.len()]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[test]
fn aModelSurvivesGoingToDiskAndBack() {
    let before = model();
    let after = category_model_file::model(&category_model_file::data(&before, trained_at()), &STANDARD).unwrap();
    assert_eq!(before, after);
}

/// The same examples in any order give the same file, to the byte.
#[test]
fn theSameExamplesGiveTheSameBytesWhateverOrderTheyCameIn() {
    let forwards = examples(60);
    let backwards: Vec<_> = forwards.iter().rev().cloned().collect();
    assert_eq!(
        category_model_file::data(&CategoryModel::train(&forwards, anchor(), STANDARD), trained_at()),
        category_model_file::data(&CategoryModel::train(&backwards, anchor(), STANDARD), trained_at())
    );
}

#[test]
fn theFileHoldsNoFloatingPointAtAll() {
    // No number written as a fraction or in exponent form: `[:\[,]\s*-?\d+[.eE]`.
    let json = text_of(&model());
    let bytes = json.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if !matches!(byte, b':' | b'[' | b',') {
            continue;
        }
        let mut at = index + 1;
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if at < bytes.len() && bytes[at] == b'-' {
            at += 1;
        }
        let digits_start = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        let fraction = at > digits_start && at < bytes.len() && matches!(bytes[at], b'.' | b'e' | b'E');
        assert!(!fraction, "a fraction in the file would not mean the same everywhere");
    }
}

// MARK: What is refused

#[test]
fn aFileOfAnotherFormatIsRefused() {
    let data = text_of(&model()).replace(FORMAT, "something.else");
    assert_eq!(category_model_file::model(data.as_bytes(), &STANDARD), Err(Refusal::NotOurFormat));
}

#[test]
fn aFileFromAnotherSetOfFeaturesIsRefused() {
    let bumped = text_of(&model()).replace(
        &format!("\"featureVersion\":{}", category_features::VERSION),
        &format!("\"featureVersion\":{}", category_features::VERSION + 1),
    );
    assert_eq!(category_model_file::model(bumped.as_bytes(), &STANDARD), Err(Refusal::AnotherFeatureVersion));
}

#[test]
fn aFileTrainedWithOtherNumbersIsRefused() {
    let options = CategoryModelOptions { half_life_days: 90, ..STANDARD };
    let other = CategoryModel::train(&examples(60), anchor(), options);
    let data = category_model_file::data(&other, trained_at());
    assert_eq!(category_model_file::model(&data, &STANDARD), Err(Refusal::AnotherSetOfOptions));
}

#[test]
fn aFileWhoseCountsDoNotAddUpIsRefused() {
    let tampered = text_of(&model()).replace("\"documents\":60", "\"documents\":61");
    assert_eq!(category_model_file::model(tampered.as_bytes(), &STANDARD), Err(Refusal::CountsDoNotAddUp));
}

/// A file of format 1 has no count of sightings in its exact rows. It is refused as a file of
/// another version — read first — not as unreadable.
#[test]
fn aFileOfTheFirstVersionIsRefusedAsOne() {
    let text = text_of(&model());
    assert!(text.contains("\"documents\":"));
    let first = replace_documents_before_key(
        &text.replace(&format!("\"formatVersion\":{FORMAT_VERSION}"), "\"formatVersion\":1"),
        "\"key\"",
    );
    assert_eq!(category_model_file::model(first.as_bytes(), &STANDARD), Err(Refusal::AnotherFormatVersion));
}

/// Every exact entry was seen at least once, and there are no more sightings than examples.
#[test]
fn anExactEntryWithoutSightingsIsRefused() {
    let text = text_of(&model());
    for count in ["0", "1000"] {
        let tampered = replace_documents_before_key(&text, &format!("\"documents\":{count},\"key\""));
        assert_eq!(
            category_model_file::model(tampered.as_bytes(), &STANDARD),
            Err(Refusal::CountsDoNotAddUp),
            "{count}"
        );
    }
}

#[test]
fn somethingThatIsNotAModelAtAllIsRefused() {
    assert_eq!(category_model_file::model(b"not json", &STANDARD), Err(Refusal::Unreadable));
}

/// The digest of a changed file is a different digest.
#[test]
fn theChecksumChangesWithTheFile() {
    let mut data = category_model_file::data(&model(), trained_at());
    let before = category_model_file::checksum(&data);
    let middle = data.len() / 2;
    data[middle] ^= 0xFF;
    assert_ne!(category_model_file::checksum(&data), before);
}
