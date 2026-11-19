//! Port of CoreKit/Model/Utilities.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// What a meter counts. A kind a later build adds reads as `other`, while the meter keeps the
    /// word it was stored with (`UtilityMeter.kindKey`), so saving it back loses nothing.
    pub enum UtilityKind {
        ColdWater = "cold_water",
        HotWater = "hot_water",
        Electricity = "electricity",
        Gas = "gas",
        Heat = "heat",
        Other = "other",
    }
}

/// A meter of the home (`utility_meters`): water, electricity, gas, heat. Quantities, like money,
/// are whole numbers of 1/10000 (`AmountE4`), so 123.456 m³ is 1234560 and no `Double` counts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UtilityMeter {
    pub id: Uuid,
    pub name: String,
    /// The word stored in the database; `kind` reads it.
    pub kind_key: String,
    /// `m3`, `kwh`, `gcal` or what the owner typed.
    pub unit: String,
    /// The price of one unit now, in `currency`; nil — not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tariff_e4: Option<AmountE4>,
    pub currency: CurrencyCode,
    /// The first and the last day of the month the provider takes readings on; nil — no reminder.
    /// A window may cross the end of a month: 25 to 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submit_from: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submit_to: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// The payment of «Планирование» that pays for what the meter counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_payment_id: Option<Uuid>,
    pub archived: bool,
    pub sort: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Default for UtilityMeter {
    fn default() -> Self {
        UtilityMeter {
            id: Uuid::new_v4(),
            name: Default::default(),
            kind_key: Default::default(),
            unit: Default::default(),
            tariff_e4: None,
            currency: CurrencyCode::rub(),
            submit_from: None,
            submit_to: None,
            provider: None,
            scheduled_payment_id: None,
            archived: false,
            sort: 0,
            note: None,
        }
    }
}

/// What a meter showed on a day (`utility_readings`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UtilityReading {
    pub id: Uuid,
    pub meter_id: Uuid,
    pub day: DateOnly,
    pub value_e4: AmountE4,
    /// The meter was replaced or went round: nothing is counted between the reading before and
    /// this one, and the count starts again from this value.
    pub restart: bool,
    /// The price of a unit this reading is counted at; nil — the meter's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tariff_e4: Option<AmountE4>,
    /// When the owner passed it to the provider; nil — not yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_at: Option<Instant>,
    pub recorded_at: Instant,
}

impl Default for UtilityReading {
    fn default() -> Self {
        UtilityReading {
            id: Uuid::new_v4(),
            meter_id: Default::default(),
            day: Default::default(),
            value_e4: Default::default(),
            restart: false,
            tariff_e4: None,
            submitted_at: None,
            recorded_at: Default::default(),
        }
    }
}

/// A bill of a provider for one month (`utility_bills`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UtilityBill {
    pub id: Uuid,
    pub provider: String,
    pub period: MonthKey,
    pub total_e4: AmountE4,
    pub currency: CurrencyCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pay_by: Option<DateOnly>,
    /// The operation that paid it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_id: Option<Uuid>,
    /// The payment of «Планирование» it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_payment_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub recorded_at: Instant,
}

impl Default for UtilityBill {
    fn default() -> Self {
        UtilityBill {
            id: Uuid::new_v4(),
            provider: Default::default(),
            period: Default::default(),
            total_e4: Default::default(),
            currency: CurrencyCode::rub(),
            pay_by: None,
            transaction_id: None,
            scheduled_payment_id: None,
            note: None,
            recorded_at: Default::default(),
        }
    }
}

/// A line of a bill (`utility_charges`): a service and what it costs, below zero for a
/// recalculation in the owner's favour.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UtilityCharge {
    pub id: Uuid,
    pub bill_id: Uuid,
    pub service: String,
    pub amount_e4: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tariff_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meter_id: Option<Uuid>,
    pub sort: i64,
}

impl Default for UtilityCharge {
    fn default() -> Self {
        UtilityCharge {
            id: Uuid::new_v4(),
            bill_id: Default::default(),
            service: Default::default(),
            amount_e4: Default::default(),
            quantity_e4: None,
            tariff_e4: None,
            meter_id: None,
            sort: 0,
        }
    }
}

/// Everything of the utilities the screens read, as one value of the dataset.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UtilityBook {
    pub meters: Vec<UtilityMeter>,
    pub readings: Vec<UtilityReading>,
    pub bills: Vec<UtilityBill>,
    pub charges: Vec<UtilityCharge>,
}

impl Default for UtilityBook {
    fn default() -> Self {
        UtilityBook { meters: Vec::new(), readings: Vec::new(), bills: Vec::new(), charges: Vec::new() }
    }
}

impl UtilityKind {
    pub fn default_unit(self) -> &'static str {
        match self {
            Self::ColdWater | Self::HotWater | Self::Gas => "m3",
            Self::Electricity => "kwh",
            Self::Heat => "gcal",
            Self::Other => "unit",
        }
    }
}

impl UtilityMeter {
    pub fn new(name: &str, kind: UtilityKind, unit: Option<&str>) -> Self {
        UtilityMeter {
            name: name.to_string(),
            kind_key: kind.raw_value().to_string(),
            unit: unit.unwrap_or(kind.default_unit()).to_string(),
            ..Default::default()
        }
    }

    /// A kind a newer build wrote reads as `other`.
    pub fn kind(&self) -> UtilityKind {
        UtilityKind::from_raw_value(&self.kind_key).unwrap_or(UtilityKind::Other)
    }

    pub fn set_kind(&mut self, kind: UtilityKind) {
        self.kind_key = kind.raw_value().to_string();
    }
}

impl UtilityBook {
    pub fn is_empty(&self) -> bool {
        self.meters.is_empty() && self.readings.is_empty() && self.bills.is_empty() && self.charges.is_empty()
    }
}
