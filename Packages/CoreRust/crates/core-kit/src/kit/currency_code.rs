//! ISO 4217 codes and amounts together with their currency.

use std::fmt;

use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::kit::amount_e4::AmountE4;
use crate::kit::core_error::CoreError;
use crate::kit::text;

/// ISO 4217 code. Stored uppercase; comparisons are case-insensitive by construction.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct CurrencyCode {
    pub code: String,
}

impl CurrencyCode {
    pub fn new(code: &str) -> Self {
        CurrencyCode { code: text::uppercased(code) }
    }

    pub fn rub() -> Self {
        CurrencyCode::new("RUB")
    }

    pub fn usd() -> Self {
        CurrencyCode::new("USD")
    }

    pub fn eur() -> Self {
        CurrencyCode::new("EUR")
    }

    /// The ten currencies enabled on a fresh install.
    pub fn default_enabled() -> Vec<CurrencyCode> {
        ["RUB", "USD", "EUR", "KZT", "CNY", "TRY", "AED", "GEL", "AMD", "THB"]
            .into_iter()
            .map(CurrencyCode::new)
            .collect()
    }

    /// The old limit of the enabled currencies; it stays only until the screens that still
    /// count against it let go.
    pub const MAX_ENABLED: usize = 10;
}

impl fmt::Display for CurrencyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.code)
    }
}

impl Serialize for CurrencyCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.code)
    }
}

impl<'de> Deserialize<'de> for CurrencyCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(CurrencyCode::new(&String::deserialize(deserializer)?))
    }
}

/// Amount together with its currency. Conversion to rubles always goes through a `Rate`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Money {
    pub amount: AmountE4,
    pub currency: CurrencyCode,
}

impl Money {
    pub fn new(amount: AmountE4, currency: CurrencyCode) -> Self {
        Money { amount, currency }
    }

    pub fn from_decimal(decimal: Decimal, currency: CurrencyCode) -> Result<Self, CoreError> {
        Ok(Money { amount: AmountE4::from_decimal(decimal)?, currency })
    }

    pub fn rubles(decimal: Decimal) -> Result<Self, CoreError> {
        Money::from_decimal(decimal, CurrencyCode::rub())
    }

    pub fn is_zero(&self) -> bool {
        self.amount.is_zero()
    }
}
