//! Port of CoreKit/Model/SelfEmploymentSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The tax an income in a category owes: a percent, and whether it is the tax on professional
/// income (НПД) with its deduction, its 100-ruble rule and its due day.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomeTax {
    pub rate: Decimal,
    pub npd: bool,
}

impl Default for IncomeTax {
    fn default() -> Self {
        IncomeTax { rate: Default::default(), npd: false }
    }
}

/// What the law says of the tax on professional income, as the app knows it; the owner may
/// correct any value in the settings (`SelfEmploymentSettings.overrides`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NPDReference {
    /// % on income from individuals.
    pub individuals_rate: Decimal,
    /// % on income from organisations.
    pub organizations_rate: Decimal,
    /// The deduction a self-employed person has, all of it.
    pub deduction_total_e4: AmountE4,
    /// Percentage points the deduction takes off the rate on individuals (4 → 3).
    pub individuals_cut: Decimal,
    /// …and on organisations (6 → 4).
    pub organizations_cut: Decimal,
    /// The income of a year above which the tax no longer applies.
    pub year_limit_e4: AmountE4,
    /// The day of the next month the tax of a month is due.
    pub due_day: i64,
    /// A tax below this is not due yet: it goes on to the next month.
    pub minimum_tax_e4: AmountE4,
    /// Days before the due day the reminder starts.
    pub remind_days_before: i64,
}

impl Default for NPDReference {
    fn default() -> Self {
        NPDReference {
            individuals_rate: Decimal::from(4),
            organizations_rate: Decimal::from(6),
            deduction_total_e4: AmountE4::whole(10_000),
            individuals_cut: Decimal::from(1),
            organizations_cut: Decimal::from(2),
            year_limit_e4: AmountE4::whole(2_400_000),
            due_day: 28,
            minimum_tax_e4: AmountE4::whole(100),
            remind_days_before: 3,
        }
    }
}

/// The values of `NPDReference` the owner corrected; `nil` — as the law says.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NPDOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub individuals_rate: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organizations_rate: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deduction_total_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year_limit_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_tax_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind_days_before: Option<i64>,
}

impl Default for NPDOverrides {
    fn default() -> Self {
        NPDOverrides {
            individuals_rate: None,
            organizations_rate: None,
            deduction_total_e4: None,
            year_limit_e4: None,
            due_day: None,
            minimum_tax_e4: None,
            remind_days_before: None,
        }
    }
}

/// Settings of self-employment, kept in the `settings` table under these keys. A key that is
/// not there means its default, so nothing is ever inserted for them up front; they travel
/// inside the database of the archive.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfEmploymentSettings {
    pub enabled: bool,
    pub offered: bool,
    /// `nil`: the owner has not said — no deduction is counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deduction_left_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deduction_left_on: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_account_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_category_id: Option<Uuid>,
    /// Only the values of the law the owner corrected.
    pub overrides: NPDOverrides,
}

impl Default for SelfEmploymentSettings {
    fn default() -> Self {
        SelfEmploymentSettings {
            enabled: false,
            offered: false,
            deduction_left_e4: None,
            deduction_left_on: None,
            tax_account_id: None,
            tax_category_id: None,
            return_category_id: None,
            overrides: NPDOverrides::default(),
        }
    }
}

/// How a value of the settings table is read and written: trimmed text, the forms the table keeps.
pub struct SettingText;

impl SettingText {
    pub fn trimmed(value: &str) -> &str {
        text::trimmed_spaces(value)
    }

    pub fn number(value: &str) -> Option<i64> {
        Self::trimmed(value).parse::<i64>().ok()
    }

    pub fn switch_value(value: &str) -> Option<bool> {
        match text::lowercased(Self::trimmed(value)).as_str() {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        }
    }

    pub fn uuid(value: &str) -> Option<Uuid> {
        Uuid::parse(Self::trimmed(value))
    }

    pub fn uuids(value: &str) -> Vec<Uuid> {
        value.split(',').filter(|p| !p.is_empty()).filter_map(|p| Uuid::parse(Self::trimmed(p))).collect()
    }

