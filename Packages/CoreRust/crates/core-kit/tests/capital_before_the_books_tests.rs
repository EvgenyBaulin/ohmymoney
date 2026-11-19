//! Port of CapitalBeforeTheBooksTests.swift. Synthetic data only.
#![allow(non_snake_case)]

use core_kit::model::{Asset, AssetKind, AssetPurchase, Debt, DebtDirection, DebtOpening, DebtType};
use core_kit::{AmountE4, CurrencyCode, DateOnly};

fn the_day() -> DateOnly {
    DateOnly::new(2019, 6, 14)
}

fn asset(name: &str) -> Asset {
    Asset { name: name.into(), ..Default::default() }
}

#[test]
fn aPurchaseNeedsTheDayAndThePrice() {
    let mut flat = Asset { kind: AssetKind::Realty, currency: CurrencyCode::eur(), ..asset("Flat") };
    assert_eq!(flat.purchase(), None);
    flat.purchased_on = Some(the_day());
    assert_eq!(flat.purchase(), None, "a day without a price");
    flat.purchased_on = None;
    flat.purchase_price_e4 = Some(AmountE4::whole(120_000));
    assert_eq!(flat.purchase(), None, "a price without a day");
    flat.purchased_on = Some(the_day());
    assert_eq!(
        flat.purchase(),
        Some(AssetPurchase { day: the_day(), price_e4: AmountE4::whole(120_000), currency: CurrencyCode::eur() })
    );
}

#[test]
fn aPurchaseIsInTheCurrencyOfTheAssetAndMayCostNothing() {
    let mut gift = Asset {
        currency: CurrencyCode::usd(),
        purchased_on: Some(the_day()),
        purchase_price_e4: Some(AmountE4::ZERO),
        ..asset("Gift")
    };
    assert_eq!(gift.purchase().map(|p| p.price_e4), Some(AmountE4::ZERO), "a thing given for nothing still has a day");
    assert_eq!(gift.purchase().map(|p| p.currency), Some(CurrencyCode::usd()));
    gift.currency = CurrencyCode::rub();
    assert_eq!(
        gift.purchase().map(|p| p.currency),
        Some(CurrencyCode::rub()),
        "the price follows the currency of the asset"
    );
    gift.purchase_price_e4 = Some(AmountE4::new(-1));
    assert_eq!(gift.purchase(), None, "a price below zero is no purchase");
}

#[test]
fn anOpeningNeedsTheDayAndASumAboveZero() {
    let mut loan = Debt::new(DebtDirection::IOwe, DebtType::Loan, "Mortgage");
    assert_eq!(loan.opening(), None);
    loan.opened_on = Some(the_day());
    assert_eq!(loan.opening(), None, "a day without a sum");
    loan.original_amount_e4 = Some(AmountE4::ZERO);
    assert_eq!(loan.opening(), None, "nothing borrowed is no loan");
    loan.original_amount_e4 = Some(AmountE4::new(-10_000));
    assert_eq!(loan.opening(), None);
    loan.original_amount_e4 = Some(AmountE4::whole(4_200_000));
    assert_eq!(
        loan.opening(),
        Some(DebtOpening { day: the_day(), amount_e4: AmountE4::whole(4_200_000), currency: CurrencyCode::rub() })
    );
    loan.opened_on = None;
    assert_eq!(loan.opening(), None, "a sum without a day");
}

#[test]
fn theNewFieldsStartEmptyAndSurviveACopy() {
    let made = Debt::new(DebtDirection::IOwe, DebtType::Loan, "L");
    assert!(made.opened_on.is_none() && made.original_amount_e4.is_none());
    let asset = asset("A");
    assert!(asset.purchased_on.is_none() && asset.purchase_price_e4.is_none());
    let mut loan = Debt {
        opened_on: Some(the_day()),
        original_amount_e4: Some(AmountE4::whole(1)),
        ..Debt::new(DebtDirection::IOwe, DebtType::Loan, "L")
    };
    loan.name = "Renamed".into();
    assert_eq!(loan.opened_on, Some(the_day()));
    assert_eq!(loan.original_amount_e4, Some(AmountE4::whole(1)));
}
