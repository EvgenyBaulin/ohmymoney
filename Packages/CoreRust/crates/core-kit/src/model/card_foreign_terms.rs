//! Port of CoreKit/Model/CardForeignTerms.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// What a card costs abroad, as the owner typed it from the bank's tariff (`cards.fx_fee_e4`,
/// `atm_fee_percent_e4`, `atm_fee_fixed_*`). Nothing is read from past charges: a field the owner
/// did not type stays `nil`, and a card with none typed is left out of the comparison abroad.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardForeignTerms {
    /// The fee of the bank for converting a purchase into the currency of the account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion_fee: Option<CashbackPercent>,
    /// The percent a cash withdrawal abroad costs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atm_fee_percent: Option<CashbackPercent>,
    /// The fixed part of a cash withdrawal, in its own currency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atm_fee_fixed: Option<Money>,
}

impl Default for CardForeignTerms {
    fn default() -> Self {
        CardForeignTerms { conversion_fee: None, atm_fee_percent: None, atm_fee_fixed: None }
    }
}

impl CardForeignTerms {
    pub fn is_empty(&self) -> bool {
        self.conversion_fee.is_none() && self.atm_fee_percent.is_none() && self.atm_fee_fixed.is_none()
    }
}
