//! Port of CoreAccountingTests/DigitalRubleTests.swift: a wallet of the digital ruble earns
//! nothing.
#![allow(non_snake_case)]

use std::collections::HashSet;

use core_accounting::accounts::digital_ruble::{DigitalRuble, DigitalRubleIssue};
use core_kit::model::{DepositTerms, InterestPeriod, PaymentMethod};
use core_kit::{AmountE4, CurrencyCode, Decimal, Uuid};

fn terms() -> DepositTerms {
    DepositTerms { rate: Decimal::from(16), period: InterestPeriod::Monthly, ..Default::default() }
}

#[test]
fn anOrdinaryAccountHasNoIssuesWhateverItEarns() {
    let account = PaymentMethod {
        name: "Savings".into(),
        currency: Some(CurrencyCode::usd()),
        interest: Some(terms()),
        cashback_monthly_cap_e4: Some(AmountE4::whole(5)),
        ..Default::default()
    };
    assert!(DigitalRuble::issues(&account).is_empty());
    assert!(DigitalRuble::allows_interest_and_cashback(&account));
}

#[test]
fn aMarkedAccountNamesWhatItMayNotHave() {
    let account = PaymentMethod {
        name: "Wallet".into(),
        currency: Some(CurrencyCode::usd()),
        other_currencies: vec![CurrencyCode::eur()],
        interest: Some(terms()),
        cashback_monthly_cap_e4: Some(AmountE4::whole(5)),
        digital_ruble: true,
        ..Default::default()
    };
    assert_eq!(
        DigitalRuble::issues(&account).into_iter().collect::<HashSet<_>>(),
        HashSet::from([DigitalRubleIssue::HasInterest, DigitalRubleIssue::HasCashback, DigitalRubleIssue::NotRubles])
    );
    assert!(!DigitalRuble::allows_interest_and_cashback(&account));
    let clean = PaymentMethod {
        name: "Wallet".into(),
        currency: Some(CurrencyCode::rub()),
        digital_ruble: true,
        ..Default::default()
    };
    assert!(DigitalRuble::issues(&clean).is_empty());
    let unsaid = PaymentMethod { name: "Wallet".into(), currency: None, digital_ruble: true, ..Default::default() };
    assert!(DigitalRuble::issues(&unsaid).is_empty());
}

#[test]
fn makingAWalletStripsInterestCashbackAndOtherCurrencies() {
    let account = PaymentMethod {
        name: "Card".into(),
        currency: Some(CurrencyCode::usd()),
        other_currencies: vec![CurrencyCode::eur()],
        cashback_points_account_id: Some(Uuid::new_v4()),
        interest: Some(terms()),
        cushion: true,
        cashback_monthly_cap_e4: Some(AmountE4::whole(5)),
        cashback_choice_day: Some(3),
        ..Default::default()
    };
    let wallet = DigitalRuble::made(&account);
    assert!(wallet.digital_ruble && wallet.currency == Some(CurrencyCode::rub()) && wallet.other_currencies.is_empty());
    assert!(wallet.interest.is_none() && wallet.cashback_points_account_id.is_none());
    assert!(wallet.cashback_monthly_cap_e4.is_none() && wallet.cashback_choice_day.is_none());
    assert!(DigitalRuble::issues(&wallet).is_empty());
    // The rest of the account stays as it was.
    assert!(wallet.id == account.id && wallet.name == "Card" && wallet.cushion);
}
