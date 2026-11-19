//! Port of CoreKit/Model/SavingsAndPoints.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Points the bank will burn: the day and how many, in the currency of the account that holds
/// them (`PaymentMethod.pointsBurn`). Typed from the bank's own app; the app does not guess when
/// points burn.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PointsBurn {
    pub on: DateOnly,
    /// How many points burn that day; `nil` — the owner did not say, which reads as all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_e4: Option<AmountE4>,
}

impl Default for PointsBurn {
    fn default() -> Self {
        PointsBurn { on: Default::default(), amount_e4: None }
    }
}

string_enum! {
    /// Why a debt pauses its payments.
    pub enum DebtPauseKind {
        /// A credit holiday the bank gave for some months.
        Holiday = "holiday",
        /// The loan was restructured: the payments wait while the new terms start.
        Restructuring = "restructuring",
    }
}

/// A stretch of days with no due on a debt, and why. A due that falls from `from` through `to`
/// is not owed; every later due moves on by as many months as were skipped, so the term is
/// carried over (`DebtDueState.due(_:)`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtPause {
    pub from: DateOnly,
    pub to: DateOnly,
    pub kind: DebtPauseKind,
}

impl Default for DebtPause {
    fn default() -> Self {
        DebtPause { from: Default::default(), to: Default::default(), kind: DebtPauseKind::Holiday }
    }
}

impl DebtPause {
    pub fn contains(&self, day: DateOnly) -> bool {
        day >= self.from && day <= self.to
    }

    pub fn is_valid(&self) -> bool {
        self.to >= self.from
    }
}
