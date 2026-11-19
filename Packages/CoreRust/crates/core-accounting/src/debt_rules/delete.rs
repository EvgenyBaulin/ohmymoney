//! Port of CoreAccounting/DebtRules+Delete.swift.

use std::collections::{HashMap, HashSet};

use core_kit::model::{Category, Debt, DebtDirection, DebtEntry, DebtEntryKind, TransactionEntry};
use core_kit::{AmountE4, CalendarContext, Instant, Uuid};

use super::DebtRules;
use crate::accounts::account_balances::AccountBalances;
use crate::category_tree::CategoryTree;

/// What the operations that paid the debt were, and stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaymentMeaning {
    /// A debt I owe whose payments are spending in «Кредиты».
    LoansExpense,
    /// A debt I owe whose payments only lowered it: the purchase was the spending.
    NotSpending,
    /// A debt owed to me: money lent and given back, never income or spending.
    MoneyBack,
}

/// What deleting a debt writes and what it leaves, worked out before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebtDeletion {
    /// The debt with its moment of deletion.
    pub debt: Debt,
    /// Its live subcategory of «Кредиты», archived; `None` when there is none live.
    pub archived_subcategory: Option<Category>,
    /// The lines of its journal.
    pub journal_lines: usize,
    /// The lines that moved money on an account by themselves.
    pub moves_money_lines: usize,
    /// The live operations that name it as the debt they paid or grew.
    pub operations: usize,
    pub meaning: PaymentMeaning,
    /// The live purchases made on it on credit.
    pub credit_purchases: Vec<TransactionEntry>,
    /// What was left on it, in its currency.
    pub balance: AmountE4,
}

impl DebtDeletion {
    /// A debt owed to me with money still owed on it: if the person pays it back after all, the
    /// money is income. The confirmation says so.
    pub fn warns_of_income_later(&self) -> bool {
        self.meaning == PaymentMeaning::MoneyBack && self.balance.raw > 0
    }
}

impl DebtRules {
    /// Deleting `debt`: the debt stamped with `instant` and its live subcategory of «Кредиты»
    /// sent to the archive; the rest says what stays, for the confirmation.
    pub fn deletion(
        debt: &Debt,
        journal: &[DebtEntry],
        entries: &[TransactionEntry],
        tree: &CategoryTree,
        main_account_id: Option<Uuid>,
        calendar: &CalendarContext,
        instant: Instant,
    ) -> DebtDeletion {
        let mut deleted = debt.clone();
        deleted.deleted_at = Some(instant);
        let lines: Vec<&DebtEntry> = journal.iter().filter(|e| e.debt_id == debt.id).collect();
        let mut openings = AccountBalances::credit_openings(entries, calendar);
        let moves_money = lines
            .iter()
            .filter(|line| {
                AccountBalances::journal_movement(line, debt, main_account_id, &mut openings, calendar).is_some()
            })
            .count();
        let live: Vec<&TransactionEntry> = entries.iter().filter(|e| !e.transaction.is_deleted()).collect();
        let meaning = if debt.direction == DebtDirection::OwedToMe {
            PaymentMeaning::MoneyBack
        } else if Self::payment_is_expense(debt) {
            PaymentMeaning::LoansExpense
        } else {
            PaymentMeaning::NotSpending
        };
        let subcategory = tree.category(debt.loans_subcategory_id).filter(|c| !c.archived).map(|c| {
            let mut c = c.clone();
            c.archived = true;
            c
        });
        DebtDeletion {
            debt: deleted,
            archived_subcategory: subcategory,
            journal_lines: lines.len(),
            moves_money_lines: moves_money,
            operations: live.iter().filter(|e| e.transaction.debt_id == Some(debt.id)).count(),
            meaning,
            credit_purchases: live
                .iter()
                .filter(|e| e.transaction.credit_debt_id == Some(debt.id))
                .map(|e| (*e).clone())
                .collect(),
            balance: Self::balance(lines.iter().copied()),
        }
    }

    /// The debts something ever paid: a live operation naming the debt that is not money lent or
    /// borrowed more nor an offset, or a `payment` line of its journal.
    pub fn paid_debts(entries: &[TransactionEntry], journal: &[DebtEntry]) -> HashSet<Uuid> {
        let not_paying = Self::not_payments(journal);
        let mut paid: HashSet<Uuid> =
            journal.iter().filter(|e| e.kind == DebtEntryKind::Payment).map(|e| e.debt_id).collect();
        for entry in entries.iter().filter(|e| !e.transaction.is_deleted()) {
            let Some(debt_id) = entry.transaction.debt_id else { continue };
            if not_paying.contains(&entry.id()) {
                continue;
            }
            paid.insert(debt_id);
        }
        paid
    }

    /// The debts a deletion of `operations` leaves closed with something owed again, in the
    /// order of `debts`.
    pub fn closed_by_deleting(operations: &HashSet<Uuid>, debts: &[Debt], journal: &[DebtEntry]) -> Vec<Debt> {
        if operations.is_empty() {
            return Vec::new();
        }
        let mut lines: HashMap<Uuid, Vec<&DebtEntry>> = HashMap::new();
        for line in journal {
            lines.entry(line.debt_id).or_default().push(line);
        }
        debts
            .iter()
            .filter(|debt| {
                if !debt.closed || debt.deleted_at.is_some() {
                    return false;
                }
                let Some(own) = lines.get(&debt.id) else { return false };
                let kept: Vec<&DebtEntry> = own
                    .iter()
                    .copied()
                    .filter(|line| line.transaction_id.is_none_or(|op| !operations.contains(&op)))
                    .collect();
                if kept.len() >= own.len() {
                    return false;
                }
                Self::balance(own.iter().copied()).raw <= 0 && Self::balance(kept.iter().copied()).raw > 0
            })
            .cloned()
            .collect()
    }
}
