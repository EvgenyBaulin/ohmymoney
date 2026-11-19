//! Port of CoreAccounting/DebtRules+Edit.swift.

use std::collections::HashMap;

use core_kit::model::{Debt, DebtDirection, DebtEntry, DebtEntryKind, Transaction, TransactionKind};
use core_kit::{CalendarContext, DateOnly, Uuid};

use super::{DebtEntryEffect, DebtRules, NewDebtEntry};
use crate::edit_refusal::EditRefusal;

/// What an edit of an operation does to the journal lines that point at it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DebtJournalEdit {
    /// Lines to write over the line with the same id, or to add.
    pub upsert: Vec<DebtEntry>,
    /// Lines that go: the operation no longer points at their debt.
    pub delete: Vec<Uuid>,
}

impl DebtJournalEdit {
    pub fn is_empty(&self) -> bool {
        self.upsert.is_empty() && self.delete.is_empty()
    }
}

/// What of an operation an edit changed, as far as its debts care.
struct OperationEdit<'a> {
    after: &'a Transaction,
    after_day: DateOnly,
    amount_changed: bool,
    kind_changed: bool,
    day_changed: bool,
    moves_debts: bool,
}

impl<'a> OperationEdit<'a> {
    fn new(before: &Transaction, after: &'a Transaction, calendar: &CalendarContext) -> Self {
        let after_day = calendar.day_of_transaction(after);
        let amount_changed = before.amount_e4 != after.amount_e4;
        let kind_changed = before.kind != after.kind;
        let day_changed = calendar.day_of_transaction(before) != after_day;
        let moves_debts = amount_changed
            || kind_changed
            || day_changed
            || before.currency != after.currency
            || before.debt_id != after.debt_id
            || before.credit_debt_id != after.credit_debt_id;
        OperationEdit { after, after_day, amount_changed, kind_changed, day_changed, moves_debts }
    }
}

impl DebtRules {
    /// Whether money of this kind on this debt makes it grow rather than pays it.
    pub fn operation_grows(kind: TransactionKind, debt: &Debt) -> bool {
        match debt.direction {
            DebtDirection::OwedToMe => kind == TransactionKind::Expense,
            DebtDirection::IOwe => kind != TransactionKind::Expense,
        }
    }

    /// The journal lines of an operation after it was edited from `before` into `after`: the
    /// `borrowed` line of a purchase on credit follows `credit_debt_id`, a payment (or money lent
    /// or borrowed more) follows `debt_id`. Refuses with `EditRefusal::DebtCurrency` when a line
    /// would count the operation's money on a debt kept in another currency.
    pub fn journal(
        lines: &[DebtEntry],
        before: &Transaction,
        after: &Transaction,
        debts: &HashMap<Uuid, Debt>,
        calendar: &CalendarContext,
    ) -> Result<DebtJournalEdit, EditRefusal> {
        let edit = OperationEdit::new(before, after, calendar);
        if !edit.moves_debts {
            return Ok(DebtJournalEdit::default());
        }
        let mut journal = DebtJournalEdit::default();
        let mut remaining: Vec<DebtEntry> = lines.to_vec();

        let opening = before
            .credit_debt_id
            .and_then(|debt_id| take(&mut remaining, |l| l.debt_id == debt_id && l.kind == DebtEntryKind::Borrowed));
        follow(opening, before.credit_debt_id, after.credit_debt_id, &edit, debts, &mut journal, |_, _| {
            DebtEntryKind::Borrowed
        })?;

        let payment = before.debt_id.and_then(|debt_id| take(&mut remaining, |l| l.debt_id == debt_id));
        follow(payment, before.debt_id, after.debt_id, &edit, debts, &mut journal, |debt, line| {
            if Self::operation_grows(after.kind, debt) {
                return DebtEntryKind::Borrowed;
            }
            // A payment stays a payment and an offset an offset; money that stopped growing the
            // debt pays it.
            if let Some(line) = line
                && Self::effect(line.kind) == DebtEntryEffect::Decreases
            {
                return line.kind;
            }
            DebtEntryKind::Payment
        })?;
        Ok(journal)
    }
}

fn follow(
    line: Option<DebtEntry>,
    old_debt_id: Option<Uuid>,
    new_debt_id: Option<Uuid>,
    edit: &OperationEdit<'_>,
    debts: &HashMap<Uuid, Debt>,
    journal: &mut DebtJournalEdit,
    kind: impl Fn(&Debt, Option<&DebtEntry>) -> DebtEntryKind,
) -> Result<(), EditRefusal> {
    let Some(new_debt_id) = new_debt_id else {
        if let Some(line) = line {
            journal.delete.push(line.id);
        }
        return Ok(());
    };
    let moved = Some(new_debt_id) != old_debt_id;
    if line.is_none() && !moved {
        return Ok(());
    }
    let Some(debt) = debts.get(&new_debt_id) else { return Ok(()) };
    if debt.currency != edit.after.currency {
        return Err(EditRefusal::DebtCurrency);
    }
    let Some(line) = line else {
        let kind = kind(debt, None);
        journal.upsert.push(DebtRules::make_entry(NewDebtEntry {
            date: Some(edit.after_day),
            description: edit.after.note.clone(),
            transaction_id: Some(edit.after.id),
            ..NewDebtEntry::new(debt.id, kind, edit.after.amount_e4)
        }));
        return Ok(());
    };
    let mut written = line.clone();
    written.debt_id = debt.id;
    let new_kind = if moved || edit.kind_changed { kind(debt, Some(&line)) } else { line.kind };
    if new_kind != line.kind || edit.amount_changed {
        written.kind = new_kind;
        written.amount_e4 = DebtRules::signed_amount(edit.after.amount_e4, new_kind);
        // The amount no longer comes from a share of a full amount.
        written.full_amount_e4 = None;
        written.share = None;
    }
    // «В этом месяце больше платежей не будет» is said of a payment only.
    if written.kind != DebtEntryKind::Payment {
        written.closes_term = false;
    }
    if edit.day_changed {
        written.date = Some(edit.after_day);
    }
    if written != line {
        journal.upsert.push(written);
    }
    Ok(())
}

fn take(lines: &mut Vec<DebtEntry>, matches: impl Fn(&DebtEntry) -> bool) -> Option<DebtEntry> {
    let index = lines.iter().position(matches)?;
    Some(lines.remove(index))
}
