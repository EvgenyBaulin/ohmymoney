//! Port of CoreKit/Model/IncomeSavingsSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// The three baskets a month's money is laid out in: what cannot be stopped, what is chosen,
    /// and what is put aside.
    pub enum BudgetBasket {
        Needs = "needs",
        Wants = "wants",
        Savings = "savings",
    }
}

/// The owner's budget proportions in whole percent: needs / wants / savings, adding up to 100.
/// The usual rule is 50 / 30 / 20.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetProportions {
    pub needs_percent: i64,
    pub wants_percent: i64,
    pub savings_percent: i64,
}

impl Default for BudgetProportions {
    fn default() -> Self {
        BudgetProportions {
            needs_percent: Default::default(),
            wants_percent: Default::default(),
            savings_percent: Default::default(),
        }
    }
}

/// Settings of «Доход и сбережения», kept in the `settings` table under these keys. A key that
/// is not there means its default; they travel inside the database of the archive. (The basket
/// of a category is not here: it is a column of the category, `BudgetBasket.rawValue`.)
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomeSavingsSettings {
    pub proportions: BudgetProportions,
    pub earnings_only: bool,
    pub trend_nudge_enabled: bool,
    /// `YYYY-Qn`; `nil` — never shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend_nudge_shown: Option<String>,
}

impl Default for IncomeSavingsSettings {
    fn default() -> Self {
        IncomeSavingsSettings {
            proportions: BudgetProportions::RULE_503020,
            earnings_only: false,
            trend_nudge_enabled: true,
            trend_nudge_shown: None,
        }
    }
}

impl BudgetProportions {
    pub const RULE_503020: BudgetProportions =
        BudgetProportions { needs_percent: 50, wants_percent: 30, savings_percent: 20 };

    /// Shares of the three baskets that add up to 100; `None` otherwise.
    pub fn new(needs: i64, wants: i64, savings: i64) -> Option<Self> {
        if needs < 0 || wants < 0 || savings < 0 || needs + wants + savings != 100 {
            return None;
        }
        Some(BudgetProportions { needs_percent: needs, wants_percent: wants, savings_percent: savings })
    }

    pub fn percent(&self, basket: BudgetBasket) -> i64 {
        match basket {
            BudgetBasket::Needs => self.needs_percent,
            BudgetBasket::Wants => self.wants_percent,
            BudgetBasket::Savings => self.savings_percent,
        }
    }

    pub fn target_bp(&self, basket: BudgetBasket) -> i64 {
        self.percent(basket) * 100
    }

    pub fn stored_value(&self) -> String {
        format!("{}/{}/{}", self.needs_percent, self.wants_percent, self.savings_percent)
    }

    pub fn from_stored_value(value: &str) -> Option<Self> {
        let parts: Vec<Option<i64>> = value
            .split(|c: char| "/-: ".contains(c))
            .filter(|p| !p.is_empty())
            .map(|p| p.parse::<i64>().ok())
            .collect();
        if parts.len() != 3 {
            return None;
        }
        Self::new(parts[0]?, parts[1]?, parts[2]?)
    }
}

impl IncomeSavingsSettings {
    pub const PROPORTIONS_KEY: &'static str = "incomeSavings.proportions";
    pub const EARNINGS_ONLY_KEY: &'static str = "incomeSavings.earningsOnly";
    pub const TREND_NUDGE_ENABLED_KEY: &'static str = "incomeSavings.trendNudge.enabled";
    pub const TREND_NUDGE_SHOWN_KEY: &'static str = "incomeSavings.trendNudge.shown";
    pub const STORAGE_KEYS: [&'static str; 4] =
        [Self::PROPORTIONS_KEY, Self::EARNINGS_ONLY_KEY, Self::TREND_NUDGE_ENABLED_KEY, Self::TREND_NUDGE_SHOWN_KEY];

    pub fn standard() -> Self {
        Self::default()
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        IncomeSavingsSettings {
            proportions: values
                .get(Self::PROPORTIONS_KEY)
                .and_then(|v| BudgetProportions::from_stored_value(v))
                .unwrap_or(BudgetProportions::RULE_503020),
            earnings_only: values
                .get(Self::EARNINGS_ONLY_KEY)
                .and_then(|v| SettingText::switch_value(v))
                .unwrap_or(false),
            trend_nudge_enabled: values
                .get(Self::TREND_NUDGE_ENABLED_KEY)
                .and_then(|v| SettingText::switch_value(v))
                .unwrap_or(true),
            trend_nudge_shown: values.get(Self::TREND_NUDGE_SHOWN_KEY).and_then(|v| Self::quarter(v)),
        }
    }

    pub fn stored_values(&self) -> BTreeMap<String, Option<String>> {
        BTreeMap::from([
            (
                Self::PROPORTIONS_KEY.to_string(),
                (self.proportions != BudgetProportions::RULE_503020).then(|| self.proportions.stored_value()),
            ),
            (Self::EARNINGS_ONLY_KEY.to_string(), self.earnings_only.then(|| "1".to_string())),
            (Self::TREND_NUDGE_ENABLED_KEY.to_string(), (!self.trend_nudge_enabled).then(|| "0".to_string())),
            (Self::TREND_NUDGE_SHOWN_KEY.to_string(), self.trend_nudge_shown.clone()),
        ])
    }

    /// `YYYY-Qn` exactly.
    pub fn quarter(value: &str) -> Option<String> {
        let trimmed = text::trimmed_spaces(value);
        let parts: Vec<&str> = trimmed.split('-').collect();
        if parts.len() != 2
            || text::count(parts[0]) != 4
            || parts[0].parse::<i64>().is_err()
            || text::count(parts[1]) != 2
        {
            return None;
        }
        let number = parts[1].strip_prefix('Q')?.parse::<i64>().ok()?;
        (1..=4).contains(&number).then(|| trimmed.to_string())
    }
}
