//! The currencies outside the Bank of Russia list next to the ones it knows: their names,
//! symbols and digits.
//!
//! A custom currency is three capital Latin letters that are not an ISO 4217 code; its name and
//! symbol are the owner's. For every other currency the catalog has nothing of its own to say —
//! no symbol, no name — and its digits are two: the interface names those currencies itself.

use std::collections::HashSet;

use crate::kit::currency_code::CurrencyCode;
use crate::kit::iso_currencies::IsoCurrencies;
use crate::kit::text;
use crate::model::CustomCurrency;

/// Why a custom currency cannot be written as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CustomCurrencyRefusal {
    /// Not three capital Latin letters.
    NotThreeCapitalLetters,
    /// A code of ISO 4217.
    IsoCode,
    /// A custom currency of that code is there already.
    AlreadyThere,
    /// The name is empty.
    EmptyName,
    /// The digits after the point are not 0…4.
    FractionDigits,
    /// The symbol is one a currency of the Bank of Russia is known by, or the code of one.
    SymbolOfBankCurrency,
    /// Another custom currency goes by that symbol, or by it as a code.
    SymbolTaken,
    /// The symbol has a digit or a space: next to a number it would read as part of the amount.
    SymbolNotASign,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct CurrencyCatalog {
    /// Archived ones included, in the owner's order.
    pub custom: Vec<CustomCurrency>,
}

/// Signs a currency of the Bank of Russia is known by, and the words for the ruble a receipt
/// writes. A custom currency never takes one.
pub const BANK_SYMBOLS: [&str; 21] =
    ["₽", "руб", "руб.", "р.", "$", "€", "£", "¥", "₸", "₺", "₾", "֏", "฿", "₹", "₩", "₴", "₼", "₫", "zł", "Kč", "лв"];

impl CurrencyCatalog {
    pub fn new(custom: Vec<CustomCurrency>) -> Self {
        CurrencyCatalog { custom }
    }

    pub fn empty() -> Self {
        Self::default()
    }

    /// The custom currency of that code, archived or not.
    pub fn currency(&self, code: &CurrencyCode) -> Option<&CustomCurrency> {
        self.custom.iter().find(|c| c.code == *code)
    }

    pub fn is_custom(&self, code: &CurrencyCode) -> bool {
        self.currency(code).is_some()
    }

    /// The custom currencies a new amount may be in: the archived ones are only read.
    pub fn active(&self) -> Vec<&CustomCurrency> {
        self.custom.iter().filter(|c| !c.archived).collect()
    }

    /// Digits after the point an amount in the currency is written with; two for every currency
    /// the bank knows.
    pub fn fraction_digits(&self, code: &CurrencyCode) -> i64 {
        self.currency(code).map(|c| c.fraction_digits).unwrap_or(2)
    }

    /// The owner's symbol of a custom currency; `None` for one without a symbol and for every
    /// other currency.
    pub fn symbol(&self, code: &CurrencyCode) -> Option<String> {
        self.currency(code).and_then(|c| cleaned(c.symbol.as_deref()))
    }

    /// The owner's name of a custom currency, whatever the language.
    pub fn name(&self, code: &CurrencyCode, _language: &str) -> Option<String> {
        let name = text::trimmed(&self.currency(code)?.name);
        (!name.is_empty()).then(|| name.to_string())
    }

    /// The custom currency a symbol stands for, among the ones not archived; letters are
    /// compared without case.
    pub fn code_for_symbol(&self, symbol: &str) -> Option<CurrencyCode> {
        let wanted = text::lowercased(&cleaned(Some(symbol))?);
        self.active()
            .into_iter()
            .find(|c| cleaned(c.symbol.as_deref()).map(|s| text::lowercased(&s)) == Some(wanted.clone()))
            .map(|c| c.code.clone())
    }

    /// The enabled currencies of the bank in their order, then the custom ones not archived;
    /// nothing comes twice.
    pub fn choices(&self, enabled: &[CurrencyCode]) -> Vec<CurrencyCode> {
        let mut seen = HashSet::new();
        enabled
            .iter()
            .cloned()
            .chain(self.active().into_iter().map(|c| c.code.clone()))
            .filter(|code| seen.insert(code.clone()))
            .collect()
    }

