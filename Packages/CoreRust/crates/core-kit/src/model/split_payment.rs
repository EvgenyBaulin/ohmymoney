//! Port of CoreKit/Model/SplitPayment.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A payment copied from an instalment service, including any commission.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitPayment {
    pub id: Uuid,
    pub day: DateOnly,
    pub amount_e4: AmountE4,
}

impl Default for SplitPayment {
    fn default() -> Self {
        SplitPayment { id: Uuid::new_v4(), day: Default::default(), amount_e4: Default::default() }
    }
}

/// The bank's minimum and deadline for one statement, in the account's main currency
/// (`credit_statements`); one per account and statement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditStatementOverride {
    pub id: Uuid,
    pub account_id: Uuid,
    pub closes_on: DateOnly,
    pub minimum_e4: AmountE4,
    pub due: DateOnly,
}

impl Default for CreditStatementOverride {
    fn default() -> Self {
        CreditStatementOverride {
            id: Uuid::new_v4(),
            account_id: Default::default(),
            closes_on: Default::default(),
            minimum_e4: Default::default(),
            due: Default::default(),
        }
    }
}
