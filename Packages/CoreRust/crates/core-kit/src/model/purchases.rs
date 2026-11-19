//! Port of CoreKit/Model/Purchases.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// The owner's answer to «would you buy it again» about a purchase made some days ago. A value a
    /// newer build writes reads as no answer.
    pub enum PurchaseRegret {
        /// Does not regret it.
        No = "no",
        /// Regrets it.
        Yes = "yes",
        /// The question was put and the owner did not answer; it is not asked again.
        Skip = "skip",
    }
}

/// A birthday: a month and a day, and the year when the owner knows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Birthday {
    pub month: i64,
    pub day: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
}

impl Default for Birthday {
    fn default() -> Self {
        Birthday { month: Default::default(), day: Default::default(), year: Default::default() }
    }
}

/// «Хочу купить»: something the owner wants and has not bought yet (`wishes`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wish {
    pub id: Uuid,
    pub name: String,
    /// The price now; `nil` when not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_e4: Option<AmountE4>,
    pub currency: CurrencyCode,
    /// 1 (most wanted) upward; 0 is none.
    pub priority: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub created_on: DateOnly,
    /// The operation that bought it. The wish stays in the list, marked as bought.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bought_transaction_id: Option<Uuid>,
    /// The price the owner expected at the moment of the purchase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_e4: Option<AmountE4>,
    /// Left the list without a purchase.
    pub archived: bool,
    pub sort: i64,
    /// The address of the picture the page of the product gave; the picture itself is not kept.
    #[serde(rename = "imageURL", default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
}

impl Default for Wish {
    fn default() -> Self {
        Wish {
            id: Uuid::new_v4(),
            name: Default::default(),
            price_e4: None,
            currency: CurrencyCode::rub(),
            priority: 0,
            url: None,
            note: None,
            created_on: Default::default(),
            bought_transaction_id: None,
            expected_e4: None,
            archived: false,
            sort: 0,
            image_url: None,
        }
    }
}

/// The price of a wish on a day, noted when it changed (`wish_prices`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WishPrice {
    pub id: Uuid,
    pub wish_id: Uuid,
    pub on_date: DateOnly,
    pub price_e4: AmountE4,
}

impl Default for WishPrice {
    fn default() -> Self {
        WishPrice {
            id: Uuid::new_v4(),
            wish_id: Default::default(),
            on_date: Default::default(),
            price_e4: Default::default(),
        }
    }
}

/// A line of the shopping list, the second list next to the wishes (`shopping_items`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShoppingItem {
    pub id: Uuid,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub done: bool,
    pub created_on: DateOnly,
    pub sort: i64,
}

impl Default for ShoppingItem {
    fn default() -> Self {
        ShoppingItem {
            id: Uuid::new_v4(),
            name: Default::default(),
            note: None,
            done: false,
            created_on: Default::default(),
            sort: 0,
        }
    }
}

/// A thing the owner keeps track of that is not an asset of the capital (`owned_items`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedItem {
    pub id: Uuid,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bought_on: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_e4: Option<AmountE4>,
    pub currency: CurrencyCode,
    /// The tag that gathers the operations about the thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sold_on: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sale_transaction_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub archived: bool,
}

impl Default for OwnedItem {
    fn default() -> Self {
        OwnedItem {
            id: Uuid::new_v4(),
            name: Default::default(),
            bought_on: None,
            price_e4: None,
            currency: CurrencyCode::rub(),
            tag_id: None,
            sold_on: None,
            sale_transaction_id: None,
            note: None,
            archived: false,
        }
    }
}

/// The settings of the purchases, kept as keys of the `settings` table. An absent key reads as its
/// default, so a database that never stored one behaves as a new one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseSettings {
    /// A purchase well above the usual waits a night before it is written.
    pub pause_enabled: bool,
    /// How much above the usual, in percent, a purchase is for the pause to be offered.
    pub pause_percent: i64,
    pub regret_enabled: bool,
    /// How many days after a purchase the question about it is put.
    pub regret_ask_after_days: i64,
    /// A fill-up asks for the mileage of the car.
    pub fuel_ask_mileage: bool,
    /// The day the question was turned on: purchases made before it are never asked about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regret_enabled_on: Option<DateOnly>,
}

impl Default for PurchaseSettings {
    fn default() -> Self {
        PurchaseSettings {
            pause_enabled: false,
            pause_percent: PurchaseSettings::DEFAULT_PAUSE_PERCENT,
            regret_enabled: true,
            regret_ask_after_days: PurchaseSettings::DEFAULT_ASK_AFTER_DAYS,
            fuel_ask_mileage: true,
            regret_enabled_on: None,
        }
    }
}

