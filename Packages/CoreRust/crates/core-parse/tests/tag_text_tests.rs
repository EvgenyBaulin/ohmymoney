//! Tags in the entry line.
#![allow(non_snake_case)]

use core_parse::tag_text::TagText;

#[test]
fn tagsAreTakenOutInTheOrderWritten() {
    let read = TagText::extract("ужин 3500 #отпуск #турция");
    assert_eq!(read.text, "ужин 3500");
    assert_eq!(read.tags, ["отпуск", "турция"]);
}

#[test]
fn caseDoesNotMakeASecondTag() {
    let read = TagText::extract("#Отпуск кофе 250 #отпуск");
    assert_eq!(read.tags, ["Отпуск"]);
    assert_eq!(read.text, "кофе 250");
}

#[test]
fn aTagMayBeInTheMiddleAndMayHaveDashAndUnderscore() {
    let read = TagText::extract("подарок #день-рождения_маши 2000");
    assert_eq!(read.tags, ["день-рождения_маши"]);
    assert_eq!(read.text, "подарок 2000");
}

#[test]
fn punctuationAfterATagIsNotPartOfIt() {
    assert_eq!(TagText::extract("кофе 250 #работа, потом").tags, ["работа"]);
}

#[test]
fn whatIsNotATagStaysInTheText() {
    for line in ["заказ #1 500", "a#b 100", "кофе # 250", "кофе 250 #", "ключ ##x 10", "кофе #a#b"]
    {
        let read = TagText::extract(line);
        assert!(read.tags.is_empty(), "{line}");
        assert_eq!(read.text, line);
    }
}

#[test]
fn englishTagsWork() {
    assert_eq!(TagText::extract("dinner 40 #Trip #trip2026").tags, ["Trip", "trip2026"]);
}

#[test]
fn aLineWithoutTagsIsUntouched() {
    let read = TagText::extract("кофе   250");
    assert!(read.tags.is_empty());
    assert_eq!(read.text, "кофе 250", "only the spacing is closed up");
}
