//! CoinGecko prices of the owner's coins, and the rates they make.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::model::{CustomCurrency, CustomRateSource, Rate, RateSource};
use core_kit::{CoreError, CurrencyCode, DateOnly, Decimal, Instant};

use crate::raw_json::RawJSON;

/// Reads the answer of CoinGecko's public `simple/price` request for rubles:
/// `{"bitcoin":{"rub":6512345.12},"ethereum":{"rub":310000}}`.
///
/// Prices are read as the exact text the document carried, never through floating point. A
/// coin without a price, or with one that is not positive, is left out; a document that is not
/// a JSON object is an error.
pub struct CoinGeckoParser;

impl CoinGeckoParser {
    pub fn parse(data: &[u8]) -> Result<BTreeMap<String, Decimal>, CoreError> {
        let document = RawJSON::parse(data)?;
        let root = document.object_value().ok_or(CoreError::MalformedExpression { position: 0 })?;
        let mut prices = BTreeMap::new();
        for (coin, entry) in root {
            let price = entry.object_value().and_then(|o| o.get("rub")).and_then(RawJSON::decimal_value);
            if let Some(price) = price.filter(|p| *p > Decimal::ZERO) {
                prices.insert(coin.clone(), price);
            }
        }
        Ok(prices)
    }

    /// A coin id as CoinGecko writes it: lower-case letters, digits and hyphens, up to 64 of
    /// them. Anything else is never put into a request.
    pub fn is_valid_coin_id(id: &str) -> bool {
        (1..=64).contains(&core_kit::kit::text::count(id))
            && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }
}

/// What a currency of the owner's own gets from a network source, and when.
pub struct CryptoRates;

impl CryptoRates {
    /// The mark a network price is stored under in the table of rates.
    pub const NETWORK_MARK: RateSource = RateSource::Coingecko;

    /// The coins to ask about: every live currency whose rate comes from the network and that
    /// has a valid coin id, once each, in a stable order. Nothing at all when the source is
    /// switched to manual.
    pub fn coin_ids(currencies: &[CustomCurrency], network_enabled: bool) -> Vec<String> {
        if !network_enabled {
            return Vec::new();
        }
        let ids: BTreeSet<String> = currencies
            .iter()
            .filter(|c| !c.archived && c.rate_source == Some(CustomRateSource::Coingecko))
            .filter_map(|c| c.coin_id.clone())
            .filter(|id| CoinGeckoParser::is_valid_coin_id(id))
            .collect();
        ids.into_iter().collect()
    }

    /// The rates a set of prices gives for `day`. A currency whose coin has no price gets none,
    /// and one that already has a rate typed by hand for `day` (`protected_today`) is left
    /// alone: a rate the owner typed is never overwritten. The rate is stored as a network one,
    /// not a manual one, so the next price of the day replaces it.
    pub fn rates(
        prices: &BTreeMap<String, Decimal>,
        currencies: &[CustomCurrency],
        day: DateOnly,
        protected_today: &BTreeSet<CurrencyCode>,
        fetched_at: Instant,
    ) -> Vec<Rate> {
        let mut rates: Vec<Rate> = currencies
            .iter()
            .filter_map(|currency| {
                if currency.archived || currency.rate_source != Some(CustomRateSource::Coingecko) {
                    return None;
                }
                let price = prices.get(currency.coin_id.as_deref()?)?;
                if protected_today.contains(&currency.code) {
                    return None;
                }
                Some(Rate {
                    date: day,
                    currency: currency.code.clone(),
                    rub_per_unit: *price,
                    nominal: 1,
                    source: Self::NETWORK_MARK,
                    fetched_at: Some(fetched_at),
                })
            })
            .collect();
        rates.sort_by(|a, b| a.currency.code.cmp(&b.currency.code));
        rates
    }
}
