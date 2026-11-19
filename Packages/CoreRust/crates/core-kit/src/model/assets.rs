//! Port of CoreKit/Model/Assets.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// What kind of thing an asset is; the raw value is what `assets.kind` keeps.
    pub enum AssetKind {
        Vehicle = "vehicle",
        Realty = "realty",
        Equipment = "equipment",
        Investment = "investment",
        Other = "other",
    }
}

/// A thing the owner values by hand — a car, equipment, a brokerage account, a flat. It holds
/// no money of its own: its worth is the last valuation on or before a day.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub id: Uuid,
    pub name: String,
    pub kind: AssetKind,
    /// The currency its valuations are in.
    pub currency: CurrencyCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Sold or written off on this day: counted through the day before, then gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposed_on: Option<DateOnly>,
    /// The place the owner dragged it to; 0 everywhere means alphabetical.
    pub sort: i64,
    /// The day it was bought, often before the books began; `nil` — not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchased_on: Option<DateOnly>,
    /// What it cost then, in `currency` — the currency of its valuations; `nil` — not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchase_price_e4: Option<AmountE4>,
}

impl Default for Asset {
    fn default() -> Self {
        Asset {
            id: Uuid::new_v4(),
            name: Default::default(),
            kind: AssetKind::Other,
            currency: CurrencyCode::rub(),
            note: None,
            disposed_on: None,
            sort: 0,
            purchased_on: None,
            purchase_price_e4: None,
        }
    }
}

/// When and for how much an asset was bought: the first point of its worth, which may lie before
/// the books began. The price is in the currency of the asset, the one its valuations are in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetPurchase {
    pub day: DateOnly,
    /// Never below zero.
    pub price_e4: AmountE4,
    pub currency: CurrencyCode,
}

impl Default for AssetPurchase {
    fn default() -> Self {
        AssetPurchase { day: Default::default(), price_e4: Default::default(), currency: Default::default() }
    }
}

/// What an asset was worth on a day, in its currency. One valuation per asset and day.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetValuation {
    pub id: Uuid,
    pub asset_id: Uuid,
    pub day: DateOnly,
    /// Never below zero.
    pub value_e4: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Default for AssetValuation {
    fn default() -> Self {
        AssetValuation {
            id: Uuid::new_v4(),
            asset_id: Default::default(),
            day: Default::default(),
            value_e4: Default::default(),
            note: None,
        }
    }
}

impl Asset {
    /// «Куплено: дата и цена» when both are said and the price is not below zero.
    pub fn purchase(&self) -> Option<AssetPurchase> {
        let day = self.purchased_on?;
        let price = self.purchase_price_e4.filter(|p| !p.is_negative())?;
        Some(AssetPurchase { day, price_e4: price, currency: self.currency.clone() })
    }

    /// Whether the asset is gone by `day`: sold or written off on it or before.
    pub fn is_disposed(&self, day: DateOnly) -> bool {
        self.disposed_on.is_some_and(|disposed| disposed <= day)
    }
}
