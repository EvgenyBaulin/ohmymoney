//! Paste into the entry field: one bank text, a list of them, a history copied from the bank's
//! app, duplicates of what is written, cards by their digits, shops and the line a text makes.
#![allow(non_snake_case)]

mod common;

use common::bank_samples::bank_samples;
use common::{dec, pyaterochka, vocabulary};
use core_kit::model::TransactionKind;
use core_kit::model::parsed_input::Entry;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Money, Uuid};
use core_parse::quick_entry::*;

fn money(text: &str) -> Money {
    Money::new(AmountE4::from_decimal(dec(text)).unwrap(), CurrencyCode::rub())
}

fn parser() -> BankTextParser {
    BankTextParser::default()
}

fn today() -> DateOnly {
    DateOnly::new(2026, 10, 13)
}

fn d(month: i64, day: i64) -> DateOnly {
    DateOnly::new(2026, month, day)
}

// MARK: What a paste is

#[test]
fn anOrdinaryTextIsPastedAsItIs() {
    let text = "Обед с коллегами 1450 вчера";
    assert_eq!(parser().reading(text, Some(today())), PasteReading::Plain(text.into()));
}

#[test]
fn oneBankTextIsOneMessage() {
    let reading = parser().reading("Покупка, карта *3230. 1 250 ₽. PYATEROCHKA. Доступно 52 340,11 ₽", Some(today()));
    let PasteReading::Message(message) = reading else { panic!("not a message: {reading:?}") };
    assert_eq!(message.card_last4.as_deref(), Some("3230"));
    assert_eq!(message.money, money("1250"));
}

#[test]
fn aListOfPushesIsAListOfMessages() {
    let text = "MIR-3230 12:45 Покупка 1250р PYATEROCHKA Баланс: 52340.11р\nMIR-3230 13:10 Покупка 320р LENTA Баланс: 52020.11р\nMIR-3230 14:00 Оплата 99р APPLE.COM/BILL Баланс: 51921.11р";
    let PasteReading::List(items) = parser().reading(text, Some(today())) else { panic!("not a list") };
    assert_eq!(items.len(), 3);
    let sums: Vec<Money> = items.iter().filter_map(|i| i.message.as_ref()).map(|m| m.money.clone()).collect();
    assert_eq!(sums, vec![money("1250"), money("320"), money("99")]);
}

#[test]
fn textsSeparatedByBlankLinesAreSeveral() {
    let text =
        "Покупка, карта *3230. 300 ₽. LENTA. Доступно 1 000 ₽\nПокупка, карта *3230. 200 ₽. MAGNIT. Доступно 800 ₽";
    assert_eq!(parser().items(text, None).iter().filter(|i| i.message.is_some()).count(), 2);
}

#[test]
fn aLetterWithTheFieldsOnSeparateLinesIsOneMessage() {
    let text = "Покупка\nКарта *3230\nСумма 1250.00 RUB\nPYATEROCHKA\nДоступно 52340.11 RUB";
    let items = parser().items(text, None);
    assert_eq!(items.len(), 1);
    let message = items[0].message.clone().unwrap();
    assert_eq!(message.money, money("1250"));
    assert_eq!(message.merchant.as_deref(), Some("PYATEROCHKA"));
    assert_eq!(message.balance, Some(money("52340.11")));
}

#[test]
fn aMostlyOrdinaryTextWithOnePushInItStaysAText() {
    let text = "Привет!\nВот что пришло утром:\nПокупка, карта *3230. 300 ₽. LENTA. Доступно 1 000 ₽\nКак дела?\nУвидимся вечером.";
    assert_eq!(parser().reading(text, Some(today())), PasteReading::Plain(text.into()));
}

// MARK: A history copied from the bank's app

#[test]
fn rowsOfAHistoryAreReadWithTheirDays() {
    let text = "PYATEROCHKA −1 250,00 ₽ 12 октября\nYANDEX GO −450,50 ₽ 12 октября\nИван И. +3 000 ₽ 11 октября";
    let messages: Vec<BankMessage> =
        parser().items(text, Some(today())).into_iter().filter_map(|i| i.message).collect();
    assert_eq!(messages.len(), 3);
    assert_eq!(
        messages.iter().map(|m| m.operation).collect::<Vec<_>>(),
        vec![BankOperation::Purchase, BankOperation::Purchase, BankOperation::Income]
    );
    assert_eq!(
        messages.iter().map(|m| m.money.clone()).collect::<Vec<_>>(),
        vec![money("1250"), money("450.5"), money("3000")]
    );
    assert_eq!(
        messages.iter().map(|m| m.merchant.as_deref()).collect::<Vec<_>>(),
        vec![Some("PYATEROCHKA"), Some("YANDEX GO"), Some("Иван И.")]
    );
    assert_eq!(
        messages.iter().map(|m| m.day).collect::<Vec<_>>(),
        vec![Some(d(10, 12)), Some(d(10, 12)), Some(d(10, 11))]
    );
}

#[test]
fn aSingleSignedRowIsNotABankText() {
    assert_eq!(parser().reading("кофе −250 ₽ вчера", Some(today())), PasteReading::Plain("кофе −250 ₽ вчера".into()));
}

