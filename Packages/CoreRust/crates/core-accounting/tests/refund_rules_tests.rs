//! Port of CoreAccountingTests/RefundRulesTests.swift: refunds of a purchase.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::purchase_rate::PurchaseRate;
use core_accounting::refund_index::RefundIndex;
use core_accounting::refund_rules::{RefundError, RefundRules};
use core_accounting::row_totals::RowTotals;
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::model::{
    ForWhom, PaymentMethod, Quality, RateSource, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, Uuid};

fn purchase_with(rate: i64, deleted: bool) -> TransactionEntry {
    let categories = StartingCategories::new();
    let when = moment("2026-03-02");
    TransactionEntry {
        transaction: Transaction {
            id: id(1),
            rate: Some(Decimal::from(rate)),
            rate_date: Some(day("2026-03-02")),
            rate_source: Some(RateSource::Cbr),
            amount_rub_e4: money(9000),
            note: Some("clothes".into()),
            place_id: Some(id(51)),
            payment_method_id: Some(id(60)),
            created_at: when,
            updated_at: when,
            deleted_at: deleted.then_some(when),
            ..Transaction::new(TransactionKind::Expense, when, CurrencyCode::usd(), money(100))
        },
        parts: vec![
            TransactionPart {
                id: id(11),
                category_id: Some(categories.groceries),
                quality: Some(Quality::Neutral),
                amount_rub_e4: money(5400),
                for_whom: ForWhom::Partner,
                event_id: Some(id(70)),
                ..TransactionPart::new(id(1), money(60))
            },
            TransactionPart {
                id: id(12),
                category_id: Some(categories.groceries),
                amount_rub_e4: money(3600),
                ..TransactionPart::new(id(1), money(40))
            },
        ],
    }
}

fn purchase() -> TransactionEntry {
    purchase_with(90, false)
}

fn refund_of(number: u64, part_id: Uuid, amount: i64, rubles: i64, iso: &str, deleted: bool) -> TransactionEntry {
    let when = moment(iso);
    TransactionEntry {
        transaction: Transaction {
            id: id(number),
            amount_rub_e4: money(rubles),
            created_at: when,
            updated_at: when,
            deleted_at: deleted.then_some(when),
            ..Transaction::new(TransactionKind::Refund, when, CurrencyCode::usd(), money(amount))
        },
        parts: vec![TransactionPart {
            id: id(number * 10),
            category_id: Some(StartingCategories::new().groceries),
            amount_rub_e4: money(rubles),
            refund_of_part_id: Some(part_id),
            ..TransactionPart::new(id(number), money(amount))
        }],
    }
}

fn refund(number: u64, amount: i64, rubles: i64, iso: &str) -> TransactionEntry {
    refund_of(number, id(11), amount, rubles, iso, false)
}

fn index(entries: &[TransactionEntry]) -> RefundIndex {
    RefundIndex::new(entries, &HashMap::new())
}

#[test]
fn refundsFollowAPurchaseRepricedByHand() {
    let when = moment("2026-03-02");
    let bought = TransactionEntry {
        transaction: Transaction {
            id: id(1),
            rate: Some(Decimal::from(90)),
            rate_date: Some(day("2026-03-02")),
            rate_source: Some(RateSource::Cbr),
            amount_rub_e4: money(9000),
            ..Transaction::new(TransactionKind::Expense, when, CurrencyCode::usd(), money(100))
        },
        parts: vec![TransactionPart {
            id: id(11),
            amount_rub_e4: money(9000),
            ..TransactionPart::new(id(1), money(100))
        }],
    };
    let first = refund(2, 90, 8100, "2026-03-10");
    for (rate, refunded, last) in [(50i64, 4500i64, 500i64), (200, 18_000, 2000)] {
        let repriced = PurchaseRate::repriced(&bought, Decimal::from(rate), day("2026-03-02")).unwrap();
        let followed = RefundRules::following(&repriced, std::slice::from_ref(&first));
        assert_eq!(followed.len(), 1);
        let f = &followed[0];
        assert_eq!(f.transaction.amount_rub_e4, money(refunded));
        assert_eq!(f.parts.first().map(|p| p.amount_rub_e4), Some(money(refunded)));
        assert_eq!(f.transaction.rate, Some(Decimal::from(rate)));
        assert_eq!(f.transaction.rate_source, Some(RateSource::Manual));
        assert_eq!(f.transaction.account_amount_e4, first.transaction.account_amount_e4);
        let rest = RefundRules::rubles(money(10), &repriced.parts[0], (money(90), money(refunded)));
        assert_eq!(rest, money(last));
    }
    let same = RefundRules::following(&bought, &RefundRules::following(&bought, &[first]));
    assert!(same.is_empty());
}

