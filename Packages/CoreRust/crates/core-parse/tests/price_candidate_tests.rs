//! Fictional prices and names only; accounting facts come from the parser.
mod common;
use common::*;
use core_kit::model::{ParserVocabulary, TransactionKind};

#[test]
fn a_currency_outranks_other_numbers() {
    for line in [
        "coffee 275 USD later 450",
        "coffee $275 later 450",
        "coffee USD 275 later 450",
        "coffee 125 $275",
        "coffee 275$ 450",
    ] {
        let result = parse(line);
        assert_eq!(result.amount, Some(dec("275")), "{line}");
        assert_eq!(result.currency.unwrap().code, "USD");
    }
}

#[test]
fn a_future_return_names_the_known_sender() {
    let vocabulary =
        ParserVocabulary { people: vec![entry(masha(), "Маша", &["Masha"])], ..ParserVocabulary::empty() };
    for line in ["Masha вернёт 275", "Маша вернёт 275 за кофе", "вернёт Маша 275 за чай"]
    {
        let result = parser_with(vocabulary.clone()).parse(line, today(), None);
        assert_eq!(result.amount, Some(dec("275")));
        assert_eq!(result.kind, TransactionKind::Reimbursement);
        assert_eq!(result.person_id, Some(masha()));
    }
}

#[test]
fn distractors_do_not_create_income_or_turn_the_price_into_a_date() {
    let phone = parse("+7 900 123 4567 coffee 275");
    assert_eq!(phone.kind, TransactionKind::Expense);
    assert_eq!(phone.amount, Some(dec("275")));
    let decimal = parse("coffee 12.09 phone 5550182");
    assert_eq!(decimal.amount, Some(dec("12.09")));
    assert_eq!(decimal.date, None);
    assert_eq!(parse("phone 5550182 coffee two hundred").amount, Some(dec("200")));
}

#[test]
fn multiplication_is_not_a_card_tail() {
    for line in ["coffee 100 * 2", "coffee 100 *2"] {
        assert_eq!(parse(line).amount, Some(dec("200")));
    }
}

#[test]
fn a_phone_bought_is_a_purchase_not_a_phone_number() {
    for (line, amount) in [
        ("телефон 30000", "30000"),
        ("phone 899", "899"),
        ("телефон 60000 black", "60000"),
        ("такси 450 телефон 9161234567", "450"),
    ] {
        assert_eq!(parse(line).amount, Some(dec(amount)), "{line}");
    }
}
