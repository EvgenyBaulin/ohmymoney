//! Port of CoreKit/Model/AccountSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Settings of the accounts, kept in the `settings` table under these keys. A key that is not
/// there means its default, so nothing is ever inserted for them up front.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSettings {
    pub default_currency: CurrencyCode,
    /// `nil`: the setup of the accounts is still due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<Setup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_fee_category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interest_category_id: Option<Uuid>,
}

impl Default for AccountSettings {
    fn default() -> Self {
        AccountSettings {
            default_currency: CurrencyCode::rub(),
            setup: None,
            transfer_fee_category_id: None,
            interest_category_id: None,
        }
    }
}

string_enum! {
    pub enum Setup {
        /// The owner put the setup off; a main account exists anyway.
        Later = "later",
        Done = "done",
    }
}

impl AccountSettings {
    pub const DEFAULT_CURRENCY_KEY: &'static str = "currencies.default";
    pub const SETUP_KEY: &'static str = "accounts.setup";
    pub const TRANSFER_FEE_CATEGORY_KEY: &'static str = "transfers.feeCategory";
    pub const INTEREST_CATEGORY_KEY: &'static str = "accounts.interestCategory";

    pub const STORAGE_KEYS: [&'static str; 4] =
        [Self::DEFAULT_CURRENCY_KEY, Self::SETUP_KEY, Self::TRANSFER_FEE_CATEGORY_KEY, Self::INTEREST_CATEGORY_KEY];

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        let uuid = |key: &str| values.get(key).and_then(|v| Uuid::parse(text::trimmed_spaces(v)));
        AccountSettings {
            default_currency: values
                .get(Self::DEFAULT_CURRENCY_KEY)
                .and_then(|v| Self::currency(v))
                .unwrap_or_else(CurrencyCode::rub),
            setup: values.get(Self::SETUP_KEY).and_then(|v| Setup::from_raw_value(text::trimmed_spaces(v))),
            transfer_fee_category_id: uuid(Self::TRANSFER_FEE_CATEGORY_KEY),
            interest_category_id: uuid(Self::INTEREST_CATEGORY_KEY),
        }
    }

    /// Three Latin letters, either case, around spaces: a currency code.
    pub fn currency(text: &str) -> Option<CurrencyCode> {
        let trimmed = text::trimmed_spaces(text);
        if text::count(trimmed) != 3 || !trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        Some(CurrencyCode::new(trimmed))
    }
}
