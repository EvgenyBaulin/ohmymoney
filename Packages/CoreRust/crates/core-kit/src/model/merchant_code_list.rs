//! Port of CoreKit/Model/MerchantCodeList.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A set of merchant codes the owner types as «5411, 5811-5814»: single codes and inclusive
/// ranges, kept sorted and merged so that the same set always reads back the same way.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct MerchantCodeList {
    /// Sorted, non-overlapping, non-adjacent inclusive ranges within 0…9999.
    ranges: Vec<(i64, i64)>,
}

impl MerchantCodeList {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// The inclusive ranges, sorted and merged.
    pub fn ranges(&self) -> &[(i64, i64)] {
        &self.ranges
    }

    /// The codes of `ranges` within 0…9999, sorted, overlapping and adjacent ones merged.
    pub fn from_ranges(ranges: &[(i64, i64)]) -> Self {
        let mut valid: Vec<(i64, i64)> =
            ranges.iter().copied().filter(|(low, high)| *low >= 0 && *high <= 9999).collect();
        valid.sort_by_key(|range| range.0);
        let mut merged: Vec<(i64, i64)> = Vec::new();
        for range in valid {
            match merged.last_mut() {
                Some(last) if range.0 <= last.1 + 1 => last.1 = last.1.max(range.1),
                _ => merged.push(range),
            }
        }
        MerchantCodeList { ranges: merged }
    }

    pub fn from_codes(codes: &[i64]) -> Self {
        Self::from_ranges(&codes.iter().map(|c| (*c, *c)).collect::<Vec<_>>())
    }

    /// «5411, 5812-5814»: codes and ranges, by commas, semicolons or spaces, any dash; `None`
    /// for text that is not such a list.
    pub fn parse(value: &str) -> Option<Self> {
        let normalized = value.replace(['–', '—', '−'], "-");
        let mut found = Vec::new();
        for item in normalized.split(|c: char| ",; \n\t".contains(c)).filter(|p| !p.is_empty()) {
            let ends: Vec<&str> = item.split('-').collect();
            if ends.len() > 2 {
                return None;
            }
            let low = Self::code(ends[0])?;
            let high = if ends.len() == 2 { Self::code(ends[1])? } else { low };
            if low > high {
                return None;
            }
            found.push((low, high));
        }
        Some(Self::from_ranges(&found))
    }

    fn code(value: &str) -> Option<i64> {
        MerchantCode::normalized(Some(value))?.parse::<i64>().ok()
    }

    pub fn contains(&self, code: i64) -> bool {
        self.ranges.iter().any(|(low, high)| (*low..=*high).contains(&code))
    }

    pub fn contains_mcc(&self, mcc: Option<&str>) -> bool {
        match MerchantCode::normalized(mcc).and_then(|m| m.parse::<i64>().ok()) {
            Some(code) => self.contains(code),
            None => false,
        }
    }

    /// The list as the owner reads and types it: «5411, 5812-5814».
    pub fn text(&self) -> String {
        self.ranges
            .iter()
            .map(|(low, high)| if low == high { format!("{low:04}") } else { format!("{low:04}-{high:04}") })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl Serialize for MerchantCodeList {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for MerchantCodeList {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        MerchantCodeList::parse(&value).ok_or_else(|| serde::de::Error::custom("not a list of merchant codes"))
    }
}
