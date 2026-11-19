//! Port of CoreKit/Model/CreditCardTerms.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// How the grace period of a credit card runs: from a statement day with days to pay after it,
/// or a number of days from each purchase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CreditGrace {
    Statement { day: i64, pay_days: i64 },
    FromPurchase { days: i64 },
}

impl CreditGrace {
    pub fn stored_kind(&self) -> &'static str {
        match self {
            Self::Statement { .. } => "statement",
            Self::FromPurchase { .. } => "purchase",
        }
    }
}

/// The terms of a credit card, in the main currency of the account (`payment_methods.credit_*`).
/// The limit makes an account a credit card; every other term goes with it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditCardTerms {
    pub limit_e4: AmountE4,
    pub grace: CreditGrace,
    /// % a year on purchases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purchase_rate: Option<Decimal>,
    /// % a year on cash and transfers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_rate: Option<Decimal>,
    /// The minimum payment, % of the debt…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_percent: Option<Decimal>,
    /// …and not below this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_floor_e4: Option<AmountE4>,
    /// The fee for cash and transfers: a percent…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_fee_percent: Option<Decimal>,
    /// …and a fixed sum on top.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cash_fee_fixed_e4: Option<AmountE4>,
    /// Cash and transfers have no grace period: interest from the first day.
    pub cash_without_grace: bool,
}

impl Default for CreditCardTerms {
    fn default() -> Self {
        CreditCardTerms {
            limit_e4: Default::default(),
            grace: CreditGrace::Statement { day: 1, pay_days: 25 },
            purchase_rate: None,
            cash_rate: None,
            min_percent: None,
            min_floor_e4: None,
            cash_fee_percent: None,
            cash_fee_fixed_e4: None,
            cash_without_grace: false,
        }
    }
}
