//! Port of CoreKit/Model/BankConditions.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// What a bank asks and gives for one product (`bank_conditions`): one row for an account, or
/// for one card of it (`cardId` set). Amounts are in `currency`. A `nil` amount is a condition
/// the owner did not state; it is never read as zero.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankConditions {
    pub id: Uuid,
    pub account_id: Uuid,
    /// The card the row is about; `nil`: the account itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<Uuid>,
    pub currency: CurrencyCode,
    /// Cash taken out free of a fee in a month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_cash_e4: Option<AmountE4>,
    /// Transfers through the fast payment system free of a fee in a month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_sbp_e4: Option<AmountE4>,
    /// Transfers to other banks free of a fee in a month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_interbank_e4: Option<AmountE4>,
    /// Monthly spending that makes the service free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_free_spend_e4: Option<AmountE4>,
    /// Balance that makes the service free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_free_balance_e4: Option<AmountE4>,
    /// The balance the product asks to keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_balance_e4: Option<AmountE4>,
    /// What the bank takes in a month for an account with no card tied to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_card_fee_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Default for BankConditions {
    fn default() -> Self {
        BankConditions {
            id: Uuid::new_v4(),
            account_id: Default::default(),
            card_id: None,
            currency: CurrencyCode::rub(),
            free_cash_e4: None,
            free_sbp_e4: None,
            free_interbank_e4: None,
            service_free_spend_e4: None,
            service_free_balance_e4: None,
            min_balance_e4: None,
            no_card_fee_e4: None,
            note: None,
        }
    }
}

/// A deposit the owner typed in (`deposit_offers`): the built-in showcase is data of the app,
/// these are the owner's own.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DepositOffer {
    pub id: Uuid,
    pub bank_name: String,
    /// Yearly rate in percent, kept exactly (`15.5` is 15.5 %).
    pub rate_percent: Decimal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term_months: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_amount_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_amount_e4: Option<AmountE4>,
    pub new_client_only: bool,
    pub needs_subscription: bool,
    pub topup: bool,
    /// The day the rate was true.
    pub rate_on: DateOnly,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub archived: bool,
}

impl Default for DepositOffer {
    fn default() -> Self {
        DepositOffer {
            id: Uuid::new_v4(),
            bank_name: Default::default(),
            rate_percent: Default::default(),
            term_months: None,
            min_amount_e4: None,
            max_amount_e4: None,
            new_client_only: false,
            needs_subscription: false,
            topup: false,
            rate_on: Default::default(),
            note: None,
            archived: false,
        }
    }
}

impl BankConditions {
    /// Nothing stated at all.
    pub fn is_empty(&self) -> bool {
        self.free_cash_e4.is_none()
            && self.free_sbp_e4.is_none()
            && self.free_interbank_e4.is_none()
            && self.service_free_spend_e4.is_none()
            && self.service_free_balance_e4.is_none()
            && self.min_balance_e4.is_none()
            && self.no_card_fee_e4.is_none()
            && text::trimmed(self.note.as_deref().unwrap_or("")).is_empty()
    }
}