#[test]
fn refundsFollowOldestFirstAndSkipDeletedOnes() {
    let refunds = [
        refund(2, 30, 2000, "2026-03-10"),
        refund_of(3, id(11), 30, 2000, "2026-03-12", true),
        refund(4, 30, 2000, "2026-03-15"),
    ];
    let followed = RefundRules::following(&purchase(), &refunds);
    assert_eq!(followed.iter().map(|e| e.id()).collect::<Vec<_>>(), vec![id(2), id(4)]);
    assert_eq!(
        followed.iter().map(|e| e.transaction.amount_rub_e4).collect::<Vec<_>>(),
        vec![money(2700), money(2700)]
    );
    assert!(followed.iter().all(|e| e.transaction.rate == Some(Decimal::from(90))));
}

#[test]
fn aFullRefundTakesThePartToZeroWhateverItsOwnRublesSay() {
    let index = index(&[purchase(), refund(2, 60, 5000, "2026-03-20")]);
    assert!(index.is_linked(id(20)));
    assert_eq!(index.purchase_part(id(20)), Some(id(11)));
    assert_eq!(index.refunded(id(11)), money(60));
    assert_eq!(index.refunded_rub(id(11)), money(5400));
    assert_eq!(index.moved_contribution(id(11)), money(-5400));
    assert_eq!(index.refunds(id(11)), vec![id(2)]);
    assert_eq!(index.refunded_rub(id(12)), AmountE4::ZERO);
}

#[test]
fn aFullRefundStillZeroesThePartAfterTheRateOfThePurchaseIsEdited() {
    let mut edited = purchase_with(95, false);
    edited.parts[0].amount_rub_e4 = money(5700);
    let index = index(&[edited, refund(2, 60, 5400, "2026-03-20")]);
    assert_eq!(index.refunded_rub(id(11)), money(5700));
}

#[test]
fn aPartialRefundTakesItsShareOfTheRubles() {
    let index = index(&[purchase(), refund(2, 20, 1800, "2026-03-10"), refund(3, 10, 900, "2026-03-12")]);
    assert_eq!(index.refunded(id(11)), money(30));
    assert_eq!(index.refunded_rub(id(11)), money(2700));
    assert_eq!(index.refunded_stored_rub(id(11)), money(2700));
    assert_eq!(index.refunds(id(11)), vec![id(2), id(3)]);
}

#[test]
fn aRefundOfAGoneOrUnknownPurchaseIsARefundOfItsOwn() {
    let gone = index(&[purchase_with(90, true), refund(2, 20, 1800, "2026-03-10")]);
    assert!(!gone.is_linked(id(20)));
    let deleted_refund = index(&[purchase(), refund_of(2, id(11), 20, 1800, "2026-03-10", true)]);
    assert_eq!(deleted_refund.refunded(id(11)), AmountE4::ZERO);
}

#[test]
fn nothingIsTakenOffWhatWasNeverMySpending() {
    let mut payment = purchase();
    payment.transaction.debt_id = Some(id(201));
    let index = RefundIndex::new(
        &[payment, refund(2, 60, 5400, "2026-03-20")],
        &HashMap::from([(id(201), purchase_debt(id(201)))]),
    );
    assert_eq!(index.refunded_rub(id(11)), money(5400));
    assert_eq!(index.moved_contribution(id(11)), AmountE4::ZERO);
}

#[test]
fn theTotalsCountTheRefundInThePurchase() {
    let entries = [purchase(), refund(2, 20, 1900, "2026-03-10")];
    let index = index(&entries);
    let debts = HashMap::new();
    let purchase_day = RowTotals::from_entries([&entries[0]], &debts, &index);
    assert_eq!(purchase_day.my_expenses, money(9000 - 1800));
    let refund_day = RowTotals::from_entries([&entries[1]], &debts, &index);
    assert_eq!(refund_day.my_expenses, AmountE4::ZERO);
    assert!(refund_day.is_empty());
    assert_eq!(RowTotals::from_entries([&entries[1]], &debts, &RefundIndex::empty()).my_expenses, money(-1900));
}

#[test]
fn onlyAPurchaseOfMyOwnCanBeRefunded() {
    let categories = StartingCategories::new();
    let tree = &categories.tree;
    let ordinary = purchase();
    let refundable = |e: &TransactionEntry| RefundRules::is_refundable(&e.parts[0], e, tree, None);
    assert!(refundable(&ordinary));
    let mut for_friend = ordinary.clone();
    for_friend.parts[0].reimbursable = true;
    assert!(!refundable(&for_friend));
    let mut on_credit = ordinary.clone();
    on_credit.transaction.credit_debt_id = Some(id(201));
    assert!(!refundable(&on_credit));
    let mut debt_payment = ordinary.clone();
    debt_payment.transaction.debt_id = Some(id(200));
    assert!(!refundable(&debt_payment));
    let mut goal = ordinary.clone();
    goal.parts[0].category_id = Some(categories.goals_trip);
    assert!(!refundable(&goal));
    let mut books = ordinary.clone();
    books.transaction.external_id = Some(format!("reimb:{}:shortfall:{}", id(5), id(6)));
    assert!(!refundable(&books));
    assert!(!refundable(&purchase_with(90, true)));
    let income = entry_with(
        id(3),
        EntrySpec { kind: TransactionKind::Income, ..Default::default() },
        vec![part(id(31), money(10), None)],
    );
    assert!(!refundable(&income));
}

