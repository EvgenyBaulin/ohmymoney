//! Port of CoreKit/Model/Anomalies.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// The seven anomaly rules. The raw values are stored in `anomaly_dismissals.rule`,
    /// so they are part of the data and the Windows port must read the same strings.
    pub enum AnomalyRule {
        /// Above the steady threshold of its own category.
        LargeExpense = "largeExpense",
        /// The same amount in the same category within ten minutes.
        PossibleDuplicate = "possibleDuplicate",
        /// A subscription cost more this time than last time.
        SubscriptionPriceRise = "subscriptionPriceRise",
        /// A week of a category well above its usual level.
        CategorySpike = "categorySpike",
        /// A week of bad spending well above its usual level.
        BadSpendingRise = "badSpendingRise",
        /// A part paid for somebody else has been waiting too long.
        SlowReimbursement = "slowReimbursement",
        /// An event over its budget, or heading there at its current pace.
        EventOverBudget = "eventOverBudget",
    }
}

string_enum! {
    /// How eager the rules are. One setting for all of them; what each level means in numbers
    /// belongs to the rules themselves.
    pub enum AnomalySensitivity {
        /// Only what is plainly out of place.
        Low = "low",
        Normal = "normal",
        /// Everything that looks unusual, at the price of more to read.
        High = "high",
    }
}

/// «Это нормально»: one anomaly the owner has waved away (`anomaly_dismissals`).
///
/// Four of the seven rules are not about one operation but about a category and a week, a
/// person, an event or a subscription, so what is hidden is `rule` **and** `subject` — the
/// rest of the anomaly's identity. `transactionId` is kept where there is
/// one so that deleting the operation takes the dismissal with it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnomalyDismissal {
    pub id: Uuid,
    pub rule: AnomalyRule,
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_id: Option<Uuid>,
    pub at: Instant,
}

impl Default for AnomalyDismissal {
    fn default() -> Self {
        AnomalyDismissal {
            id: Uuid::new_v4(),
            rule: Default::default(),
            subject: Default::default(),
            transaction_id: None,
            at: Default::default(),
        }
    }
}

impl AnomalyRule {
    /// The first five look at my own spending only: a system category and a part paid for
    /// somebody else are out. The last two are about those very things.
    pub fn is_about_my_own_spending(self) -> bool {
        !matches!(self, Self::SlowReimbursement | Self::EventOverBudget)
    }
}

impl AnomalySensitivity {
    pub const STANDARD: AnomalySensitivity = AnomalySensitivity::Normal;
}

impl AnomalyDismissal {
    /// What identifies the anomaly this hides, and what `Anomaly.id` gives.
    pub fn key(&self) -> String {
        format!("{}:{}", self.rule.raw_value(), self.subject)
    }
}
