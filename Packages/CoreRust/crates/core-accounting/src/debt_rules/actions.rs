//! Port of CoreAccounting/DebtRules+Actions.swift.

use std::fmt;

use core_kit::kit::text;
use core_kit::model::{
    CategorySource, Debt, DebtDirection, DebtEntry, DebtEntryKind, PartDraft, TransactionDraft, TransactionKind,
};
use core_kit::{AmountE4, DateOnly, Decimal, Instant, Uuid};

use super::{DebtRules, NewDebtEntry};

/// Why an action of the debt card could not be turned into a journal line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DebtActionError {
    /// The balance typed into «Adjust» is the balance the debt already has.
    NothingToAdjust,
    /// The difference between the two balances does not fit into stored units.
    AmountOutOfRange,
}

impl fmt::Display for DebtActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DebtActionError::NothingToAdjust => "The new balance is the balance the debt already has.",
            DebtActionError::AmountOutOfRange => "The difference between the balances is out of range.",
        })
    }
}

impl std::error::Error for DebtActionError {}

impl DebtRules {
    /// The kind of operation «Pay» writes: an expense on a debt I owe, money back on a debt owed
    /// to me.
    pub fn payment_kind(debt: &Debt) -> TransactionKind {
        if debt.direction == DebtDirection::IOwe { TransactionKind::Expense } else { TransactionKind::Reimbursement }
    }

    /// The operation «Pay» offers in the panel, in the currency of the debt.
    pub fn payment_draft(
        debt: &Debt,
        amount: AmountE4,
        occurred_at: Instant,
        payment_method_id: Option<Uuid>,
        loans_category_id: Option<Uuid>,
    ) -> TransactionDraft {
        let kind = Self::payment_kind(debt);
        let money = amount.magnitude();
        let mut part = PartDraft { amount: money, ..Default::default() };
        match kind {
            TransactionKind::Expense => {
                part.category_id = debt.loans_subcategory_id.or(loans_category_id);
                if part.category_id.is_some() {
                    part.category_source = CategorySource::System;
                }
            }
            _ => part.for_person_id = debt.person_id,
        }
        TransactionDraft {
            kind,
            occurred_at,
            currency: debt.currency.clone(),
            amount: money,
            payment_method_id,
            debt_id: Some(debt.id),
            parts: vec![part],
            ..Default::default()
        }
    }

    /// «Adjust»: the journal gains the difference, new − old, as one signed `adjustment` line.
    pub fn adjustment(
        debt: &Debt,
        balance: AmountE4,
        new_balance: AmountE4,
        date: Option<DateOnly>,
        note: Option<&str>,
        entry_id: Uuid,
    ) -> Result<DebtEntry, DebtActionError> {
        let raw = new_balance.raw.checked_sub(balance.raw).ok_or(DebtActionError::AmountOutOfRange)?;
        if raw == 0 {
            return Err(DebtActionError::NothingToAdjust);
        }
        Ok(Self::make_entry(NewDebtEntry {
            id: entry_id,
            date,
            note: note.map(str::to_string),
            ..NewDebtEntry::new(debt.id, DebtEntryKind::Adjustment, AmountE4::new(raw))
        }))
    }

    /// «Close»: the debt moves to the closed list; with `write_off_remainder` one `adjustment`
    /// of −balance brings it to zero.
    pub fn closing(
        debt: &Debt,
        balance: AmountE4,
        write_off_remainder: bool,
        date: Option<DateOnly>,
        entry_id: Uuid,
    ) -> (Debt, Option<DebtEntry>) {
        let mut closed = debt.clone();
        closed.closed = true;
        if !write_off_remainder || balance.is_zero() {
            return (closed, None);
        }
        let entry = Self::make_entry(NewDebtEntry {
            id: entry_id,
            date,
            ..NewDebtEntry::new(debt.id, DebtEntryKind::Adjustment, -balance)
        });
        (closed, Some(entry))
    }

    /// The share of «full amount 1 000 000, share 1/2», as the owner types it: a fraction, a
    /// decimal with either separator or a percentage; `None` outside (0, 1].
    pub fn parse_share(text_value: &str) -> Option<Decimal> {
        let trimmed = text::trimmed(text_value);
        let value = if let Some(number) = trimmed.strip_suffix('%') {
            Self::parse_decimal(number).and_then(|v| v.checked_div(Decimal::from(100)))
        } else if let Some(slash) = trimmed.find('/') {
            let numerator = Self::parse_decimal(&trimmed[..slash])?;
            let denominator = Self::parse_decimal(&trimmed[slash + 1..])?;
            if denominator.is_zero() {
                return None;
            }
            numerator.checked_div(denominator)
        } else {
            Self::parse_decimal(trimmed)
        };
        let value = value?;
        if value > Decimal::ZERO && value <= Decimal::ONE { Some(value) } else { None }
    }
}
