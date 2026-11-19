//! Port of CoreKit/Model/DebtTerms19.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Dues every `everyDays` days from `firstDue` — an instalment plan paid every two weeks —
/// instead of on a day of every month.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtSteps {
    pub every_days: i64,
    pub first_due: DateOnly,
}

impl Default for DebtSteps {
    fn default() -> Self {
        DebtSteps { every_days: Default::default(), first_due: Default::default() }
    }
}

/// An early repayment the owner plans: the day and the sum. Not money — only a reminder to file
/// the application, and a step of the payoff ladder.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedPrepay {
    pub day: DateOnly,
    pub amount_e4: AmountE4,
}

impl Default for PlannedPrepay {
    fn default() -> Self {
        PlannedPrepay { day: Default::default(), amount_e4: Default::default() }
    }
}

string_enum! {
    /// What the owner chose for a payment above its due: a shorter term or a smaller payment — an
    /// early repayment, whose money above the due lowers the debt alone —, or the next dues paid
    /// ahead (`forward`), whose money is kept toward them as every payment before 1.9 was.
    pub enum PrepayChoice {
        Term = "term",
        Payment = "payment",
        Forward = "forward",
    }
}

/// What a due asks for, typed from the bank's app: from due `fromIndex` (0 the first) on, until
/// the next step of either kind (`debt_instalments`). `dueOn` is the day of that due when the
/// instalment service named it; `nil` leaves the day to the debt's own schedule.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtInstalmentStep {
    pub id: Uuid,
    pub debt_id: Uuid,
    pub from_index: i64,
    pub amount_e4: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_on: Option<DateOnly>,
}

impl Default for DebtInstalmentStep {
    fn default() -> Self {
        DebtInstalmentStep {
            id: Uuid::new_v4(),
            debt_id: Default::default(),
            from_index: Default::default(),
            amount_e4: Default::default(),
            due_on: None,
        }
    }
}

string_enum! {
    /// What else a loan costs besides its interest.
    pub enum DebtCostKind {
        Fee = "fee",
        Insurance = "insurance",
        Other = "other",
    }
}

string_enum! {
    /// How often a cost of a loan is paid, from its day.
    pub enum DebtCostEvery {
        Once = "once",
        Monthly = "monthly",
        Yearly = "yearly",
    }
}

/// A cost of a loan (`debt_costs`): a fee for issuing it, insurance, anything else.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtCost {
    pub id: Uuid,
    pub debt_id: Uuid,
    pub kind: DebtCostKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub amount_e4: AmountE4,
    pub every: DebtCostEvery,
    pub day: DateOnly,
    /// Held back from the money the bank gave; only a cost paid once is.
    pub in_loan: bool,
    /// The expense written for a cost paid once; `nil` — none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_id: Option<Uuid>,
    pub sort: i64,
}

impl Default for DebtCost {
    fn default() -> Self {
        DebtCost {
            id: Uuid::new_v4(),
            debt_id: Default::default(),
            kind: DebtCostKind::Other,
            name: None,
            amount_e4: Default::default(),
            every: DebtCostEvery::Once,
            day: Default::default(),
            in_loan: false,
            transaction_id: None,
            sort: 0,
        }
    }
}

impl DebtSteps {
    pub const RANGE: std::ops::RangeInclusive<i64> = 1..=366;
}

impl PrepayChoice {
    pub fn is_early_repayment(self) -> bool {
        self != Self::Forward
    }
}
