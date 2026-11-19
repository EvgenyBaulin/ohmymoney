//! Port of CoreAccountingTests/SplitPurchaseTests.swift: split purchases, editable dates and
//! payments.
#![allow(non_snake_case)]

use core_accounting::split_purchase::{SplitInterval, SplitPurchase};
use core_kit::model::SplitPayment;
use core_kit::{AmountE4, DateOnly};

fn day(text: &str) -> DateOnly {
    DateOnly::from_iso(text).unwrap()
}

#[test]
fn twoWeeksAndMonthlyKeepTheFirstDate() {
    let first = day("2027-01-31");
    let fortnight = SplitPurchase::schedule(AmountE4::whole(2700), 4, first, SplitInterval::TwoWeeks).unwrap();
    assert_eq!(
        fortnight.iter().map(|p| p.day).collect::<Vec<_>>(),
        vec![first, day("2027-02-14"), day("2027-02-28"), day("2027-03-14")]
    );
    let monthly = SplitPurchase::schedule(AmountE4::whole(2700), 3, first, SplitInterval::Month).unwrap();
    assert_eq!(monthly.iter().map(|p| p.day).collect::<Vec<_>>(), vec![first, day("2027-02-28"), day("2027-03-31")]);
}

#[test]
fn commissionComesFromTheEditedSchedule() {
    let rows = vec![
        SplitPayment { day: day("2026-11-11"), amount_e4: AmountE4::whole(2000), ..Default::default() },
        SplitPayment { day: day("2026-11-30"), amount_e4: AmountE4::whole(3500), ..Default::default() },
    ];
    assert_eq!(SplitPurchase::markup(AmountE4::whole(5000), &rows), Ok(AmountE4::whole(500)));
    assert!(SplitPurchase::markup(AmountE4::whole(6000), &rows).is_err());
    let reversed: Vec<SplitPayment> = rows.iter().rev().cloned().collect();
    assert!(SplitPurchase::markup(AmountE4::whole(5000), &reversed).is_err());
}