fn row_day(row: &str, on: DateOnly) -> Option<DateOnly> {
    parser().read_history_row(row, Some(on)).and_then(|m| m.day)
}

#[test]
fn daysAreReadInAllTheirWritings() {
    let day = |row: &str| row_day(row, today());
    assert_eq!(day("LENTA −300 ₽ вчера"), Some(d(10, 12)));
    assert_eq!(day("LENTA −300 ₽ позавчера"), Some(d(10, 11)));
    assert_eq!(day("LENTA −300 ₽ сегодня"), Some(today()));
    assert_eq!(day("LENTA −300 ₽ 05.10"), Some(d(10, 5)));
    assert_eq!(day("LENTA −300 ₽ 05.10.2025"), Some(DateOnly::new(2025, 10, 5)));
    assert_eq!(day("LENTA −300 ₽ 5 окт"), Some(d(10, 5)));
    assert_eq!(day("LENTA −300 ₽ 5 октября 2024"), Some(DateOnly::new(2024, 10, 5)));
    assert_eq!(day("LENTA −300 ₽"), None);
}

#[test]
fn aDayAfterTodayWithoutAYearMeansLastYear() {
    assert_eq!(row_day("LENTA −300 ₽ 28 декабря", DateOnly::new(2026, 1, 3)), Some(DateOnly::new(2025, 12, 28)));
}

#[test]
fn aDayTheCalendarDoesNotHaveIsNoDay() {
    assert_eq!(row_day("LENTA −300 ₽ 31.09", today()), None);
    assert_eq!(row_day("LENTA −300 ₽ 29.02.2026", today()), None);
}

// MARK: Duplicates

fn known(day: DateOnly, kind: TransactionKind, sum: &str) -> KnownOperation {
    KnownOperation { day, kind, money: money(sum) }
}

#[test]
fn anOperationAlreadyWrittenIsNotTicked() {
    let items = parser().items("PYATEROCHKA −1 250,00 ₽ 12 октября\nYANDEX GO −450,50 ₽ 12 октября", Some(today()));
    let candidates = BankImport::candidates(&items, &[known(d(10, 12), TransactionKind::Expense, "1250")], today());
    assert_eq!(candidates.iter().map(|c| c.is_duplicate).collect::<Vec<_>>(), vec![true, false]);
    assert_eq!(candidates.iter().map(|c| c.is_selected).collect::<Vec<_>>(), vec![false, true]);
}

#[test]
fn oneWrittenOperationCoversOnlyOneOfTwoAlikeOnes() {
    let items = parser().items("KOFE −250 ₽ 12 октября\nKOFE −250 ₽ 12 октября", Some(today()));
    let candidates = BankImport::candidates(&items, &[known(d(10, 12), TransactionKind::Expense, "250")], today());
    assert_eq!(candidates.iter().map(|c| c.is_duplicate).collect::<Vec<_>>(), vec![true, false]);
}

#[test]
fn theSameAmountOfAnotherKindOrDayIsNotADuplicate() {
    let items = parser().items("KOFE −250 ₽ 12 октября\nИван И. +250 ₽ 12 октября", Some(today()));
    let written = [known(d(10, 11), TransactionKind::Expense, "250"), known(d(10, 12), TransactionKind::Refund, "250")];
    assert!(BankImport::candidates(&items, &written, today()).iter().all(|c| !c.is_duplicate));
}

#[test]
fn aPushWithoutADayIsTodays() {
    let items = parser().items("Покупка, карта *3230. 300 ₽. LENTA. Доступно 1 000 ₽", None);
    let candidates = BankImport::candidates(&items, &[known(today(), TransactionKind::Expense, "300")], today());
    assert_eq!(candidates.iter().map(|c| c.is_duplicate).collect::<Vec<_>>(), vec![true]);
}

// MARK: Cards

fn card(last4: &str) -> CardDigits {
    CardDigits { card_id: Some(Uuid::new_v4()), account_id: Uuid::new_v4(), last4: last4.into() }
}

fn lenta_push() -> BankMessage {
    parser().parse("Покупка, карта *3230. 300 ₽. LENTA. Доступно 1 000 ₽", None).unwrap()
}

#[test]
fn aCardIsFoundByItsLastDigits() {
    let found = card("3230");
    let index = CardDigitsIndex::new(&[found.clone(), card("9999")]);
    assert_eq!(index.lookup(&lenta_push()), CardDigitsLookup::Card(found));
}

#[test]
fn unknownDigitsAreAskedOnce() {
    assert_eq!(CardDigitsIndex::new(&[]).lookup(&lenta_push()), CardDigitsLookup::Unknown { last4: "3230".into() });
}

#[test]
fn twoCardsWithTheSameEndingAreAmbiguous() {
    let (first, second) = (card("3230"), card("3230"));
    assert_eq!(
        CardDigitsIndex::new(&[first.clone(), second.clone()]).lookup(&lenta_push()),
        CardDigitsLookup::Ambiguous(vec![first, second])
    );
}

