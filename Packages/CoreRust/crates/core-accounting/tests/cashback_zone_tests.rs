//! Port of CoreAccountingTests/CashbackZoneTests.swift: cashback of a purchase made in another
//! zone.
#![allow(non_snake_case)]

mod common;

use common::cashback::{CashbackFixture, Op};
use common::*;
use core_accounting::cards::cashback::{CashbackHolders, CashbackMath};
use core_kit::model::TransactionEntry;
use core_kit::{AmountE4, CalendarContext, DateOnly, Zone};

fn coffee(f: &CashbackFixture, zone: Option<&str>) -> TransactionEntry {
    let mut entry = f.operation(
        "09-30",
        &[(Some(f.coffee), money(350))],
        Some(f.t_bank),
        Op { card: Some(f.black), ..Op::default() },
    );
    entry.transaction.occurred_at =
        CalendarContext::utc().noon(DateOnly::from_iso("2026-09-30").unwrap()).adding_seconds(6 * 3600);
    entry.transaction.time_zone_id = zone.map(String::from);
    entry
}

#[test]
fn aPurchaseOfTheLastEveningOfSeptemberAtHomeTakesSeptembersRule() {
    let f = CashbackFixture::new();
    assert_eq!(f.expected(&coffee(&f, None)).unwrap().rubles, m("35"));
}

#[test]
fn theSameInstantInBaliIsOctobersAndTakesTheRuleOfOctober() {
    let f = CashbackFixture::new();
    assert_eq!(f.expected(&coffee(&f, Some("Asia/Makassar"))).unwrap().rubles, m("10.5"));
}

#[test]
fn theZoneItWasRecordedInDecidesWhateverZoneReadsIt() {
    let f = CashbackFixture::new();
    let bali = CalendarContext::in_zone(Zone::from_identifier("Asia/Makassar").unwrap());
    let moscow = CalendarContext::in_zone(Zone::from_identifier("Europe/Moscow").unwrap());
    let entry = coffee(&f, Some("Asia/Makassar"));
    for calendar in [bali, moscow] {
        let holder =
            CashbackHolders::holder(entry.transaction.payment_method_id, entry.transaction.card_id, Some(f.sber));
        let expected =
            CashbackMath::expected(&entry, holder, &f.book, &f.tree, &calendar, &|_| AmountE4::ZERO).unwrap();
        assert_eq!(expected.rubles, m("10.5"));
    }
}
