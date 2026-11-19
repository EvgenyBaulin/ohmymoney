//! Port of CoreKit/Model/ReceiptNumbers.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The fiscal numbers of a Russian cash receipt kept on the operation it was recorded as: the
/// fiscal drive (`fn`), the number of the document on it (`i`, «ФД»), the fiscal sign (`fp`,
/// «ФП») and the kind of settlement (`n`).
///
/// The numbers are kept as decimal digits without leading zeros. The QR code of a receipt writes
/// `i` and `fp` without them and the paper prints them with, so the same receipt read from either
/// is the same text here: they compare as numbers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptNumbers {
    pub fiscal_drive: String,
    pub document_number: String,
    /// `nil`: the code carried none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fiscal_sign: Option<String>,
    /// The `n` of the code: 1 a sale, 2 a refund of a sale, 3 a payout, 4 a refund of a payout;
    /// `nil`: none read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<i64>,
}

impl Default for ReceiptNumbers {
    fn default() -> Self {
        ReceiptNumbers {
            fiscal_drive: Default::default(),
            document_number: Default::default(),
            fiscal_sign: Default::default(),
            operation: Default::default(),
        }
    }
}

impl ReceiptNumbers {
    /// The numbers of a fiscal receipt; `None` without a drive and a document number.
    pub fn new(
        fiscal_drive: Option<&str>,
        document_number: Option<&str>,
        fiscal_sign: Option<&str>,
        operation: Option<i64>,
    ) -> Option<Self> {
        let drive = fiscal_drive.and_then(Self::canonical)?;
        let document = document_number.and_then(Self::canonical)?;
        Some(ReceiptNumbers {
            fiscal_drive: drive,
            document_number: document,
            fiscal_sign: fiscal_sign.and_then(Self::canonical),
            operation,
        })
    }

    /// Up to forty ASCII digits without the zeros in front; «0» for zero.
    pub fn canonical(value: &str) -> Option<String> {
        let trimmed = text::trimmed_spaces(value);
        if trimmed.is_empty() || text::count(trimmed) > 40 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let stripped = trimmed.trim_start_matches('0');
        Some(if stripped.is_empty() { "0".to_string() } else { stripped.to_string() })
    }

    pub fn is_same_receipt(&self, other: &ReceiptNumbers) -> bool {
        if self.fiscal_drive != other.fiscal_drive || self.document_number != other.document_number {
            return false;
        }
        match (&self.fiscal_sign, &other.fiscal_sign) {
            (Some(mine), Some(theirs)) => mine == theirs,
            _ => true,
        }
    }
}
