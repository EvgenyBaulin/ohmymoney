//! Port of FreeMoneyHorizonTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{FreeMoneyHorizon, PlanningSettings};

#[test]
fn olderEncodedSettingsKeepTheNewDefault() {
    let mut object = serde_json::to_value(PlanningSettings::default()).unwrap();
    object.as_object_mut().unwrap().remove("freeMoneyHorizonChoice");
    let settings: PlanningSettings = serde_json::from_value(object).unwrap();
    assert_eq!(settings.free_money_horizon(), FreeMoneyHorizon::ThirtyDays);
}

#[test]
fn theChoiceSurvivesEncoding() {
    for &horizon in FreeMoneyHorizon::ALL {
        let mut settings = PlanningSettings::default();
        settings.set_free_money_horizon(horizon);
        let text = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<PlanningSettings>(&text).unwrap(), settings);
    }
}
