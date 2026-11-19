//! Port of CoreKit/Model/CustomCurrency.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A currency outside the Bank of Russia list (`custom_currencies`): three capital Latin letters
/// that are not an ISO 4217 code. Its rates are typed by hand and live in `rates` with the source
/// `manual`, one per day.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomCurrency {
    pub code: CurrencyCode,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// Digits after the point, 0…4.
    pub fraction_digits: i64,
    pub archived: bool,
    pub sort: i64,
    /// Where its rate comes from; `nil` reads as `manual`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_source: Option<CustomRateSource>,
    /// The id the network source knows the coin by; `nil` for a currency typed by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coin_id: Option<String>,
}

impl Default for CustomCurrency {
    fn default() -> Self {
        CustomCurrency {
            code: Default::default(),
            name: Default::default(),
            symbol: None,
            fraction_digits: 2,
            archived: false,
            sort: 0,
            rate_source: None,
            coin_id: None,
        }
    }
}

string_enum! {
    /// Where the rate of an own currency comes from (`custom_currencies.rate_source`).
    pub enum CustomRateSource {
        Manual = "manual",
        Coingecko = "coingecko",
    }
}

impl CustomCurrency {
    pub fn id(&self) -> &CurrencyCode {
        &self.code
    }

    /// The digits after the point a currency may have.
    pub const FRACTION_DIGITS_RANGE: std::ops::RangeInclusive<i64> = 0..=4;
}