    pub fn day(value: &str) -> Option<DateOnly> {
        let day = DateOnly::from_iso(Self::trimmed(value))?;
        (day.day <= civil::days_in_month(day.year, day.month)).then_some(day)
    }

    pub fn month(value: &str) -> Option<MonthKey> {
        let value = Self::trimmed(value);
        let parts: Vec<&str> = value.split('-').collect();
        if parts.len() != 2 || text::count(parts[0]) != 4 || text::count(parts[1]) != 2 {
            return None;
        }
        MonthKey::from_iso(value)
    }

    pub fn amount(value: &str) -> Option<AmountE4> {
        AmountE4::from_decimal(decimal_math::foundation_decimal(Self::trimmed(value))?).ok()
    }

    pub fn percent(value: &str) -> Option<Decimal> {
        let value = decimal_math::foundation_decimal(Self::trimmed(value))?;
        (value >= Decimal::ZERO && value <= Decimal::ONE_HUNDRED).then_some(value)
    }

    /// An amount as the table keeps it: every digit, a point, no grouping.
    pub fn text(amount: AmountE4) -> String {
        decimal_math::plain_description(amount.decimal())
    }
}

impl IncomeTax {
    pub fn new(rate: Decimal, npd: bool) -> Self {
        IncomeTax { rate, npd }
    }
}

impl NPDReference {
    /// The figures of the law, as the owner has not changed them.
    pub fn law() -> Self {
        Self::default()
    }
}

impl NPDOverrides {
    pub fn none() -> Self {
        Self::default()
    }

    /// The law with the owner's figures put over it.
    pub fn applied(&self, law: &NPDReference) -> NPDReference {
        let mut reference = law.clone();
        if let Some(value) = self.individuals_rate {
            reference.individuals_rate = value;
        }
        if let Some(value) = self.organizations_rate {
            reference.organizations_rate = value;
        }
        if let Some(value) = self.deduction_total_e4 {
            reference.deduction_total_e4 = value;
        }
        if let Some(value) = self.year_limit_e4 {
            reference.year_limit_e4 = value;
        }
        if let Some(value) = self.due_day {
            reference.due_day = value;
        }
        if let Some(value) = self.minimum_tax_e4 {
            reference.minimum_tax_e4 = value;
        }
        if let Some(value) = self.remind_days_before {
            reference.remind_days_before = value;
        }
        reference
    }
}

impl SelfEmploymentSettings {
    pub const ENABLED_KEY: &'static str = "selfEmployed.enabled";
    pub const OFFERED_KEY: &'static str = "selfEmployed.offered";
    pub const DEDUCTION_LEFT_KEY: &'static str = "selfEmployed.deductionLeft";
    pub const DEDUCTION_LEFT_ON_KEY: &'static str = "selfEmployed.deductionLeftOn";
    pub const TAX_ACCOUNT_KEY: &'static str = "selfEmployed.taxAccount";
    pub const TAX_CATEGORY_KEY: &'static str = "selfEmployed.taxCategory";
    pub const RETURN_CATEGORY_KEY: &'static str = "selfEmployed.returnCategory";
    pub const INDIVIDUALS_RATE_KEY: &'static str = "selfEmployed.rate.individuals";
    pub const ORGANIZATIONS_RATE_KEY: &'static str = "selfEmployed.rate.organizations";
    pub const DEDUCTION_KEY: &'static str = "selfEmployed.deduction";
    pub const YEAR_LIMIT_KEY: &'static str = "selfEmployed.yearLimit";
    pub const DUE_DAY_KEY: &'static str = "selfEmployed.dueDay";
    pub const MINIMUM_TAX_KEY: &'static str = "selfEmployed.minimumTax";
    pub const REMIND_DAYS_KEY: &'static str = "selfEmployed.remindDays";
    pub const STORAGE_KEYS: [&'static str; 14] = [
        Self::ENABLED_KEY,
        Self::OFFERED_KEY,
        Self::DEDUCTION_LEFT_KEY,
        Self::DEDUCTION_LEFT_ON_KEY,
        Self::TAX_ACCOUNT_KEY,
        Self::TAX_CATEGORY_KEY,
        Self::RETURN_CATEGORY_KEY,
        Self::INDIVIDUALS_RATE_KEY,
        Self::ORGANIZATIONS_RATE_KEY,
        Self::DEDUCTION_KEY,
        Self::YEAR_LIMIT_KEY,
        Self::DUE_DAY_KEY,
        Self::MINIMUM_TAX_KEY,
        Self::REMIND_DAYS_KEY,
    ];

