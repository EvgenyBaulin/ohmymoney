//! Port of CoreAccounting/DebtRules+Tranche.swift.

use core_kit::model::{Debt, DebtEntry, DebtEntryKind};
use core_kit::{AmountE4, DateOnly, Uuid};

use super::{DebtError, DebtRules, NewDebtEntry};

impl DebtRules {
    /// A tranche of `debt`: a part of the loan drawn on `date`. With its expense operation it is
    /// a `borrowed` line naming that operation; without one an `adjustment` that only grows the
    /// debt.
    pub fn tranche(
        debt: &Debt,
        amount: AmountE4,
        date: Option<DateOnly>,
        transaction_id: Option<Uuid>,
        entry_id: Uuid,
    ) -> Result<DebtEntry, DebtError> {
        if amount.raw <= 0 {
            return Err(DebtError::NegativeAmount);
        }
        let kind = if transaction_id.is_none() { DebtEntryKind::Adjustment } else { DebtEntryKind::Borrowed };
        let mut entry = Self::make_entry(NewDebtEntry {
            id: entry_id,
            date,
            transaction_id,
            ..NewDebtEntry::new(debt.id, kind, amount)
        });
        entry.tranche = true;
        Ok(entry)
    }
}
