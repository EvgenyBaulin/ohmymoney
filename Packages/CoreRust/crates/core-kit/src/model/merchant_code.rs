//! Port of CoreKit/Model/MerchantCode.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The merchant category code of a purchase, as four digits.
pub struct MerchantCode;

impl MerchantCode {
    /// One to four ASCII digits, padded with zeros to four; anything else is `None`.
    pub fn normalized(value: Option<&str>) -> Option<String> {
        let trimmed = text::trimmed(value?);
        let count = text::count(trimmed);
        if trimmed.is_empty() || count > 4 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(format!("{}{}", "0".repeat(4 - count), trimmed))
    }

    pub fn normalized_number(number: Option<i64>) -> Option<String> {
        let number = number.filter(|n| (0..=9999).contains(n))?;
        Self::normalized(Some(&number.to_string()))
    }
}
