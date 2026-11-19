//! Port of CoreKit/Model/AllocationSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Where the rest of a month goes: the cushion, or a goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MonthRestTarget {
    Cushion,
    Goal(Uuid),
}

impl MonthRestTarget {
    pub fn stored_value(&self) -> String {
        match self {
            Self::Cushion => "cushion".to_string(),
            Self::Goal(id) => format!("goal:{}", id.uuid_string()),
        }
    }

    pub fn from_stored_value(text: &str) -> Option<Self> {
        let value = text::trimmed_spaces(text);
        if value == "cushion" {
            return Some(Self::Cushion);
        }
        value.strip_prefix("goal:").and_then(Uuid::parse).map(Self::Goal)
    }
}

/// Settings of the allocation of income, kept in the `settings` table under these keys. A key
/// that is not there means its default; they travel inside the database of the archive.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earnings_category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cushion_account_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month_rest_target: Option<MonthRestTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month_rest_done: Option<MonthKey>,
    pub declined: Vec<Uuid>,
}

impl Default for AllocationSettings {
    fn default() -> Self {
        AllocationSettings {
            earnings_category_id: None,
            cushion_account_id: None,
            month_rest_target: None,
            month_rest_done: None,
            declined: Vec::new(),
        }
    }
}

impl AllocationSettings {
    pub const EARNINGS_CATEGORY_KEY: &'static str = "allocation.earningsCategory";
    pub const CUSHION_ACCOUNT_KEY: &'static str = "allocation.cushionAccount";
    pub const MONTH_REST_TARGET_KEY: &'static str = "allocation.monthRestTarget";
    pub const MONTH_REST_DONE_KEY: &'static str = "allocation.monthRestDone";
    pub const DECLINED_KEY: &'static str = "allocation.declined";

    pub const STORAGE_KEYS: [&'static str; 5] = [
        Self::EARNINGS_CATEGORY_KEY,
        Self::CUSHION_ACCOUNT_KEY,
        Self::MONTH_REST_TARGET_KEY,
        Self::MONTH_REST_DONE_KEY,
        Self::DECLINED_KEY,
    ];

    pub fn standard() -> Self {
        Self::default()
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        AllocationSettings {
            earnings_category_id: values.get(Self::EARNINGS_CATEGORY_KEY).and_then(|v| SettingText::uuid(v)),
            cushion_account_id: values.get(Self::CUSHION_ACCOUNT_KEY).and_then(|v| SettingText::uuid(v)),
            month_rest_target: values
                .get(Self::MONTH_REST_TARGET_KEY)
                .and_then(|v| MonthRestTarget::from_stored_value(v)),
            month_rest_done: values.get(Self::MONTH_REST_DONE_KEY).and_then(|v| SettingText::month(v)),
            declined: values.get(Self::DECLINED_KEY).map(|v| SettingText::uuids(v)).unwrap_or_default(),
        }
    }

    pub fn stored_values(&self) -> BTreeMap<String, Option<String>> {
        BTreeMap::from([
            (Self::EARNINGS_CATEGORY_KEY.to_string(), self.earnings_category_id.map(|id| id.uuid_string())),
            (Self::CUSHION_ACCOUNT_KEY.to_string(), self.cushion_account_id.map(|id| id.uuid_string())),
            (Self::MONTH_REST_TARGET_KEY.to_string(), self.month_rest_target.map(|t| t.stored_value())),
            (Self::MONTH_REST_DONE_KEY.to_string(), self.month_rest_done.map(|m| m.iso())),
            (
                Self::DECLINED_KEY.to_string(),
                if self.declined.is_empty() {
                    None
                } else {
                    Some(self.declined.iter().map(|id| id.uuid_string()).collect::<Vec<_>>().join(","))
                },
            ),
        ])
    }
}
