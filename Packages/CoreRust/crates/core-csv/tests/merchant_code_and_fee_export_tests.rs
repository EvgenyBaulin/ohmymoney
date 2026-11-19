//! Schema 26 in the CSV: the merchant code and the commission go last in `transactions.csv`, the
//! fee of an account without a card last in `bank_conditions.csv`, the picture address last in
//! `wishes.csv`, and the valuations of things are the 55th file.
#![allow(non_snake_case)]

mod common;

use common::last;
use core_csv::export_tables::{self, ALL};
use core_csv::statements::statement_entry_builder::{self, EntryRequest, StatementEntryChoice};
use core_csv::statements::statement_model::{
    ImportedOperation, StatementMoment, StatementOperationKind, StatementStatus,
};
use core_kit::kit::travel_day::TravelDay;
use core_kit::model::merchant_code::MerchantCode;
use core_kit::model::thing_valuation::Owner;
use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Instant, Uuid};

#[test]
fn theMerchantCodeKeepsFourDigitsAndRejectsTheRest() {
    assert_eq!(MerchantCode::normalized(Some("5411")).as_deref(), Some("5411"));
    assert_eq!(MerchantCode::normalized(Some(" 742 ")).as_deref(), Some("0742"));
    assert_eq!(MerchantCode::normalized_number(Some(742)).as_deref(), Some("0742"));
    assert_eq!(MerchantCode::normalized_number(Some(0)).as_deref(), Some("0000"));
    assert_eq!(MerchantCode::normalized_number(Some(10_000)), None);
    assert_eq!(MerchantCode::normalized_number(Some(-1)), None);
    assert_eq!(MerchantCode::normalized(Some("54110")), None);
    assert_eq!(MerchantCode::normalized(Some("54a1")), None);
    assert_eq!(MerchantCode::normalized(Some("")), None);
    assert_eq!(MerchantCode::normalized(None), None);
    let transaction = Transaction { kind: TransactionKind::Expense, mcc: Some("742".into()), ..Transaction::default() };
    assert_eq!(transaction.normalized().mcc.as_deref(), Some("0742"));
}

fn purchase() -> Transaction {
    Transaction {
        kind: TransactionKind::Expense,
        occurred_at: Instant::from_seconds(1_768_000_000),
        amount_e4: AmountE4::whole(150),
        ..Transaction::default()
    }
}

#[test]
fn theCodeAndTheFeeGoLastAndEmptyForNone() {
    assert_eq!(last(export_tables::TRANSACTIONS.columns, 2), ["mcc", "fee"]);
    let bought = Transaction { mcc: Some("0742".into()), fee_e4: Some(AmountE4::new(12_500)), ..purchase() };
    let row = export_tables::row(&bought);
    assert_eq!(row.len(), export_tables::TRANSACTIONS.columns.len());
    assert_eq!(last(&row, 2), ["0742", "1.25"]);
    assert_eq!(last(&export_tables::row(&purchase()), 2), ["", ""]);
}

#[test]
fn theFeeWithoutACardAndThePictureGoLast() {
    assert_eq!(export_tables::BANK_CONDITIONS.columns.last(), Some(&"no_card_fee"));
    let conditions = BankConditions {
        account_id: Uuid::new_v4(),
        no_card_fee_e4: Some(AmountE4::whole(150)),
        ..BankConditions::default()
    };
    let row = export_tables::row(&conditions);
    assert_eq!(row.len(), export_tables::BANK_CONDITIONS.columns.len());
    assert_eq!(row.last().map(String::as_str), Some("150"));
    let plain = BankConditions { account_id: Uuid::new_v4(), ..BankConditions::default() };
    assert_eq!(export_tables::row(&plain).last().map(String::as_str), Some(""));
    assert!(!conditions.is_empty());
    assert_eq!(export_tables::WISHES.columns.last(), Some(&"image_url"));
    let desk = Wish { name: "Desk".into(), created_on: DateOnly::new(2026, 11, 11), ..Wish::default() };
    let wish = Wish { image_url: Some("https://shop.example/image.jpg".into()), ..desk.clone() };
    let wish_row = export_tables::row(&wish);
    assert_eq!(wish_row.len(), export_tables::WISHES.columns.len());
    assert_eq!(wish_row.last().map(String::as_str), Some("https://shop.example/image.jpg"));
    assert_eq!(export_tables::row(&desk).last().map(String::as_str), Some(""));
}

#[test]
fn theValuationsAreTheLastOfFiftyFiveFiles() {
    assert_eq!(ALL.len(), 60);
    assert_eq!(ALL[ALL.len() - 6], export_tables::THING_VALUATIONS);
    assert_eq!(
        export_tables::THING_VALUATIONS.columns,
        ["id", "owner_kind", "owner_id", "valued_on", "value", "currency", "note", "recorded_at"]
    );
    let owner = Uuid::new_v4();
    let value = ThingValuation {
        owner: Owner::Asset,
        owner_id: owner,
        day: DateOnly::new(2026, 11, 11),
        amount_e4: AmountE4::new(1_234_500),
        currency: CurrencyCode::new("EUR"),
        note: Some("market".into()),
        recorded_at: Instant::from_seconds(1_790_000_000),
        ..ThingValuation::default()
    };
    let row = export_tables::row(&value);
    assert_eq!(row.len(), export_tables::THING_VALUATIONS.columns.len());
    assert_eq!(
        row[1..7],
        ["asset".to_string(), owner.uuid_string(), "2026-11-11".into(), "123.45".into(), "EUR".into(), "market".into()]
    );
    assert!(!export_tables::THING_VALUATIONS.columns.iter().any(|c| c.ends_with("_e4")));
}

#[test]
fn aStatementLineWritesItsCodeToTheOperation() {
    let mut line = ImportedOperation {
        profile_id: "p".into(),
        source_index: 0,
        moment: StatementMoment::new(DateOnly::new(2026, 9, 14), Some(615)),
        status: StatementStatus::Posted,
        amount: AmountE4::whole(-100),
        currency: CurrencyCode::new("RUB"),
        kind: StatementOperationKind::Purchase,
        description: "SAMPLE CAFE".into(),
        merchant: Some("SAMPLE CAFE".into()),
        mcc: Some("5812".into()),
        ..ImportedOperation::default()
    };
    let rubles = statement_entry_builder::resolve_rubles(&line, &|_, _| None).unwrap();
    let choice = StatementEntryChoice::new(None);
    let build = |line: &ImportedOperation| {
        statement_entry_builder::entry(EntryRequest {
            operation: line,
            account_id: Uuid::new_v4(),
            account_key: "a",
            import_id: Some(Uuid::new_v4()),
            zone_id: TravelDay::MOSCOW_ID,
            rubles: &rubles,
            choice: &choice,
            id: Uuid::new_v4(),
            now: Instant::from_seconds(1_800_000_000),
        })
    };
    assert_eq!(build(&line).transaction.mcc.as_deref(), Some("5812"));
    line.mcc = Some("not a code".into());
    assert_eq!(build(&line).transaction.mcc, None);
}
