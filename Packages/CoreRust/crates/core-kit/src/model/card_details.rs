//! Port of CoreKit/Model/CardDetails.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// What the owner may keep about a card besides its name: the last four digits that let a bank text find the card, and — if the owner wants
/// them — the rest of its data.
///
/// The security code is **never** kept: there is no field for it here, in the database, in the
/// archive or in the CSV, and nothing may add one. The full number is the owner's to enter and
/// is never written to the log (`LogPrivacy` allows identifiers and counters only).
///
/// Stored form, one nullable column each on `cards`: `last4`, `number`, `holder`, `expiry`
/// (`YYYY-MM`), `network`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardDetails {
    /// Four digits. When `number` is set they are its last four.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last4: Option<String>,
    /// Digits only, 12 to 19 of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiry: Option<MonthKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<Network>,
}

impl Default for CardDetails {
    fn default() -> Self {
        CardDetails { last4: None, number: None, holder: None, expiry: None, network: None }
    }
}

string_enum! {
    pub enum Network {
        Mir = "mir",
        Visa = "visa",
        Mastercard = "mastercard",
        Maestro = "maestro",
        Unionpay = "unionpay",
        Amex = "amex",
    }
}

/// What is wrong with the details typed for a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Problem {
    BadLast4,
    BadNumber,
    Last4DoesNotMatchNumber,
    BadExpiry,
}

fn ascii_digits_only(value: &str) -> bool {
    text::characters(value).into_iter().all(text::is_ascii_digit_character)
}

fn suffix(value: &str, n: usize) -> String {
    let characters = text::characters(value);
    characters[characters.len().saturating_sub(n)..].concat()
}

impl CardDetails {
    pub fn new(
        last4: Option<String>,
        number: Option<String>,
        holder: Option<String>,
        expiry: Option<MonthKey>,
        network: Option<Network>,
    ) -> Self {
        let number = number.map(|n| Self::digits(&n));
        let last4 = last4.or_else(|| number.as_ref().map(|n| suffix(n, 4)));
        let network = network.or_else(|| number.as_deref().and_then(Self::network_of));
        CardDetails { last4, number, holder, expiry, network }
    }

    pub fn problems(&self) -> Vec<Problem> {
        let mut found = Vec::new();
        if let Some(last4) = &self.last4
            && !(text::count(last4) == 4 && ascii_digits_only(last4))
        {
            found.push(Problem::BadLast4);
        }
        if let Some(number) = &self.number {
            if !Self::is_valid(number) {
                found.push(Problem::BadNumber);
            } else if let Some(last4) = &self.last4
                && suffix(number, 4) != *last4
            {
                found.push(Problem::Last4DoesNotMatchNumber);
            }
        }
        if let Some(expiry) = self.expiry
            && (!(1..=12).contains(&expiry.month) || !(2000..=2100).contains(&expiry.year))
        {
            found.push(Problem::BadExpiry);
        }
        found
    }

    pub fn is_expired(&self, day: DateOnly) -> bool {
        self.expiry.is_some_and(|expiry| day.month_key() > expiry)
    }

    pub fn masked(&self) -> Option<String> {
        self.last4.as_ref().map(|last4| format!("•••• {last4}"))
    }

    pub fn digits(value: &str) -> String {
        text::characters(value).into_iter().filter(|c| text::is_ascii_digit_character(c)).collect()
    }

    /// A month and a year as a card writes them: «12/28», «12.2028», «2028-12».
    pub fn expiry_from(value: &str) -> Option<MonthKey> {
        let parts: Vec<&str> = value.split(|c: char| "/.-– ".contains(c)).filter(|p| !p.is_empty()).collect();
        if parts.len() != 2 {
            return None;
        }
        let first = parts[0].parse::<i64>().ok()?;
        let second = parts[1].parse::<i64>().ok()?;
        let (month, year) = if text::count(parts[0]) == 4 {
            (second, first)
        } else {
            (first, if text::count(parts[1]) <= 2 { 2000 + second } else { second })
        };
        if !(1..=12).contains(&month) || !(2000..=2100).contains(&year) {
            return None;
        }
        Some(MonthKey::new(year, month))
    }

    /// The Luhn check of a card number of 12 to 19 digits.
    pub fn is_valid(number: &str) -> bool {
        if !(12..=19).contains(&text::count(number)) || !ascii_digits_only(number) {
            return false;
        }
        let mut sum = 0;
        for (offset, character) in number.bytes().rev().enumerate() {
            let mut digit = i64::from(character - b'0');
            if offset % 2 == 1 {
                digit *= 2;
                if digit > 9 {
                    digit -= 9;
                }
            }
            sum += digit;
        }
        sum % 10 == 0
    }

    pub fn network_of(number: &str) -> Option<Network> {
        let digits = Self::digits(number);
        let prefix = |length: usize| digits.get(..length.min(digits.len())).and_then(|p| p.parse::<i64>().ok());
        if digits.len() < 12 {
            return None;
        }
        let first = prefix(1)?;
        if let Some(four) = prefix(4) {
            if (2200..=2204).contains(&four) {
                return Some(Network::Mir);
            }
            if (2221..=2720).contains(&four) {
                return Some(Network::Mastercard);
            }
        }
        if let Some(two) = prefix(2) {
            if two == 34 || two == 37 {
                return Some(Network::Amex);
            }
            if two == 62 {
                return Some(Network::Unionpay);
            }
            if (51..=55).contains(&two) {
                return Some(Network::Mastercard);
            }
            if two == 50 || (56..=69).contains(&two) {
                return Some(Network::Maestro);
            }
        }
        if first == 4 {
            return Some(Network::Visa);
        }
        None
    }
}
