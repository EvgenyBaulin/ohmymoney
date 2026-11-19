//! Port of NudgeTextTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{NudgeText, NudgeValues};

const TEMPLATE: &str = "{имя}, привет! Вернёшь {сумма}[ за {за что}][ до {дата}], когда сможешь?";

#[test]
fn fieldsAreFilledAndEmptyPhrasesLeft() {
    assert_eq!(
        NudgeText::make(TEMPLATE, "Аня", "2,000 ₽", Some("билеты"), Some("1 ноября")),
        "Аня, привет! Вернёшь 2,000 ₽ за билеты до 1 ноября, когда сможешь?"
    );
    assert_eq!(NudgeText::make(TEMPLATE, "Аня", "2,000 ₽", None, None), "Аня, привет! Вернёшь 2,000 ₽, когда сможешь?");
    assert_eq!(
        NudgeText::make("Hi {name}, could you send {amount} for {for}?", "Ann", "$20", None, None),
        "Hi Ann, could you send $20 for?"
    );
    assert_eq!(
        NudgeText::make("Hi {name}, {amount}[ for {for}]?", "Ann", "$20", Some("tickets"), None),
        "Hi Ann, $20 for tickets?"
    );
}

#[test]
fn theEditBecomesTheTemplate() {
    let values = NudgeValues {
        name: "Аня".into(), amount: "2,000 ₽".into(), reason: Some("билеты".into()), day: None
    };
    let template = NudgeText::template_from_edited("Аня, напоминаю про 2,000 ₽ за билеты 🙂", &values);
    assert_eq!(template, "{имя}, напоминаю про {сумма} за {за что} 🙂");
    assert_eq!(
        NudgeText::make(&template, "Борис", "500 ₽", Some("кофе"), None),
        "Борис, напоминаю про 500 ₽ за кофе 🙂"
    );
    let english = NudgeText::template_from_edited(
        "Ann, the $20 please",
        &NudgeValues { name: "Ann".into(), amount: "$20".into(), ..Default::default() },
    );
    assert_eq!(english, "{name}, the {amount} please");
}
