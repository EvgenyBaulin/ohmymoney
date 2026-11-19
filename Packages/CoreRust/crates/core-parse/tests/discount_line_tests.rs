//! The discount in the entry line.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_parse::InputLineReading;

fn read(line: &str) -> InputLineReading {
    parser().read(line, today(), None)
}

#[test]
fn discountIsRead() {
    for (line, discount, amount, note) in [
        ("кроссовки 4500 скидка 300", "300", "4500", "кроссовки"),
        ("кроссовки скидка 300 4500", "300", "4500", "кроссовки"),
        ("куртка 9000 скидку 1,5к", "1500", "9000", "куртка"),
        ("shoes 90 discount 10", "10", "90", "shoes"),
        ("discount 10 shoes 90", "10", "90", "shoes"),
    ] {
        let reading = read(line);
        assert_eq!(reading.discount, Some(dec(discount)), "{line}");
        assert_eq!(reading.parsed.amount, Some(dec(amount)), "{line}");
        assert_eq!(reading.parsed.note, note, "{line}");
        assert!(reading.is_saveable(), "{line}");
    }
}

#[test]
fn theWordsAreGivenBack() {
    assert_eq!(read("кроссовки 4500 скидка 300").discount_phrase.as_deref(), Some("скидка 300"));
}

#[test]
fn notADiscount() {
    for line in ["скидка 300", "скидка 10% 4500", "скидка 10 % 4500", "скидка 4500", "discount"]
    {
        assert_eq!(read(line).discount, None, "{line}");
    }
}

#[test]
fn incomeHasNoDiscount() {
    assert_eq!(read("+ зарплата 50000 скидка 300").discount, None);
}

#[test]
fn parseDoesNotReadIt() {
    assert!(parse("кроссовки 4500 скидка 300").note.contains("скидка"));
}
