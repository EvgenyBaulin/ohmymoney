//! Port of CoreKit/Model/DebtSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Settings of the debts, kept in the `settings` table under these keys. A key that is not
/// there means its default; they travel inside the database of the archive.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ladder_extra_e4: Option<AmountE4>,
    pub ladder_accounts_out: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nudge_template: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_interest_category_id: Option<Uuid>,
}

impl Default for DebtSettings {
    fn default() -> Self {
        DebtSettings {
            ladder_extra_e4: None,
            ladder_accounts_out: Vec::new(),
            nudge_template: None,
            credit_interest_category_id: None,
        }
    }
}

impl DebtSettings {
    pub const LADDER_EXTRA_KEY: &'static str = "debts.ladder.extra";
    pub const LADDER_ACCOUNTS_OUT_KEY: &'static str = "debts.ladder.accountsOut";
    pub const NUDGE_TEMPLATE_KEY: &'static str = "debts.nudgeTemplate";
    pub const CREDIT_INTEREST_CATEGORY_KEY: &'static str = "cards.creditInterestCategory";
    pub const STORAGE_KEYS: [&'static str; 4] = [
        Self::LADDER_EXTRA_KEY,
        Self::LADDER_ACCOUNTS_OUT_KEY,
        Self::NUDGE_TEMPLATE_KEY,
        Self::CREDIT_INTEREST_CATEGORY_KEY,
    ];

    pub fn standard() -> Self {
        Self::default()
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        DebtSettings {
            ladder_extra_e4: values
                .get(Self::LADDER_EXTRA_KEY)
                .and_then(|v| SettingText::amount(v))
                .filter(|a| !a.is_negative()),
            ladder_accounts_out: values
                .get(Self::LADDER_ACCOUNTS_OUT_KEY)
                .map(|v| SettingText::uuids(v))
                .unwrap_or_default(),
            nudge_template: values.get(Self::NUDGE_TEMPLATE_KEY).filter(|v| !text::trimmed(v).is_empty()).cloned(),
            credit_interest_category_id: values
                .get(Self::CREDIT_INTEREST_CATEGORY_KEY)
                .and_then(|v| SettingText::uuid(v)),
        }
    }

    pub fn stored_values(&self) -> BTreeMap<String, Option<String>> {
        BTreeMap::from([
            (Self::LADDER_EXTRA_KEY.to_string(), self.ladder_extra_e4.map(SettingText::text)),
            (
                Self::LADDER_ACCOUNTS_OUT_KEY.to_string(),
                if self.ladder_accounts_out.is_empty() {
                    None
                } else {
                    Some(self.ladder_accounts_out.iter().map(|id| id.uuid_string()).collect::<Vec<_>>().join(","))
                },
            ),
            (Self::NUDGE_TEMPLATE_KEY.to_string(), self.nudge_template.clone()),
            (
                Self::CREDIT_INTEREST_CATEGORY_KEY.to_string(),
                self.credit_interest_category_id.map(|id| id.uuid_string()),
            ),
        ])
    }
}
