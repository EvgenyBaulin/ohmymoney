//! The export of bank conditions, deposits and the columns of schema 15.
#![allow(non_snake_case)]

mod common;

use common::{last, round_trip};
use core_csv::export_tables::{self, ALL};
use core_kit::kit::decimal_math;
use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, DateOnly, MonthKey, Uuid};

#[test]
fn conditionsKeepAnAmountNotStatedEmptyAndNeverZero() {
    let account = Uuid::new_v4();
    let card = Uuid::new_v4();
    let conditions = BankConditions {
        account_id: account,
        card_id: Some(card),
        currency: CurrencyCode::new("USD"),
        free_cash_e4: Some(AmountE4::whole(100_000)),
        free_sbp_e4: Some(AmountE4::ZERO),
        min_balance_e4: Some(AmountE4::new(15_000)),
        note: Some("без «сюрпризов», \"да\"".into()),
        ..BankConditions::default()
    };
    let row = round_trip(export_tables::BANK_CONDITIONS, export_tables::row(&conditions));
    assert_eq!(row["id"], conditions.id.uuid_string());
    assert_eq!(row["payment_method_id"], account.uuid_string());
    assert_eq!(row["card_id"], card.uuid_string());
    assert_eq!(row["currency"], "USD");
    assert_eq!(row["free_cash"], "100000");
    assert_eq!(row["free_sbp"], "0");
    assert_eq!(row["free_interbank"], "");
    assert_eq!(row["service_free_spend"], "");
    assert_eq!(row["service_free_balance"], "");
    assert_eq!(row["min_balance"], "1.5");
    assert_eq!(row["note"], "без «сюрпризов», \"да\"");
    let own = BankConditions { account_id: account, ..BankConditions::default() };
    assert_eq!(round_trip(export_tables::BANK_CONDITIONS, export_tables::row(&own))["card_id"], "");
}

#[test]
fn anOfferKeepsItsRateExactly() {
    let offer = DepositOffer {
        bank_name: "Банк, «Вклад»".into(),
        rate_percent: decimal_math::foundation_decimal("15.25").unwrap(),
        term_months: Some(12),
        min_amount_e4: Some(AmountE4::whole(50_000)),
        new_client_only: true,
        topup: true,
        rate_on: DateOnly::new(2026, 10, 1),
        note: Some("акция".into()),
        archived: true,
        ..DepositOffer::default()
    };
    let row = round_trip(export_tables::DEPOSIT_OFFERS, export_tables::row(&offer));
    assert_eq!(row["bank_name"], "Банк, «Вклад»");
    assert_eq!(row["rate_percent"], "15.25");
    assert_eq!(row["term_months"], "12");
    assert_eq!(row["min_amount"], "50000");
    assert_eq!(row["max_amount"], "");
    assert_eq!(row["new_client_only"], "true");
    assert_eq!(row["needs_subscription"], "false");
    assert_eq!(row["topup"], "true");
    assert_eq!(row["rate_on"], "2026-10-01");
    assert_eq!(row["note"], "акция");
    assert_eq!(row["archived"], "true");
}

#[test]
fn theColumnsOfSchemaFifteenComeLast() {
    let methods = export_tables::PAYMENT_METHODS.columns;
    assert_eq!(last(&methods[..methods.len() - 15], 2), ["accent", "hidden"]);
    assert_eq!(export_tables::CARDS.columns.last(), Some(&"expires_on"));
    assert_eq!(last(export_tables::CUSTOM_CURRENCIES.columns, 2), ["rate_source", "coin_id"]);
    assert_eq!(last(export_tables::EXPECTED_INCOME.columns, 2), ["payout_kind", "asset_id"]);
    let files: Vec<&str> =
        ALL.iter().map(|t| t.file_name).filter(|n| *n == "bank_conditions.csv" || *n == "deposit_offers.csv").collect();
    assert_eq!(files, ["bank_conditions.csv", "deposit_offers.csv"]);
    let method = PaymentMethod { name: "Карта".into(), accent: Some("07".into()), ..PaymentMethod::default() };
    assert_eq!(round_trip(export_tables::PAYMENT_METHODS, export_tables::row(&method))["accent"], "07");
    let card = PaymentCard {
        account_id: Uuid::new_v4(),
        name: "Visa".into(),
        expires_on: Some(MonthKey::new(2029, 3)),
        ..PaymentCard::default()
    };
    assert_eq!(round_trip(export_tables::CARDS, export_tables::row(&card))["expires_on"], "2029-03");
    let coin = CustomCurrency {
        code: CurrencyCode::new("BTC"),
        name: "Bitcoin".into(),
        rate_source: Some(CustomRateSource::Coingecko),
        coin_id: Some("bitcoin".into()),
        ..CustomCurrency::default()
    };
    let currency = round_trip(export_tables::CUSTOM_CURRENCIES, export_tables::row(&coin));
    assert_eq!(currency["rate_source"], "coingecko");
    assert_eq!(currency["coin_id"], "bitcoin");
    let asset = Uuid::new_v4();
    let income = ExpectedIncome {
        name: "Дивиденды".into(),
        total_e4: AmountE4::whole(1_000),
        payout_kind: Some(PayoutKind::Dividend),
        asset_id: Some(asset),
        ..ExpectedIncome::default()
    };
    let payout = round_trip(export_tables::EXPECTED_INCOME, export_tables::row(&income));
    assert_eq!(payout["payout_kind"], "dividend");
    assert_eq!(payout["asset_id"], asset.uuid_string());
    // Nothing stated is empty, as it was before the columns existed.
    let plain = ExpectedIncome { name: "Аванс".into(), total_e4: AmountE4::whole(1), ..ExpectedIncome::default() };
    let plain = round_trip(export_tables::EXPECTED_INCOME, export_tables::row(&plain));
    assert_eq!(plain["payout_kind"], "");
    assert_eq!(plain["asset_id"], "");
}
