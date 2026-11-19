//! Port of CoreKit/Model/CapitalSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Settings of the capital and the safety cushion, kept in the `settings` table under these
/// keys. A key that is not there means its default, so nothing is ever inserted for them up
/// front; they travel inside the database of the archive.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapitalSettings {
    /// `nil`: no cushion goal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_months: Option<i64>,
    /// `nil`: no month to be complete by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_month: Option<MonthKey>,
    pub out_of_free_money: bool,
    pub history_months: i64,
    /// `nil`: the owner has not said what was on the accounts before the books began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub past_cash: Option<PastCash>,
}

impl Default for CapitalSettings {
    fn default() -> Self {
        CapitalSettings {
            target_months: None,
            target_month: None,
            out_of_free_money: true,
            history_months: CapitalSettings::DEFAULT_HISTORY_MONTHS,
            past_cash: None,
        }
    }
}

/// What the owner said was on all his accounts, together, on one day before the books began —
/// a rough sum in rubles that only the chart of the capital reads. It is never a balance.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PastCash {
    pub day: DateOnly,
    /// Never below zero.
    pub amount_e4: AmountE4,
}

impl Default for PastCash {
    fn default() -> Self {
        PastCash { day: Default::default(), amount_e4: Default::default() }
    }
}

impl CapitalSettings {
    pub const TARGET_MONTHS_KEY: &'static str = "cushion.targetMonths";
    pub const TARGET_MONTH_KEY: &'static str = "cushion.targetMonth";
    pub const OUT_OF_FREE_MONEY_KEY: &'static str = "cushion.outOfFreeMoney";
    pub const HISTORY_MONTHS_KEY: &'static str = "cushion.historyMonths";
    pub const PAST_CASH_KEY: &'static str = "capital.pastCash";
    pub const PAST_CASH_DAY_KEY: &'static str = "capital.pastCash.on";
    pub const STORAGE_KEYS: [&'static str; 6] = [
        Self::TARGET_MONTHS_KEY,
        Self::TARGET_MONTH_KEY,
        Self::OUT_OF_FREE_MONEY_KEY,
        Self::HISTORY_MONTHS_KEY,
        Self::PAST_CASH_KEY,
        Self::PAST_CASH_DAY_KEY,
    ];
    pub const TARGET_MONTHS_RANGE: std::ops::RangeInclusive<i64> = 1..=24;
    pub const HISTORY_MONTHS_RANGE: std::ops::RangeInclusive<i64> = 3..=12;
    pub const DEFAULT_HISTORY_MONTHS: i64 = 6;

    pub fn standard() -> Self {
        Self::default()
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        CapitalSettings {
            target_months: values
                .get(Self::TARGET_MONTHS_KEY)
                .and_then(|v| SettingText::number(v))
                .filter(|n| Self::TARGET_MONTHS_RANGE.contains(n)),
            target_month: values.get(Self::TARGET_MONTH_KEY).and_then(|v| SettingText::month(v)),
            out_of_free_money: values
                .get(Self::OUT_OF_FREE_MONEY_KEY)
                .and_then(|v| SettingText::switch_value(v))
                .unwrap_or(true),
            history_months: values
                .get(Self::HISTORY_MONTHS_KEY)
                .and_then(|v| SettingText::number(v))
                .filter(|n| Self::HISTORY_MONTHS_RANGE.contains(n))
                .unwrap_or(Self::DEFAULT_HISTORY_MONTHS),
            past_cash: PastCash::from_texts(
                values.get(Self::PAST_CASH_DAY_KEY).map(String::as_str),
                values.get(Self::PAST_CASH_KEY).map(String::as_str),
            ),
        }
    }

    pub fn stored_values(&self) -> BTreeMap<String, Option<String>> {
        BTreeMap::from([
            (Self::TARGET_MONTHS_KEY.to_string(), self.target_months.map(|n| n.to_string())),
            (Self::TARGET_MONTH_KEY.to_string(), self.target_month.map(|m| m.iso())),
            (Self::OUT_OF_FREE_MONEY_KEY.to_string(), Some(if self.out_of_free_money { "1" } else { "0" }.to_string())),
            (Self::HISTORY_MONTHS_KEY.to_string(), Some(self.history_months.to_string())),
            (Self::PAST_CASH_KEY.to_string(), self.past_cash.as_ref().map(|c| SettingText::text(c.amount_e4))),
            (Self::PAST_CASH_DAY_KEY.to_string(), self.past_cash.as_ref().map(|c| c.day.iso())),
        ])
    }
}

impl PastCash {
    pub fn from_texts(day_text: Option<&str>, amount_text: Option<&str>) -> Option<Self> {
        let day = DateOnly::from_iso(text::trimmed_spaces(day_text?))?;
        let decimal = decimal_math::parse(text::trimmed_spaces(amount_text?))?;
        let amount = AmountE4::from_decimal(decimal).ok().filter(|a| !a.is_negative())?;
        Some(PastCash { day, amount_e4: amount })
    }
}
