//! Texts of banks. The texts are made up: the shapes are the ones banks use, every digit is
//! invented.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::bank_samples::{NOT_BANK, bank_samples};
use common::dec;
use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::text;
use core_kit::{AmountE4, CurrencyCode};
use core_parse::quick_entry::{BankBrand, BankOperation, BankTextParser};

fn amount(value: &str) -> AmountE4 {
    AmountE4::from_decimal(dec(value)).unwrap()
}

fn parser() -> BankTextParser {
    BankTextParser::default()
}

#[test]
fn readsTheSample() {
    let parser = parser();
    for sample in bank_samples() {
        let message = parser.parse(sample.text, None).unwrap_or_else(|| panic!("not read: {}", sample.text));
        let what = sample.text;
        assert_eq!(message.bank, sample.bank, "{what}");
        assert_eq!(message.operation, sample.operation, "{what}");
        assert_eq!(message.money.amount, amount(sample.amount), "{what}");
        assert_eq!(message.money.currency, CurrencyCode::new(sample.currency), "{what}");
        assert_eq!(message.merchant.as_deref(), sample.merchant, "{what}");
        assert_eq!(message.card_last4.as_deref(), sample.last4, "{what}");
        assert_eq!(message.is_account_digits, sample.account, "{what}");
        assert_eq!(message.balance.map(|b| b.amount), sample.balance.map(amount), "{what}");
        assert_eq!(message.time, sample.time.map(|(h, m)| TimeOfDay::new(h, m)), "{what}");
    }
}

#[test]
fn leavesOrdinaryTextAlone() {
    for text in NOT_BANK {
        assert_eq!(parser().parse(text, None), None, "{text}");
    }
}

#[test]
fn theCorpusCoversEveryBankAndEveryOperation() {
    let banks: HashSet<BankBrand> = bank_samples().iter().map(|s| s.bank).collect();
    let all_banks: HashSet<BankBrand> = BankBrand::ALL.iter().copied().filter(|b| *b != BankBrand::Unknown).collect();
    assert_eq!(banks, all_banks);
    let operations: HashSet<BankOperation> = bank_samples().iter().map(|s| s.operation).collect();
    let all_operations: HashSet<BankOperation> =
        BankOperation::ALL.iter().copied().filter(|o| *o != BankOperation::Fee).collect();
    assert_eq!(operations, all_operations);
}

#[test]
fn theBalanceIsNeverTheAmount() {
    let message = parser().parse("Покупка, карта *3230. 300 ₽. Доступно 52 340,11 ₽", None).unwrap();
    assert_eq!(message.money.amount, amount("300"));
    assert_eq!(message.balance.map(|b| b.amount), Some(amount("52340.11")));
}

#[test]
fn aHugeAmountIsNotRead() {
    assert_eq!(parser().parse("MIR-3230 12:45 Покупка 99999999999999р X Баланс: 1р", None), None);
}

#[test]
fn aTextLongerThanAnySmsIsNotRead() {
    let text = "слово ".repeat(1_000) + "MIR-3230 Покупка 100р X Баланс: 1р";
    assert_eq!(parser().parse(&text, None), None);
}

#[test]
fn theTextIsKeptAsItCame() {
    let source = "  Покупка, карта *3230. 300 ₽. LENTA. Доступно 1 000 ₽ \n";
    let message = parser().parse(source, None).unwrap();
    assert_eq!(message.source, text::trimmed(source));
}

#[test]
fn noBreakSpacesGroupThousandsToo() {
    let message =
        parser().parse("Покупка, карта *3230. 1\u{00A0}250\u{00A0}₽. LENTA. Доступно 9\u{202F}000 ₽", None).unwrap();
    assert_eq!(message.money.amount, amount("1250"));
    assert_eq!(message.balance.map(|b| b.amount), Some(amount("9000")));
}
