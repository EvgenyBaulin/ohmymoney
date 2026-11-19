//! Port of CoreAccounting/DebtRules+Pledge.swift.

use core_kit::model::{
    CategorySource, Debt, DebtEntry, DebtEntryKind, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};

use super::{DebtRules, NewDebtEntry};

impl DebtRules {
    /// The key of the expense of a pledge that did not come back: `pledgeloss:<debt>`.
    pub fn pledge_loss_key(debt_id: Uuid) -> String {
        format!("pledgeloss:{}", debt_id.uuid_string().to_lowercase())
    }

    /// A pledge that did not come back, written off: the debt closed with what is left of it,
    /// the line that brings it to zero, and the expense of the loss in `category_id` at noon of
    /// `day`, pointing at the pledge as a purchase on credit points at its debt.
    pub fn write_off(
        debt: &Debt,
        balance: AmountE4,
        category_id: Uuid,
        day: DateOnly,
        calendar: &CalendarContext,
        now: Instant,
    ) -> (Debt, DebtEntry, TransactionEntry) {
        let left = std::cmp::max(balance, AmountE4::ZERO);
        let expense_id = Uuid::new_v4();
        let (closed, closing_line) = Self::closing(debt, left, true, Some(day), Uuid::new_v4());
        let line = closing_line.unwrap_or_else(|| {
            Self::make_entry(NewDebtEntry {
                date: Some(day),
                ..NewDebtEntry::new(debt.id, DebtEntryKind::Adjustment, AmountE4::ZERO)
            })
        });
        let transaction = Transaction {
            id: expense_id,
            kind: TransactionKind::Expense,
            occurred_at: calendar.noon(day),
            currency: debt.currency.clone(),
            amount_e4: left,
            amount_rub_e4: if debt.currency == CurrencyCode::rub() { left } else { AmountE4::ZERO },
            credit_debt_id: Some(debt.id),
            external_id: Some(Self::pledge_loss_key(debt.id)),
            created_at: now,
            updated_at: now,
            ..Default::default()
        };
        let part = TransactionPart {
            transaction_id: expense_id,
            category_id: Some(category_id),
            category_source: CategorySource::Manual,
            amount_e4: left,
            amount_rub_e4: transaction.amount_rub_e4,
            ..Default::default()
        };
        (closed, line, TransactionEntry { transaction, parts: vec![part] })
    }
}
