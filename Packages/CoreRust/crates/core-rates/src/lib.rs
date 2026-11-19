//! The rates of currencies: reading the Bank of Russia's daily XML, its JSON mirror and
//! CoinGecko's prices, and the table of rates the rules of the ledger look rates up in. A port
//! of the Swift target `CoreRates`: no network here — only texts turned into rates.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod cbr_document_parser;
pub mod cbr_mirror_parser;
pub mod coin_gecko_parser;
pub mod cp1251;
pub mod crypto_rate_setting;
pub mod currency_chart;
pub mod rate_table;
pub mod raw_json;
pub mod xml_tag_scanner;

pub use cbr_document_parser::{CBRDocumentParser, CBRRateCheck, Reading};
pub use cbr_mirror_parser::CBRMirrorParser;
pub use coin_gecko_parser::{CoinGeckoParser, CryptoRates};
pub use cp1251::CP1251;
pub use crypto_rate_setting::CryptoRateSetting;
pub use currency_chart::{CurrencyChart, CurrencyChartPeriod, CurrencyChartPoint, CurrencyPair};
pub use rate_table::{RateRefinement, RateResolution, RateTable, RateUsage};
pub use raw_json::RawJSON;

/// `trimmed` of the Swift core: white space and line breaks off both ends, character by
/// character.
pub(crate) fn trimmed(text: &str) -> &str {
    core_kit::kit::text::trimmed(text)
}
