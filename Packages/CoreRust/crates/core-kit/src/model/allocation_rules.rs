//! Port of CoreKit/Model/AllocationRules.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Where a rule of the allocation sends money.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AllocationTarget {
    Goal(Uuid),
    Account(Uuid),
    Cushion(Option<Uuid>),
}

impl Default for AllocationTarget {
    fn default() -> Self {
        AllocationTarget::Cushion(None)
    }
}

impl AllocationTarget {
    pub fn stored_kind(&self) -> &'static str {
        match self {
            Self::Goal(_) => "goal",
            Self::Account(_) => "account",
            Self::Cushion(_) => "cushion",
        }
    }
}

/// How much a rule of the allocation takes: a share of the income, or a fixed sum.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AllocationAmount {
    Percent(Decimal),
    Fixed(AmountE4, CurrencyCode),
}

impl Default for AllocationAmount {
    fn default() -> Self {
        AllocationAmount::Percent(Decimal::ZERO)
    }
}

/// How the owner usually allocates an income (`allocation_rules`): one rule per goal, one for
/// the cushion. Rules only suggest — nothing is written without the owner.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationRule {
    pub id: Uuid,
    pub target: AllocationTarget,
    pub amount: AllocationAmount,
    pub sort: i64,
    pub active: bool,
}

impl Default for AllocationRule {
    fn default() -> Self {
        AllocationRule {
            id: Uuid::new_v4(),
            target: Default::default(),
            amount: Default::default(),
            sort: 0,
            active: true,
        }
    }
}
