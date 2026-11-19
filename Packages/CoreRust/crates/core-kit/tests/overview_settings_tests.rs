//! Port of OverviewSettingsTests.swift.
#![allow(non_snake_case)]

use core_kit::AmountE4;
use core_kit::model::OverviewSettings;

#[test]
fn theKeyIsStable() {
    assert_eq!(OverviewSettings::SMALL_PURCHASE_LIMIT_KEY, "overview.smallPurchaseLimit");
}

#[test]
fn aStoredLimitIsWholeRubles() {
    assert_eq!(OverviewSettings::small_purchase_limit(Some("300")), Some(AmountE4::whole(300)));
    assert_eq!(OverviewSettings::small_purchase_limit(Some(" 1500 ")), Some(AmountE4::whole(1_500)));
}

#[test]
fn noLimitIsNotASmallPurchase() {
    for stored in [None, Some(""), Some("0"), Some("-5"), Some("ten"), Some("12.5")] {
        assert_eq!(OverviewSettings::small_purchase_limit(stored), None, "{stored:?}");
    }
}

#[test]
fn aTypingSlipIsNoLimit() {
    assert!(OverviewSettings::small_purchase_limit(Some("1000000")).is_some());
    assert_eq!(OverviewSettings::small_purchase_limit(Some("1000001")), None);
}

#[test]
fn theTextToStoreRoundTrips() {
    assert_eq!(OverviewSettings::text_for_small_purchase_limit(Some(450)), "450");
    assert_eq!(OverviewSettings::text_for_small_purchase_limit(None), "");
    assert_eq!(OverviewSettings::text_for_small_purchase_limit(Some(0)), "");
    assert_eq!(OverviewSettings::text_for_small_purchase_limit(Some(2_000_000)), "");
    for whole in [1i64, 99, 500, 25_000] {
        let text = OverviewSettings::text_for_small_purchase_limit(Some(whole));
        assert_eq!(OverviewSettings::small_purchase_limit(Some(&text)), Some(AmountE4::whole(whole)));
    }
}
