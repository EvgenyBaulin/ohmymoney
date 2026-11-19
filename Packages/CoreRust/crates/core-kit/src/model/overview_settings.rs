//! Port of CoreKit/Model/OverviewSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The settings of Overview kept as text.
pub struct OverviewSettings;

impl OverviewSettings {
    pub const SMALL_PURCHASE_LIMIT_KEY: &'static str = "overview.smallPurchaseLimit";
    pub const MAXIMUM_SMALL_PURCHASE_LIMIT: i64 = 1_000_000;
    pub const SUGGESTED_SMALL_PURCHASE_LIMIT: i64 = 500;

    pub fn small_purchase_limit(stored: Option<&str>) -> Option<AmountE4> {
        let whole = text::trimmed_spaces(stored?).parse::<i64>().ok()?;
        (whole > 0 && whole <= Self::MAXIMUM_SMALL_PURCHASE_LIMIT).then(|| AmountE4::whole(whole))
    }

    pub fn text_for_small_purchase_limit(whole: Option<i64>) -> String {
        match whole {
            Some(whole) if whole > 0 && whole <= Self::MAXIMUM_SMALL_PURCHASE_LIMIT => whole.to_string(),
            _ => String::new(),
        }
    }
}
