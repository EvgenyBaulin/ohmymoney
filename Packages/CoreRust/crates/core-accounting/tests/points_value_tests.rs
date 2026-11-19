//! Port of CoreAccountingTests/PointsValueTests.swift: points are worth what their rate says.
#![allow(non_snake_case)]

use std::collections::HashMap;

use core_accounting::cards::points::{PointsValue, PointsVerdict};
use core_kit::model::{PaymentMethod, PointsBurn};
use core_kit::{AmountE4, DateOnly, Decimal, Uuid};

fn whole(value: i64) -> AmountE4 {
    AmountE4::whole(value)
}
fn dec(text: &str) -> Decimal {
    core_kit::kit::decimal_math::decimal_from_plain(text).unwrap()
}
fn d(iso: &str) -> DateOnly {
    DateOnly::from_iso(iso).unwrap()
}
fn uid(n: u8) -> Uuid {
    Uuid::parse(&format!("00000000-0000-0000-0000-00000000000{n}")).unwrap()
}
fn burns(n: u8, name: &str, on: &str, amount: Option<i64>, archived: bool) -> PaymentMethod {
    PaymentMethod {
        id: uid(n),
        name: name.into(),
        archived,
        points_burn: Some(PointsBurn { on: d(on), amount_e4: amount.map(whole) }),
        ..Default::default()
    }
}

#[test]
fn pointsAreWorthTheirRate() {
    assert_eq!(PointsValue::rubles(whole(500), dec("0.8")), whole(400));
    assert_eq!(PointsValue::rubles(whole(500), Decimal::from(1)), whole(500));
}

#[test]
fn fivePercentInPointsAgainstThreePercentInMoney() {
    let five = Decimal::from(5);
    let three = Decimal::from(3);
    let better = PointsValue::compare(five, dec("0.8"), three, whole(10_000));
    assert!(better.verdict == PointsVerdict::Points && better.points_rubles == whole(400));
    assert!(better.money_rubles == whole(300) && better.difference() == whole(100));
    assert_eq!(better.points_effective_percent, Decimal::from(4));
    let worse = PointsValue::compare(five, dec("0.5"), three, whole(10_000));
    assert!(worse.verdict == PointsVerdict::Money && worse.difference() == whole(50));
    let tie = PointsValue::compare(five, dec("0.6"), three, whole(10_000));
    assert!(tie.verdict == PointsVerdict::Same && tie.difference() == AmountE4::ZERO);
}

#[test]
fn theBurningIsAnnouncedWithinThirtyDaysAndNeverAfterItsDay() {
    let today = d("2026-11-12");
    let soon = burns(1, "A", "2026-12-01", Some(300), false);
    let all = burns(2, "B", "2026-11-12", None, false);
    let far = burns(3, "C", "2027-03-01", Some(10), false);
    let past = burns(4, "D", "2026-11-01", Some(10), false);
    let archived = burns(5, "E", "2026-11-20", Some(10), true);
    let empty = burns(6, "F", "2026-11-20", None, false);
    let notices = PointsValue::burning(
        &[far, past, soon.clone(), archived, all.clone(), empty],
        today,
        &HashMap::from([(all.id, whole(80))]),
        &HashMap::from([(soon.id, dec("0.5"))]),
        30,
    );
    assert_eq!(notices.iter().map(|n| n.account_id).collect::<Vec<_>>(), vec![all.id, soon.id]);
    assert!(notices[0].days_left == 0 && notices[0].points == whole(80) && notices[0].rubles.is_none());
    assert!(notices[1].days_left == 19 && notices[1].rubles == Some(whole(150)));
}

#[test]
fn pointsWithoutABurnDateNeverBurn() {
    let lasting = PaymentMethod { id: uid(7), name: "Lasting".into(), ..Default::default() };
    assert!(
        PointsValue::burning(
            std::slice::from_ref(&lasting),
            d("2026-11-01"),
            &HashMap::from([(lasting.id, whole(5_000))]),
            &HashMap::new(),
            30
        )
        .is_empty()
    );
}