#[test]
fn theWholeRefundIsWhatIsLeftInThePurchasesCurrencyAtItsRate() {
    let categories = StartingCategories::new();
    let original = purchase();
    let index = index(&[original.clone(), refund(2, 20, 1800, "2026-03-10")]);
    let draft =
        RefundRules::draft(&original.parts[0], &original, None, moment("2026-03-25"), None, &index, &categories.tree)
            .unwrap();
    assert_eq!(draft.kind, TransactionKind::Refund);
    assert_eq!(draft.currency, CurrencyCode::usd());
    assert_eq!(draft.amount, money(40));
    assert_eq!(draft.rate, Some(Decimal::from(90)));
    assert_eq!(draft.rate_source, Some(RateSource::Cbr));
    assert_eq!(draft.payment_method_id, Some(id(60)));
    assert_eq!(draft.place_id, Some(id(51)));
    assert_eq!(draft.parts.len(), 1);
    assert_eq!(draft.parts[0].refund_of_part_id, Some(id(11)));
    assert_eq!(draft.parts[0].category_id, Some(categories.groceries));
    assert_eq!(draft.parts[0].for_whom, ForWhom::Partner);
    assert_eq!(draft.parts[0].event_id, Some(id(70)));
    let elsewhere = RefundRules::draft(
        &original.parts[0],
        &original,
        Some(money(5)),
        moment("2026-03-25"),
        Some(id(61)),
        &index,
        &categories.tree,
    )
    .unwrap();
    assert_eq!(elsewhere.payment_method_id, Some(id(61)));
    assert_eq!(elsewhere.amount, money(5));
}

#[test]
fn noMoreThanIsLeftIsRefunded() {
    let categories = StartingCategories::new();
    let original = purchase();
    let index = index(&[original.clone(), refund(2, 60, 5400, "2026-03-10")]);
    let draft = |part: &TransactionPart, of: &TransactionEntry, amount: Option<AmountE4>| {
        RefundRules::draft(part, of, amount, moment("2026-03-25"), None, &index, &categories.tree).err()
    };
    assert_eq!(draft(&original.parts[0], &original, None), Some(RefundError::ExceedsRemaining));
    assert_eq!(draft(&original.parts[1], &original, Some(money(41))), Some(RefundError::ExceedsRemaining));
    assert_eq!(draft(&original.parts[1], &original, Some(AmountE4::ZERO)), Some(RefundError::NotPositive));
    let mut for_friend = original.clone();
    for_friend.parts[1].reimbursable = true;
    assert_eq!(draft(&for_friend.parts[1], &for_friend, None), Some(RefundError::NotRefundable));
    assert_eq!(RefundRules::remaining(&original.parts[1], &index), money(40));
    assert_eq!(RefundRules::remaining(&original.parts[0], &index), AmountE4::ZERO);
}

#[test]
fn whatTheAccountReceivesIsAtTheRatesOfTheRefundsDay() {
    let refund_day = day("2026-03-20");
    let rates = DayRates::new(HashMap::from([
        (
            CurrencyCode::usd(),
            vec![DayRate::new(day("2026-03-02"), Decimal::from(90)), DayRate::new(refund_day, Decimal::from(95))],
        ),
        (CurrencyCode::new("KZT"), vec![DayRate::new(refund_day, Decimal::from(19) / Decimal::from(100))]),
    ]));
    let usd = CurrencyCode::usd();
    let card =
        PaymentMethod { id: id(60), name: "Card".into(), currency: Some(CurrencyCode::rub()), ..Default::default() };
    assert_eq!(RefundRules::prefill_leg(money(40), &usd, refund_day, &card, &rates), Some(money(3800)));
    let tenge = PaymentMethod {
        id: id(61),
        name: "Tenge".into(),
        currency: Some(CurrencyCode::new("KZT")),
        ..Default::default()
    };
    assert_eq!(RefundRules::prefill_leg(money(40), &usd, refund_day, &tenge, &rates), Some(money(20000)));
    let dollars =
        PaymentMethod { id: id(62), name: "Dollars".into(), currency: Some(usd.clone()), ..Default::default() };
    assert_eq!(RefundRules::prefill_leg(money(40), &usd, refund_day, &dollars, &rates), None);
    assert_eq!(RefundRules::prefill_leg(money(40), &usd, day("2026-03-25"), &card, &DayRates::empty()), None);
}

#[test]
fn theStoredRublesAddUpToThePart() {
    let jacket = purchase().parts[0].clone();
    assert_eq!(RefundRules::rubles(money(20), &jacket, (AmountE4::ZERO, AmountE4::ZERO)), money(1800));
    assert_eq!(RefundRules::rubles(money(40), &jacket, (money(20), money(1801))), money(3599));
}
