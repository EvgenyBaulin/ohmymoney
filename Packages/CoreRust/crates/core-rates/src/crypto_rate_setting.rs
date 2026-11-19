//! The one switch for where the rates of the owner's coins come from (`crypto.rateSource` in
//! the settings table, so it travels in the archive): `coingecko` asks the network for the
//! currencies that name a coin, `manual` never does. A key that is missing, or holds anything
//! else, reads as the default, the network.

use core_kit::model::CustomRateSource;

pub struct CryptoRateSetting;

impl CryptoRateSetting {
    pub const KEY: &'static str = "crypto.rateSource";
    pub const DEFAULT: CustomRateSource = CustomRateSource::Coingecko;

    pub fn source(stored: Option<&str>) -> CustomRateSource {
        stored.and_then(CustomRateSource::from_raw_value).unwrap_or(Self::DEFAULT)
    }
}
