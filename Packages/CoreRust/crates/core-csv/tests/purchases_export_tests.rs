//! The export of wishes, shopping, things and the purchase columns of schema 18.
#![allow(non_snake_case)]

mod common;

use common::{last, round_trip};
use core_csv::export_tables;
use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Instant, Uuid};

fn day() -> DateOnly {
    DateOnly::new(2026, 10, 29)
}

#[test]
fn aWishIsOneRow() {
    let bought = Uuid::new_v4();
    let wish = Wish {
        name: "Наушники, «серые»".into(),
        price_e4: Some(AmountE4::whole(12_990)),
        currency: CurrencyCode::new("RUB"),
        priority: 2,
        url: Some("https://example.com/a?b=c".into()),
        note: Some("после зарплаты".into()),
        created_on: day(),
        bought_transaction_id: Some(bought),
        expected_e4: Some(AmountE4::whole(11_000)),
        archived: false,
        sort: 3,
        ..Wish::default()
    };
    let row = round_trip(export_tables::WISHES, export_tables::row(&wish));
    assert_eq!(row["name"], "Наушники, «серые»");
    assert_eq!(row["price"], "12990");
    assert_eq!(row["priority"], "2");
    assert_eq!(row["created_on"], "2026-10-29");
    assert_eq!(row["bought_transaction_id"], bought.uuid_string());
    assert_eq!(row["expected"], "11000");
    assert_eq!(row["archived"], "false");
    let bare = Wish { name: "Книга".into(), created_on: day(), ..Wish::default() };
    let none = round_trip(export_tables::WISHES, export_tables::row(&bare));
    assert!(none["price"].is_empty() && none["bought_transaction_id"].is_empty() && none["expected"].is_empty());
}

#[test]
fn thePriceShoppingAndThingFiles() {
    let wish_id = Uuid::new_v4();
    let price = WishPrice { wish_id, on_date: day(), price_e4: AmountE4::whole(500), ..WishPrice::default() };
    let price_row = round_trip(export_tables::WISH_PRICES, export_tables::row(&price));
    assert!(price_row["wish_id"] == wish_id.uuid_string() && price_row["price"] == "500");
    let item = ShoppingItem { name: "Молоко".into(), done: true, created_on: day(), ..ShoppingItem::default() };
    let item_row = round_trip(export_tables::SHOPPING_ITEMS, export_tables::row(&item));
    assert!(item_row["done"] == "true" && item_row["note"].is_empty());
    let thing = OwnedItem {
        name: "Велосипед".into(),
        bought_on: Some(day()),
        price_e4: Some(AmountE4::whole(40_000)),
        tag_id: Some(Uuid::new_v4()),
        sold_on: Some(DateOnly::new(2027, 1, 5)),
        ..OwnedItem::default()
    };
    let thing_row = round_trip(export_tables::OWNED_ITEMS, export_tables::row(&thing));
    assert!(thing_row["bought_on"] == "2026-10-29" && thing_row["sold_on"] == "2027-01-05");
    assert_eq!(thing_row["sale_transaction_id"], "");
}

#[test]
fn thePurchaseColumnsOfAnOperationGoLastAndEmptyForNone() {
    let plain = Transaction {
        kind: TransactionKind::Expense,
        occurred_at: Instant::from_seconds(1_800_000_000),
        amount_e4: AmountE4::whole(100),
        ..Transaction::default()
    };
    let none = round_trip(export_tables::TRANSACTIONS, export_tables::row(&plain));
    for key in ["discount", "regret", "regret_asked_on", "refund_waiting_until", "odometer_km"] {
        assert_eq!(none[key], "");
    }
    let bought = Transaction {
        discount_e4: Some(AmountE4::whole(150)),
        regret: Some(PurchaseRegret::Yes),
        regret_asked_on: Some(day()),
        refund_waiting_until: Some(DateOnly::new(2026, 11, 12)),
        odometer_km: Some(84_210),
        ..plain
    };
    let row = round_trip(export_tables::TRANSACTIONS, export_tables::row(&bought));
    assert!(row["discount"] == "150" && row["regret"] == "yes");
    assert_eq!(row["regret_asked_on"], "2026-10-29");
    assert_eq!(row["refund_waiting_until"], "2026-11-12");
    assert_eq!(row["odometer_km"], "84210");
    let columns = export_tables::TRANSACTIONS.columns;
    assert_eq!(
        last(&columns[..columns.len() - 6], 5),
        ["discount", "regret", "regret_asked_on", "refund_waiting_until", "odometer_km"]
    );
}

#[test]
fn theBirthdayAndTheGiftBudgetOfAPersonGoLast() {
    let person = Person {
        name: "Мама".into(),
        relation: PersonRelation::Family,
        birthday: Birthday::new(3, 8, Some(1960)),
        gift_budget_e4: Some(AmountE4::whole(5_000)),
        ..Person::default()
    };
    let row = round_trip(export_tables::PEOPLE, export_tables::row(&person));
    assert!(row["birthday_month"] == "3" && row["birthday_day"] == "8");
    assert!(row["birthday_year"] == "1960" && row["gift_budget"] == "5000");
    let none =
        round_trip(export_tables::PEOPLE, export_tables::row(&Person { name: "Друг".into(), ..Person::default() }));
    assert!(none["birthday_month"].is_empty() && none["gift_budget"].is_empty());
    assert_eq!(
        last(export_tables::PEOPLE.columns, 4),
        ["birthday_month", "birthday_day", "birthday_year", "gift_budget"]
    );
}

#[test]
fn aBirthdayNeedsAMonthAndADay() {
    assert_eq!(Birthday::new(13, 1, None), None);
    assert_eq!(Birthday::new(2, 0, None), None);
    assert!(Birthday::new(2, 29, None).is_some());
}