impl PurchaseRegret {
    pub fn from_stored(stored: Option<&str>) -> Option<Self> {
        Self::from_raw_value(stored?)
    }
}

impl Birthday {
    /// A day of the year, the year itself optional; `None` for a month or day out of range.
    pub fn new(month: i64, day: i64, year: Option<i64>) -> Option<Self> {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year.is_some_and(|y| y < 1) {
            return None;
        }
        Some(Birthday { month, day, year })
    }
}

impl Wish {
    pub fn is_bought(&self) -> bool {
        self.bought_transaction_id.is_some()
    }
}

impl OwnedItem {
    pub fn is_sold(&self) -> bool {
        self.sold_on.is_some() || self.sale_transaction_id.is_some()
    }
}

impl PurchaseSettings {
    pub const PAUSE_ENABLED_KEY: &'static str = "purchases.pauseEnabled";
    pub const PAUSE_PERCENT_KEY: &'static str = "purchases.pausePercent";
    pub const REGRET_ENABLED_KEY: &'static str = "regret.enabled";
    pub const REGRET_ASK_AFTER_DAYS_KEY: &'static str = "regret.askAfterDays";
    pub const FUEL_ASK_MILEAGE_KEY: &'static str = "fuel.askMileage";
    pub const REGRET_ENABLED_ON_KEY: &'static str = "regret.enabledOn";
    pub const STORAGE_KEYS: [&'static str; 6] = [
        Self::PAUSE_ENABLED_KEY,
        Self::PAUSE_PERCENT_KEY,
        Self::REGRET_ENABLED_KEY,
        Self::REGRET_ASK_AFTER_DAYS_KEY,
        Self::FUEL_ASK_MILEAGE_KEY,
        Self::REGRET_ENABLED_ON_KEY,
    ];
    pub const DEFAULT_PAUSE_PERCENT: i64 = 20;
    pub const DEFAULT_ASK_AFTER_DAYS: i64 = 1;

    pub fn new(
        pause_enabled: bool,
        pause_percent: i64,
        regret_enabled: bool,
        regret_ask_after_days: i64,
        fuel_ask_mileage: bool,
        regret_enabled_on: Option<DateOnly>,
    ) -> Self {
        PurchaseSettings {
            pause_enabled,
            pause_percent: pause_percent.max(0),
            regret_enabled,
            regret_ask_after_days: regret_ask_after_days.max(0),
            fuel_ask_mileage,
            regret_enabled_on,
        }
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        let flag = |key: &str, fallback: bool| match values.get(key).map(|v| text::trimmed_spaces(v)) {
            Some("1") => true,
            Some("0") => false,
            _ => fallback,
        };
        Self::new(
            flag(Self::PAUSE_ENABLED_KEY, false),
            values
                .get(Self::PAUSE_PERCENT_KEY)
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(Self::DEFAULT_PAUSE_PERCENT),
            flag(Self::REGRET_ENABLED_KEY, true),
            values
                .get(Self::REGRET_ASK_AFTER_DAYS_KEY)
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(Self::DEFAULT_ASK_AFTER_DAYS),
            flag(Self::FUEL_ASK_MILEAGE_KEY, true),
            values.get(Self::REGRET_ENABLED_ON_KEY).and_then(|v| DateOnly::from_iso(text::trimmed_spaces(v))),
        )
    }

    /// The settings with the day the regret question started, when it is on and not stamped.
    pub fn stamping_regret_start(&self, today: DateOnly) -> Option<Self> {
        if !self.regret_enabled || self.regret_enabled_on.is_some() {
            return None;
        }
        let mut copy = self.clone();
        copy.regret_enabled_on = Some(today);
        Some(copy)
    }

    pub fn stored_values(&self) -> BTreeMap<String, String> {
        let bit = |value: bool| if value { "1" } else { "0" }.to_string();
        let mut values = BTreeMap::from([
            (Self::PAUSE_ENABLED_KEY.to_string(), bit(self.pause_enabled)),
            (Self::PAUSE_PERCENT_KEY.to_string(), self.pause_percent.to_string()),
            (Self::REGRET_ENABLED_KEY.to_string(), bit(self.regret_enabled)),
            (Self::REGRET_ASK_AFTER_DAYS_KEY.to_string(), self.regret_ask_after_days.to_string()),
            (Self::FUEL_ASK_MILEAGE_KEY.to_string(), bit(self.fuel_ask_mileage)),
        ]);
        if let Some(day) = self.regret_enabled_on {
            values.insert(Self::REGRET_ENABLED_ON_KEY.to_string(), day.iso());
        }
        values
    }
}