    /// Why `new_code` cannot be a custom currency next to `existing`; `None` — it can. The code
    /// is read as typed: «usd» is not three capital letters.
    pub fn refusal_for_code(new_code: &str, existing: &[CustomCurrency]) -> Option<CustomCurrencyRefusal> {
        let code = text::trimmed(new_code);
        if code.chars().count() != 3 || !code.chars().all(|c| c.is_ascii_uppercase()) {
            return Some(CustomCurrencyRefusal::NotThreeCapitalLetters);
        }
        if IsoCurrencies::contains_code(code) {
            return Some(CustomCurrencyRefusal::IsoCode);
        }
        if existing.iter().any(|c| c.code.code == code) {
            return Some(CustomCurrencyRefusal::AlreadyThere);
        }
        None
    }

    /// Why `currency` cannot be written next to `existing`; a currency of `existing` with the
    /// same code is the one being edited.
    pub fn refusal(currency: &CustomCurrency, existing: &[CustomCurrency]) -> Option<CustomCurrencyRefusal> {
        let others: Vec<CustomCurrency> = existing.iter().filter(|c| c.code != currency.code).cloned().collect();
        if let Some(refusal) = Self::refusal_for_code(&currency.code.code, &others) {
            return Some(refusal);
        }
        if text::trimmed(&currency.name).is_empty() {
            return Some(CustomCurrencyRefusal::EmptyName);
        }
        if !CustomCurrency::FRACTION_DIGITS_RANGE.contains(&currency.fraction_digits) {
            return Some(CustomCurrencyRefusal::FractionDigits);
        }
        Self::symbol_refusal(currency.symbol.as_deref(), &currency.code, &others)
    }

    /// Why `symbol` cannot be the symbol of the custom currency `code`; `None` — it can, and so
    /// can no symbol at all.
    pub fn symbol_refusal(
        symbol: Option<&str>,
        code: &CurrencyCode,
        existing: &[CustomCurrency],
    ) -> Option<CustomCurrencyRefusal> {
        let symbol = cleaned(symbol)?;
        // `CharacterSet.decimalDigits` is every digit of every script (Nd).
        if symbol.chars().any(|c| is_decimal_digit(c) || text::is_whitespace_or_newline(c)) {
            return Some(CustomCurrencyRefusal::SymbolNotASign);
        }
        let folded = text::lowercased(&symbol);
        if BANK_SYMBOLS.iter().any(|s| text::lowercased(s) == folded)
            || IsoCurrencies::contains_code(&text::uppercased(&symbol))
        {
            return Some(CustomCurrencyRefusal::SymbolOfBankCurrency);
        }
        for other in existing.iter().filter(|c| c.code != *code) {
            if cleaned(other.symbol.as_deref()).map(|s| text::lowercased(&s)) == Some(folded.clone())
                || text::lowercased(&other.code.code) == folded
            {
                return Some(CustomCurrencyRefusal::SymbolTaken);
            }
        }
        None
    }
}

/// A digit of any script: the decimal digits of Unicode (Nd).
fn is_decimal_digit(c: char) -> bool {
    c.is_ascii_digit() || unicode_decimal(c)
}

/// The scripts' own ten digits. `char::is_numeric` also answers for fractions and Roman
/// numerals, which are not decimal digits; the blocks of ten digits are.
fn unicode_decimal(c: char) -> bool {
    // Every block of decimal digits in Unicode starts at a code point ending in 0 (or 6 for a
    // few) and runs ten; the fractions and superscripts that are numeric are not in such a block.
    const STARTS: [u32; 37] = [
        0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0DE6, 0x0E50,
        0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50,
        0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10, 0x104A0,
    ];
    let value = c as u32;
    STARTS.iter().any(|start| (*start..*start + 10).contains(&value))
}

/// The symbol trimmed; `None` when nothing is left.
fn cleaned(symbol: Option<&str>) -> Option<String> {
    let trimmed = text::trimmed(symbol?);
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
