//! A bank's text gives the stored merchant code and commission. Synthetic data only.
#![allow(non_snake_case)]

use core_kit::{AmountE4, CurrencyCode, Money};
use core_parse::quick_entry::{BankMessage, BankOperation, BankStoredFields};

#[test]
fn aBankTextGivesTheCodeAndAFeeOfTheOperationsCurrencyOnly() {
    let mut message = BankMessage::new(BankOperation::Purchase, Money::new(AmountE4::whole(100), CurrencyCode::rub()));
    assert!(message.merchant_code().is_none() && message.stored_fields().is_none());
    message.mcc = Some(742);
    message.fee = Some(Money::new(AmountE4::new(12_500), CurrencyCode::rub()));
    assert_eq!(message.merchant_code().as_deref(), Some("0742"));
    let fields = message.stored_fields();
    assert_eq!(fields.as_ref().and_then(|f| f.mcc.clone()).as_deref(), Some("0742"));
    assert_eq!(fields.as_ref().and_then(|f| f.commission(&CurrencyCode::rub())), Some(AmountE4::new(12_500)));
    assert_eq!(fields.as_ref().and_then(|f| f.commission(&CurrencyCode::new("USD"))), None);
    message.mcc = Some(12_345);
    message.fee = Some(Money::new(AmountE4::ZERO, CurrencyCode::rub()));
    assert_eq!(message.merchant_code(), None);
    assert_eq!(message.stored_fields().and_then(|f| f.commission(&CurrencyCode::rub())), None);
    message.fee = None;
    assert_eq!(message.stored_fields(), None);
}

#[test]
fn theFieldsRoundTripAsJSONForTheDraftThatKeepsThem() {
    let fields = BankStoredFields::new(Some("5"), Some(Money::new(AmountE4::new(1), CurrencyCode::new("EUR"))));
    assert_eq!(fields.mcc.as_deref(), Some("0005"));
    let back: BankStoredFields = serde_json::from_str(&serde_json::to_string(&fields).unwrap()).unwrap();
    assert_eq!(back, fields);
}
