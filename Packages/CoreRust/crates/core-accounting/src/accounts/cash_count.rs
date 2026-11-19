//! Port of CoreAccounting/Accounts/CashCount.swift.

use std::collections::HashMap;

use core_kit::{AmountE4, CurrencyCode, string_enum};

string_enum! {
    pub enum CashForm {
        Note = "note",
        Coin = "coin",
    }
}

/// One banknote or coin a wallet can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CashDenomination {
    /// The face value in whole units of the currency.
    pub value: i64,
    pub form: CashForm,
}

impl CashDenomination {
    pub const fn new(value: i64, form: CashForm) -> Self {
        CashDenomination { value, form }
    }

    /// A stable name, telling a ten-ruble note from a ten-ruble coin: «note10», «coin10».
    pub fn id(&self) -> String {
        format!("{}{}", self.form.raw_value(), self.value)
    }
}

/// The wallet counted by the bill: how many of each denomination, and what they add up to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashCount {
    pub currency: CurrencyCode,
    counts: HashMap<CashDenomination, i64>,
}

impl CashCount {
    /// The most of one denomination a field takes.
    pub const MAX_PER_DENOMINATION: i64 = 1_000_000;

    /// The denominations of `currency`, largest first, notes before coins of the same value;
    /// `None` for a currency without a table.
    pub fn denominations(currency: &CurrencyCode) -> Option<Vec<CashDenomination>> {
        let notes =
            |values: &[i64]| values.iter().map(|v| CashDenomination::new(*v, CashForm::Note)).collect::<Vec<_>>();
        match currency.to_string().as_str() {
            "RUB" => {
                let mut list = notes(&[5000, 2000, 1000, 500, 200, 100, 50, 10]);
                list.extend([10, 5, 2, 1].iter().map(|v| CashDenomination::new(*v, CashForm::Coin)));
                Some(list)
            }
            "USD" => Some(notes(&[100, 50, 20, 10, 5, 2, 1])),
            "EUR" => Some(notes(&[500, 200, 100, 50, 20, 10, 5])),
            _ => None,
        }
    }

    pub fn new(currency: CurrencyCode, counts: &[(CashDenomination, i64)]) -> Self {
        let mut count = CashCount { currency, counts: HashMap::new() };
        for (denomination, number) in counts {
            count.set(*denomination, *number);
        }
        count
    }

    /// Sets the number of `denomination`, clamped; a denomination the currency does not have is
    /// ignored.
    pub fn set(&mut self, denomination: CashDenomination, count: i64) {
        if !Self::denominations(&self.currency).is_some_and(|d| d.contains(&denomination)) {
            return;
        }
        let clamped = count.clamp(0, Self::MAX_PER_DENOMINATION);
        if clamped == 0 {
            self.counts.remove(&denomination);
        } else {
            self.counts.insert(denomination, clamped);
        }
    }

    pub fn count(&self, denomination: CashDenomination) -> i64 {
        self.counts.get(&denomination).copied().unwrap_or(0)
    }

    pub fn counts(&self) -> &HashMap<CashDenomination, i64> {
        &self.counts
    }

    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// The sum of the wallet.
    pub fn total(&self) -> AmountE4 {
        AmountE4::new(self.counts.iter().map(|(d, c)| d.value * c * AmountE4::UNITS_PER_WHOLE).sum())
    }

    /// The filled denominations in table order, as «5000 × 2».
    pub fn terms(&self) -> Vec<String> {
        Self::denominations(&self.currency)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|d| {
                let count = self.count(d);
                (count != 0).then(|| format!("{} × {}", d.value, count))
            })
            .collect()
    }
}
