//! A receipt read from its printed text: fiscal, slip, bill or another paper, and the shop of a
//! foreign one when the recognizer was sure of it.
#![allow(non_snake_case)]

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::model::TransactionKind;
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Uuid};
use core_parse::receipt::*;

const FISCAL: [&str; 10] = [
    "ООО Ромашка",
    "КАССОВЫЙ ЧЕК",
    "Приход",
    "Хлеб 1 x 45.00",
    "ИТОГ 1 250.50",
    "НДС 20% 208.42",
    "29.10.2026 18:32",
    "ФН 9960 4403 0000 0000",
    "ФД 0000012345",
    "ФП 2345678901",
];

fn receipt(lines: &[&str]) -> PrintedReceipt {
    match PrintedReceiptReader::read_lines(lines) {
        PrintedReading::Receipt(printed) => printed,
        other => panic!("not a receipt: {other:?}"),
    }
}

fn fiscal_with(index: usize, line: &'static str) -> Vec<&'static str> {
    let mut lines = FISCAL.to_vec();
    lines[index] = line;
    lines
}

#[test]
fn fiscalReceiptGivesSumMomentAndNumbers() {
    let printed = receipt(&FISCAL);
    assert_eq!(printed.kind, PaperKind::Fiscal);
    assert!(!printed.numbers_rejected);
    assert_eq!(printed.receipt.amount_e4.raw, 12_505_000);
    assert_eq!(printed.receipt.day, DateOnly::new(2026, 10, 29));
    assert_eq!(printed.receipt.time, TimeOfDay::new(18, 32));
    assert_eq!(printed.receipt.currency, CurrencyCode::rub());
    let numbers = printed.receipt.numbers().unwrap();
    // The same receipt read from its QR (no leading zeros) is the same key.
    let from_qr =
        ReceiptQRParser::parse("t=20261029T1832&s=1250.50&fn=9960440300000000&i=12345&fp=2345678901&n=1").unwrap();
    assert!(numbers.is_same_receipt(&from_qr.numbers().unwrap()));
}

#[test]
fn cameraLettersInsteadOfZerosAreRead() {
    let printed = receipt(&fiscal_with(7, "ФН: 9960 44O3 OOOO OOOO"));
    assert_eq!(printed.receipt.fiscal_drive.as_deref(), Some("9960440300000000"));
}

#[test]
fn badDriveNumberKeepsSumAndDateButNoKey() {
    let printed = receipt(&fiscal_with(7, "ФН 9960 4403 000"));
    assert!(printed.numbers_rejected);
    assert_eq!(printed.receipt.numbers(), None);
    assert_eq!(printed.receipt.amount_e4.raw, 12_505_000);
}

#[test]
fn missingSignGivesNoKey() {
    let printed = receipt(&FISCAL[..FISCAL.len() - 1]);
    // ФН and ФД make it a fiscal receipt, but without the sign the numbers do not pass.
    assert_eq!(printed.kind, PaperKind::Fiscal);
    assert!(printed.numbers_rejected);
}

#[test]
fn refundIsRecognised() {
    let printed = receipt(&fiscal_with(2, "Возврат прихода"));
    assert_eq!(printed.receipt.operation, ReceiptOperation::SaleReturn);
    assert!(printed.receipt.is_refund());
}

#[test]
fn slipIsASourceOfSumAndMoment() {
    let printed = receipt(&[
        "TERMINAL 12345678",
        "VISA ****1234",
        "SALE",
        "AMOUNT AZN 23.50",
        "RRN 123456789012",
        "AUTH CODE 123456",
        "12/11/2026 14:05:33",
        "APPROVED",
    ]);
    assert_eq!(printed.kind, PaperKind::Slip);
    assert_eq!(printed.receipt.amount_e4.raw, 235_000);
    assert_eq!(printed.receipt.currency, CurrencyCode::new("AZN"));
    assert_eq!(printed.receipt.day, DateOnly::new(2026, 11, 12));
    assert_eq!(printed.receipt.time, TimeOfDay::new(14, 5));
    assert_eq!(printed.receipt.second, Some(33));
    assert_eq!(printed.receipt.numbers(), None);
}

#[test]
fn guestBillIsNotASource() {
    let reading = PrintedReceiptReader::read_lines(&[
        "Restaurant",
        "Guest bill",
        "Total 120.00 AZN",
        "Service 10 %",
        "12.11.2026 20:10",
    ]);
    assert_eq!(reading, PrintedReading::Bill);
}

#[test]
fn billWithRussianWordIsABill() {
    assert_eq!(
        PrintedReceiptReader::read_lines(&["СЧЁТ № 4", "ИТОГО 3 500,00", "01.11.2026 21:00"]),
        PrintedReading::Bill
    );
}

#[test]
fn slipBesideABillWinsOverTheBill() {
    let printed = receipt(&["BILL", "TOTAL 50.00", "TERMINAL 1", "VISA", "AMOUNT AZN 55.00", "12.11.2026 21:00"]);
    assert_eq!(printed.kind, PaperKind::Slip);
    assert_eq!(printed.receipt.amount_e4.raw, 550_000);
}

#[test]
fn foreignReceiptGivesOnlyTotalAndMoment() {
    let printed = receipt(&["Cəmi: 7.40 ₼", "Tarix 02.11.2026", "Vaxt 10:15"]);
    assert_eq!(printed.kind, PaperKind::Other);
    assert_eq!(printed.receipt.currency, CurrencyCode::new("AZN"));
    assert_eq!(printed.receipt.amount_e4.raw, 74_000);
    assert_eq!(printed.receipt.time, TimeOfDay::new(10, 15));
}

#[test]
fn subtotalAndVatLinesAreNotTheTotal() {
    assert_eq!(
        receipt(&["Subtotal 100.00", "VAT 18.00", "Total 118.00", "01.11.2026 09:00"]).receipt.amount_e4.raw,
        1_180_000
    );
}

#[test]
fn totalOnTheNextLine() {
    assert_eq!(receipt(&["ИТОГО", "2 400,00 руб", "03.11.2026 12:00"]).receipt.amount_e4.raw, 24_000_000);
}

#[test]
fn thousandsSeparatorsAreNotDecimals() {
    let printed = receipt(&["TOTAL 1,250.50 USD", "03.11.2026 12:00"]);
    assert_eq!(printed.receipt.amount_e4.raw, 12_505_000);
    assert_eq!(printed.receipt.currency, CurrencyCode::usd());
}

#[test]
fn integerSumNeedsACurrency() {
    assert_eq!(PrintedReceiptReader::read_lines(&["ИТОГ 3 поз.", "03.11.2026 12:00"]), PrintedReading::Nothing);
    assert_eq!(receipt(&["ИТОГ 300 руб", "03.11.2026 12:00"]).receipt.amount_e4.raw, 3_000_000);
}

#[test]
fn noMomentOrNoTotalIsNothing() {
    assert_eq!(PrintedReceiptReader::read_lines(&["ИТОГ 10.00"]), PrintedReading::Nothing);
    assert_eq!(PrintedReceiptReader::read_lines(&["03.11.2026 12:00", "hello"]), PrintedReading::Nothing);
    assert_eq!(PrintedReceiptReader::read_lines(&[]), PrintedReading::Nothing);
    assert_eq!(PrintedReceiptReader::read_lines(&["ИТОГ 10.00", "31.02.2026 12:00"]), PrintedReading::Nothing);
}

#[test]
fn monthFirstDateIsSwappedOnlyWhenDayFirstIsImpossible() {
    assert_eq!(receipt(&["TOTAL 10.00", "11/25/2026 08:00"]).receipt.day, DateOnly::new(2026, 11, 25));
    assert_eq!(receipt(&["TOTAL 10.00", "05/06/2026 08:00"]).receipt.day, DateOnly::new(2026, 6, 5));
}

#[test]
fn dateAndTimeOnSeparateLines() {
    let printed = receipt(&["ИТОГ 10.00", "2026-11-03", "09:41"]);
    assert_eq!(printed.receipt.day, DateOnly::new(2026, 11, 3));
    assert_eq!(printed.receipt.time, TimeOfDay::new(9, 41));
}

#[test]
fn foreignCurrencyDoesNotMatchARoubleOperation() {
    let receipt = ReceiptQR {
        currency: CurrencyCode::new("AZN"),
        ..ReceiptQR::new(DateOnly::new(2026, 11, 3), TimeOfDay::new(9, 0), AmountE4::new(1_000_000))
    };
    let calendar = CalendarContext::utc();
    let operation = ReceiptCandidate::new(
        Uuid::new_v4(),
        TransactionKind::Expense,
        calendar.moment(receipt.day, 8, 0),
        AmountE4::new(1_000_000),
    );
    let ReceiptProposal::New(draft) = ReceiptMatch::propose(&receipt, &[operation], &calendar) else {
        panic!("a rouble operation must not take an AZN receipt")
    };
    assert_eq!(draft.currency, CurrencyCode::new("AZN"));
}

// MARK: The shop of a foreign receipt

fn recognized(lines: &[&str], confidence: f32) -> Vec<RecognizedLine> {
    lines.iter().map(|l| RecognizedLine { text: l.to_string(), confidence }).collect()
}

fn printed(lines: &[RecognizedLine]) -> PrintedReceipt {
    match PrintedReceiptReader::read_recognized(lines) {
        PrintedReading::Receipt(printed) => printed,
        other => panic!("not a receipt: {other:?}"),
    }
}

const FOREIGN: [&str; 5] = ["Sample Market LLC", "Tax ID 1234567", "Cəmi: 7.40 ₼", "Tarix 02.11.2026", "Vaxt 10:15"];

#[test]
fn aConfidentlyReadForeignReceiptNamesTheShop() {
    let result = printed(&recognized(&FOREIGN, 0.95));
    assert_eq!(result.kind, PaperKind::Other);
    assert_eq!(result.merchant.as_deref(), Some("Sample Market LLC"));
    assert_eq!(result.receipt.amount_e4.raw, 74_000);
}

#[test]
fn aDimlyReadForeignReceiptGivesOnlyTotalAndMoment() {
    let result = printed(&recognized(&FOREIGN, 0.55));
    assert_eq!(result.merchant, None);
    assert_eq!(result.receipt.amount_e4.raw, 74_000);
    assert_eq!(result.receipt.time, TimeOfDay::new(10, 15));
}

#[test]
fn oneDimShopLineIsNotTrustedEvenWhenTheRestIsClear() {
    let mut lines = recognized(&FOREIGN, 0.97);
    lines[0].confidence = 0.4;
    assert_eq!(printed(&lines).merchant, None);
}

#[test]
fn textWithoutConfidencesNamesNoShop() {
    assert_eq!(receipt(&FOREIGN).merchant, None);
}

#[test]
fn theShopIsTheFirstNameLikeLineOfTheHeaderNotAReceiptWordOrANumber() {
    let lines = ["RECEIPT", "No 00123", "Cafe Aroma", "Baku, Main St 5", "Total 12.00 EUR", "02.11.2026 10:15"];
    assert_eq!(printed(&recognized(&lines, 0.9)).merchant.as_deref(), Some("Cafe Aroma"));
}

#[test]
fn aHeaderWithNoNameLikeLineNamesNoShop() {
    let lines = ["12345", "02.11.2026 10:15", "Total 12.00 EUR", "Thank you"];
    assert_eq!(printed(&recognized(&lines, 0.9)).merchant, None);
}

#[test]
fn aFiscalReceiptDoesNotTakeAShopFromPrint() {
    assert_eq!(printed(&recognized(&FISCAL, 0.95)).merchant, None);
}