    pub fn standard() -> Self {
        Self::default()
    }

    pub fn reference(&self) -> NPDReference {
        self.overrides.applied(&NPDReference::law())
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        let get = |key: &str| values.get(key).map(String::as_str);
        let non_negative = |key: &str| get(key).and_then(SettingText::amount).filter(|a| !a.is_negative());
        SelfEmploymentSettings {
            enabled: get(Self::ENABLED_KEY).and_then(SettingText::switch_value).unwrap_or(false),
            offered: get(Self::OFFERED_KEY).and_then(SettingText::switch_value).unwrap_or(false),
            deduction_left_e4: non_negative(Self::DEDUCTION_LEFT_KEY),
            deduction_left_on: get(Self::DEDUCTION_LEFT_ON_KEY).and_then(SettingText::day),
            tax_account_id: get(Self::TAX_ACCOUNT_KEY).and_then(SettingText::uuid),
            tax_category_id: get(Self::TAX_CATEGORY_KEY).and_then(SettingText::uuid),
            return_category_id: get(Self::RETURN_CATEGORY_KEY).and_then(SettingText::uuid),
            overrides: NPDOverrides {
                individuals_rate: get(Self::INDIVIDUALS_RATE_KEY).and_then(SettingText::percent),
                organizations_rate: get(Self::ORGANIZATIONS_RATE_KEY).and_then(SettingText::percent),
                deduction_total_e4: non_negative(Self::DEDUCTION_KEY),
                year_limit_e4: get(Self::YEAR_LIMIT_KEY).and_then(SettingText::amount).filter(|a| a.raw > 0),
                due_day: get(Self::DUE_DAY_KEY).and_then(SettingText::number).filter(|d| (1..=31).contains(d)),
                minimum_tax_e4: non_negative(Self::MINIMUM_TAX_KEY),
                remind_days_before: get(Self::REMIND_DAYS_KEY)
                    .and_then(SettingText::number)
                    .filter(|d| (0..=31).contains(d)),
            },
        }
    }

    pub fn stored_values(&self) -> BTreeMap<String, Option<String>> {
        let o = &self.overrides;
        BTreeMap::from([
            (Self::ENABLED_KEY.to_string(), self.enabled.then(|| "1".to_string())),
            (Self::OFFERED_KEY.to_string(), self.offered.then(|| "1".to_string())),
            (Self::DEDUCTION_LEFT_KEY.to_string(), self.deduction_left_e4.map(SettingText::text)),
            (Self::DEDUCTION_LEFT_ON_KEY.to_string(), self.deduction_left_on.map(|d| d.iso())),
            (Self::TAX_ACCOUNT_KEY.to_string(), self.tax_account_id.map(|id| id.uuid_string())),
            (Self::TAX_CATEGORY_KEY.to_string(), self.tax_category_id.map(|id| id.uuid_string())),
            (Self::RETURN_CATEGORY_KEY.to_string(), self.return_category_id.map(|id| id.uuid_string())),
            (Self::INDIVIDUALS_RATE_KEY.to_string(), o.individuals_rate.map(decimal_math::plain_description)),
            (Self::ORGANIZATIONS_RATE_KEY.to_string(), o.organizations_rate.map(decimal_math::plain_description)),
            (Self::DEDUCTION_KEY.to_string(), o.deduction_total_e4.map(SettingText::text)),
            (Self::YEAR_LIMIT_KEY.to_string(), o.year_limit_e4.map(SettingText::text)),
            (Self::DUE_DAY_KEY.to_string(), o.due_day.map(|d| d.to_string())),
            (Self::MINIMUM_TAX_KEY.to_string(), o.minimum_tax_e4.map(SettingText::text)),
            (Self::REMIND_DAYS_KEY.to_string(), o.remind_days_before.map(|d| d.to_string())),
        ])
    }
}
