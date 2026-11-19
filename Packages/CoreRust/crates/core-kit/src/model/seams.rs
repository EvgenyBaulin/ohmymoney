//! Port of CoreKit/Model/Seams.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// One SQL migration read from `Schema/`. The file name is the migration identifier,
/// so the same files drive the macOS app, the tests and the future Windows port.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaMigration {
    pub name: String,
    pub sql: String,
}

impl Default for SchemaMigration {
    fn default() -> Self {
        SchemaMigration { name: Default::default(), sql: Default::default() }
    }
}

/// Where the migrations of the schema come from.
pub trait SchemaSource: Send + Sync {
    fn migrations(&self) -> Result<Vec<SchemaMigration>, CoreError>;
}

/// The authenticated cipher of the transfer archive, supplied by the platform.
pub trait ArchiveCipher: Send + Sync {
    fn seal(&self, plaintext: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, CoreError>;
    fn open(&self, sealed: &[u8], key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, CoreError>;
}

/// Rates for one day, as published by the Bank of Russia.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateSnapshot {
    pub date: DateOnly,
    pub rates: BTreeMap<CurrencyCode, Rate>,
    pub source: RateSource,
}

impl Default for RateSnapshot {
    fn default() -> Self {
        RateSnapshot { date: Default::default(), rates: Default::default(), source: Default::default() }
    }
}

/// What fetches the rates of the Bank of Russia for a day.
pub trait RatesFetching: Send + Sync {
    fn daily_rates(&self, day: DateOnly) -> Result<RateSnapshot, CoreError>;
}

/// A source of random numbers the core is handed, so a seeded one repeats.
pub trait RandomSource {
    fn next_u64(&mut self) -> u64;
}

/// What fetches the prices of coins in rubles by their ids.
pub trait CryptoRatesFetching: Send + Sync {
    fn rub_prices(&self, coin_ids: &[String]) -> Result<BTreeMap<String, Decimal>, CoreError>;
}
