//! The bridge from the core to Swift. Every export returns a `Result`, so on the Swift side every
//! call `throws`: a panic inside the core reaches the app as a thrown error at this boundary, it
//! never takes the app down. Money crosses as integer units of 1/10000, decimals as their exact
//! text — never as floating point.

use core_kit::kit::decimal_math;
use core_kit::kit::number_text::{NumberStyle, NumberText};
use core_kit::kit::typed_number::TypedNumber;
use core_kit::{AmountE4, CoreError, Decimal};

uniffi::setup_scaffolding!();

/// An error of the core, by its stable name. The interface turns the name into a message; no
/// amount, note or name is ever part of it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum BridgeError {
    /// An error the core raised, by its stable name (`amountOutOfRange`, `invalidDate`, …).
    Core { name: String },
    /// Text that should hold a decimal does not.
    NotADecimal,
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Core { name } => write!(f, "core: {name}"),
            Self::NotADecimal => write!(f, "notADecimal"),
        }
    }
}

impl std::error::Error for BridgeError {}

impl From<CoreError> for BridgeError {
    fn from(error: CoreError) -> Self {
        BridgeError::Core { name: error.to_string() }
    }
}

fn decimal(text: &str) -> Result<Decimal, BridgeError> {
    decimal_math::decimal_from_plain(text).ok_or(BridgeError::NotADecimal)
}

fn style(name: &str) -> NumberStyle {
    NumberStyle::from_raw_value(name).unwrap_or(NumberStyle::Point)
}

/// The version of the core the library was built from.
#[uniffi::export]
pub fn core_version() -> Result<String, BridgeError> {
    Ok(env!("CARGO_PKG_VERSION").to_string())
}

/// A rate, interest or share as the Bank of Russia and the fields write it («1 250,50»), as
/// exact decimal text with a point; `None` for text that is not one number.
#[uniffi::export]
pub fn parse_decimal(text: String) -> Result<Option<String>, BridgeError> {
    Ok(decimal_math::parse(&text).map(decimal_math::plain_description))
}

/// A decimal in units of 1/10000, rounded half away from zero.
#[uniffi::export]
pub fn amount_from_decimal(text: String) -> Result<i64, BridgeError> {
    Ok(AmountE4::from_decimal(decimal(&text)?)?.raw)
}

/// An amount as every list writes it: «1,234.50» or «1 234,50» (`style`: `point`, `space`).
#[uniffi::export]
pub fn amount_text(raw: i64, style_name: String) -> Result<String, BridgeError> {
    Ok(NumberText::amount_with(AmountE4::new(raw), true, NumberText::MINUS, style(&style_name)))
}

/// A typed amount written back the one way the app writes numbers; `None` for text that is not
/// one number.
#[uniffi::export]
pub fn typed_number_canonical(text: String) -> Result<Option<String>, BridgeError> {
    Ok(TypedNumber::read(&text).map(|reading| reading.canonical()))
}

/// Shares of `amount` in proportion to `weights` measured against `whole`, adding up to the
/// amount exactly.
#[uniffi::export]
pub fn allocated(amount: i64, weights: Vec<i64>, whole: i64) -> Result<Vec<i64>, BridgeError> {
    let weights: Vec<AmountE4> = weights.into_iter().map(AmountE4::new).collect();
    Ok(AmountE4::new(amount).allocated(&weights, AmountE4::new(whole)).into_iter().map(|share| share.raw).collect())
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::*;

    #[test]
    fn everyExportAnswersWithoutPanicking() {
        assert_eq!(parse_decimal("1 250,50".into()).ok().flatten().as_deref(), Some("1250.5"));
        assert_eq!(amount_from_decimal("1.00005".into()).ok(), Some(10_001));
        assert_eq!(
            amount_from_decimal("99999999999999999".into()),
            Err(BridgeError::Core { name: "amountOutOfRange".into() })
        );
        assert_eq!(amount_from_decimal("x".into()), Err(BridgeError::NotADecimal));
        assert_eq!(amount_text(12_345_000, "point".into()).ok().as_deref(), Some("1,234.50"));
        assert_eq!(typed_number_canonical("1500,5".into()).ok().flatten().as_deref(), Some("1,500.5"));
        assert_eq!(allocated(100, vec![1, 1, 1], 3).ok(), Some(vec![33, 33, 34]));
        assert!(core_version().is_ok());
    }
}