#[test]
fn aTextWithoutDigitsNamesNoCard() {
    let message = parser().parse("Пополнение, счет RUB. 5 000 ₽. Доступно 7 000 ₽", None).unwrap();
    assert_eq!(CardDigitsIndex::new(&[]).lookup(&message), CardDigitsLookup::None);
}

// MARK: The balance

#[test]
fn theBalanceOfferIsOffByDefault() {
    const { assert!(!BankMessage::RECONCILE_OFFERED_BY_DEFAULT) };
}

// MARK: Shops

#[test]
fn aShopOfTheOwnersListWinsOverTheBuiltInNames() {
    let places = [Entry {
        id: pyaterochka(), name: "Пятёрочка у дома".into(), aliases: vec!["pyaterochka".into()]
    }];
    let resolved = BankMerchants::resolve("PYATEROCHKA 4512 RUS", &places).unwrap();
    assert_eq!(resolved.place_id, Some(pyaterochka()));
    assert_eq!(resolved.name, "Пятёрочка у дома");
    assert!(resolved.is_known_place);
}

#[test]
fn aChainWithoutAPlaceGetsItsRussianName() {
    let resolved = BankMerchants::resolve("YANDEX GO", &[]).unwrap();
    assert_eq!(resolved.name, "Яндекс Go");
    assert_eq!(resolved.place_id, None);
}

#[test]
fn aChainFindsThePlaceOfThatName() {
    let resolved = BankMerchants::resolve("PYATEROCHKA", &vocabulary().places).unwrap();
    assert_eq!(resolved.place_id, Some(pyaterochka()));
    assert_eq!(resolved.name, "Пятёрочка");
}

#[test]
fn shortChainNamesMustBeWholeWords() {
    let name = |raw: &str| BankMerchants::resolve(raw, &[]).map(|r| r.name);
    assert_eq!(name("MTS").as_deref(), Some("МТС"));
    assert_ne!(name("MTSENSK TRANS").as_deref(), Some("МТС"));
    assert_eq!(name("OZON.RU").as_deref(), Some("Ozon"));
}

#[test]
fn anUnknownShopKeepsItsNameInSmallLetters() {
    assert_eq!(BankMerchants::resolve("KOFEMANIYA", &[]).map(|r| r.name).as_deref(), Some("Kofemaniya"));
    assert_eq!(BankMerchants::resolve("Кофемания", &[]).map(|r| r.name).as_deref(), Some("Кофемания"));
}

#[test]
fn branchNumbersAndCountriesAreDropped() {
    assert_eq!(BankMerchants::cleaned("MAGNIT 9876 RUS").as_deref(), Some("MAGNIT"));
    assert_eq!(BankMerchants::cleaned("SHOP #12345").as_deref(), Some("SHOP"));
    assert_eq!(BankMerchants::cleaned("RUS").as_deref(), Some("RUS"));
    assert_eq!(BankMerchants::cleaned("   "), None);
}

// MARK: The line it makes

#[test]
fn theSuggestedLineIsReadBackAsTheSameOperation() {
    let entry_parser = common::parser();
    for sample in bank_samples() {
        let message = parser().parse(sample.text, None).unwrap_or_else(|| panic!("{}", sample.text));
        let place = message.merchant.as_deref().and_then(|m| BankMerchants::resolve(m, &vocabulary().places));
        let line = message.suggested_line(place.as_ref().map(|p| p.name.as_str()));
        let parsed = entry_parser.parse(&line, common::today(), None);
        let what = format!("{line} ← {}", sample.text);
        assert_eq!(parsed.amount, Some(message.money.amount.decimal()), "{what}");
        assert_eq!(parsed.kind, message.kind(), "{what}");
        assert_eq!(parsed.currency.unwrap_or_else(CurrencyCode::rub), message.money.currency, "{what}");
        if let Some(id) = place.and_then(|p| p.place_id) {
            assert_eq!(parsed.place_id, Some(id), "{line}");
        }
    }
}

#[test]
fn theLineOfAKnownShopIsTheExampleOfTheOwner() {
    let message = parser().parse("Покупка 1 250,00 ₽ PYATEROCHKA 4512 Карта *3230 Баланс 52 340,11 ₽", None).unwrap();
    let place = BankMerchants::resolve(message.merchant.as_deref().unwrap(), &vocabulary().places);
    assert_eq!(message.suggested_line(place.as_ref().map(|p| p.name.as_str())), "Пятёрочка 1250");
}

#[test]
fn aForeignAmountKeepsItsCurrencyInTheLine() {
    let message = parser().parse("Покупка, карта *3230. 25,50 $. STEAM. Доступно 3 000 ₽", None).unwrap();
    assert_eq!(message.suggested_line(None), "STEAM 25.5 USD");
}

#[test]
fn aRefundAndAnIncomeNameThemselves() {
    let refund = parser().parse("Возврат покупки, карта *3230. 700 ₽. OZON. Доступно 8 000 ₽", None).unwrap();
    assert_eq!(refund.suggested_line(None), "возврат OZON 700");
    let income = parser().parse("MIR-3230 09:00 Зарплата 85000р Баланс: 90000.00р", None).unwrap();
    assert_eq!(income.suggested_line(None), "+85000");
}
