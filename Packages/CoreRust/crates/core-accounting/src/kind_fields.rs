//! Port of CoreAccounting/KindFields.swift.

use std::collections::{BTreeSet, HashMap};

use core_kit::model::{ForWhom, TransactionDraft, TransactionEntry, TransactionKind};
use core_kit::{AmountE4, string_enum};

use crate::category_tree::CategoryTree;
use crate::quality_resolver::QualityResolver;

string_enum! {
    /// A field of an operation as the ↓ panel, the entry line, the save and a bulk change see it.
    /// Every field maps to the column of the same name, with one exception: the person money came
    /// back from (`fromPerson`) is the `for_person_id` of a reimbursement's part.
    pub enum OperationField {
        Account = "account",
        AccountCharge = "accountCharge",
        Place = "place",
        Event = "event",
        ForWhom = "forWhom",
        ForPerson = "forPerson",
        Reimbursable = "reimbursable",
        Debtor = "debtor",
        Credit = "credit",
        Debt = "debt",
        Goal = "goal",
        Category = "category",
        Quality = "quality",
        PeriodMonth = "periodMonth",
        ExpectedIncome = "expectedIncome",
        RefundOf = "refundOf",
        FromPerson = "fromPerson",
        Split = "split",
        Note = "note",
        Card = "card",
        Cashback = "cashback",
    }
}

/// Which fields an operation of each kind has, and what becomes of the ones it does not.
///
/// * Income has no place, event, «на кого», person, «за другого» and no purchase on credit.
/// * A refund has everything a purchase has except credit and a payment on a debt.
/// * Money back is money from a person onto an account, and nothing else.
/// * A purchase, income and a refund may name the card; money back never does. Only a purchase
///   has a cashback of its own.
///
/// What an income stored before this rule existed stays in the database: it is only hidden and
/// ignored when read (`masked`).
pub struct KindFields;

use OperationField as F;

const EXPENSE: &[OperationField] = &[
    F::Account,
    F::AccountCharge,
    F::Place,
    F::Event,
    F::ForWhom,
    F::ForPerson,
    F::Reimbursable,
    F::Debtor,
    F::Credit,
    F::Debt,
    F::Goal,
    F::Category,
    F::Quality,
    F::Split,
    F::Note,
    F::Card,
    F::Cashback,
];
const INCOME: &[OperationField] = &[
    F::Account,
    F::AccountCharge,
    F::Category,
    F::PeriodMonth,
    F::ExpectedIncome,
    F::Debt,
    F::Split,
    F::Note,
    F::Card,
];
const REFUND: &[OperationField] = &[
    F::Account,
    F::AccountCharge,
    F::Place,
    F::Event,
    F::ForWhom,
    F::ForPerson,
    F::Reimbursable,
    F::Debtor,
    F::Goal,
    F::Category,
    F::Quality,
    F::RefundOf,
    F::Split,
    F::Note,
    F::Card,
];
const REIMBURSEMENT: &[OperationField] = &[F::Account, F::AccountCharge, F::FromPerson, F::Debt, F::Note];

impl KindFields {
    pub fn fields(kind: TransactionKind) -> BTreeSet<OperationField> {
        let list = match kind {
            TransactionKind::Expense => EXPENSE,
            TransactionKind::Income => INCOME,
            TransactionKind::Refund => REFUND,
            TransactionKind::Reimbursement => REIMBURSEMENT,
        };
        list.iter().copied().collect()
    }

    /// An operation whose parts all go to goals moves no money between accounts: it has nothing
    /// charged on its account, so there is no «Списано со счёта», and no cashback.
    pub fn fields_goal_only(kind: TransactionKind, goal_only: bool) -> BTreeSet<OperationField> {
        let mut fields = Self::fields(kind);
        if goal_only {
            fields.remove(&F::AccountCharge);
            fields.remove(&F::Cashback);
        }
        fields
    }

    /// Every part of the draft goes to a goal: by the goal it names or by its category. Only a
    /// kind that has goals — a purchase, a refund — can be that.
    pub fn is_goal_only_draft(draft: &TransactionDraft, tree: &CategoryTree) -> bool {
        Self::fields(draft.kind).contains(&F::Goal)
            && !draft.parts.is_empty()
            && draft.parts.iter().all(|p| QualityResolver::is_goal_contribution(p.goal_id, p.category_id, tree))
    }

    /// The same for a saved operation.
    pub fn is_goal_only(entry: &TransactionEntry, tree: &CategoryTree) -> bool {
        Self::fields(entry.transaction.kind).contains(&F::Goal)
            && !entry.parts.is_empty()
            && entry.parts.iter().all(|p| QualityResolver::is_goal_contribution(p.goal_id, p.category_id, tree))
    }

    /// The draft with every field its kind does not have taken away, and the words of the line
    /// that had set those fields, to go to the note instead, in the order of `OperationField`. A
    /// reimbursement keeps its person and its «на кого».
    pub fn stripped(
        draft: &TransactionDraft,
        words: &HashMap<OperationField, Vec<String>>,
        tree: &CategoryTree,
    ) -> (TransactionDraft, Vec<String>) {
        let kind = draft.kind;
        let allowed = Self::fields_goal_only(kind, Self::is_goal_only_draft(draft, tree));
        let mut result = draft.clone();
        let mut removed: BTreeSet<OperationField> = BTreeSet::new();
        let mut drop = |field: OperationField, present: bool| -> bool {
            if allowed.contains(&field) || !present {
                return false;
            }
            removed.insert(field);
            true
        };

        if drop(F::AccountCharge, result.account_currency.is_some() || result.account_amount.is_some()) {
            result.account_currency = None;
            result.account_amount = None;
        }
        if drop(F::Place, result.place_id.is_some()) {
            result.place_id = None;
        }
        if drop(F::Credit, result.credit_debt_id.is_some()) {
            result.credit_debt_id = None;
        }
        if drop(F::Debt, result.debt_id.is_some()) {
            result.debt_id = None;
        }
        if drop(F::PeriodMonth, result.period_month.is_some()) {
            result.period_month = None;
        }
        if drop(F::Card, result.card_id.is_some()) {
            result.card_id = None;
        }
        if drop(F::Cashback, result.cashback.is_some()) {
            result.cashback = None;
        }

        let keeps_person = kind == TransactionKind::Reimbursement;
        for part in result.parts.iter_mut() {
            if drop(F::Event, part.event_id.is_some()) {
                part.event_id = None;
            }
            if !keeps_person {
                if drop(F::ForWhom, part.for_whom != ForWhom::Me) {
                    part.for_whom = ForWhom::Me;
                }
                if drop(F::ForPerson, part.for_person_id.is_some()) {
                    part.for_person_id = None;
                }
            }
            if drop(F::Reimbursable, part.reimbursable) {
                part.reimbursable = false;
                part.reimbursement_status = None;
            }
            if drop(F::Debtor, part.debtor_person_id.is_some()) {
                part.debtor_person_id = None;
            }
            if drop(F::Goal, part.goal_id.is_some()) {
                part.goal_id = None;
            }
            if drop(F::Category, part.category_id.is_some()) {
                part.category_id = None;
            }
            if drop(F::Quality, part.quality.is_some()) {
                part.quality = None;
                part.quality_source = None;
            }
            if drop(F::RefundOf, part.refund_of_part_id.is_some()) {
                part.refund_of_part_id = None;
            }
        }

        // One part for a kind that is never split — after every part lost what the kind does
        // not have, so what the other parts named goes to the note too.
        if drop(F::Split, result.parts.len() > 1) {
            let mut only = result.parts[0].clone();
            only.amount = AmountE4::sum(result.parts.iter().map(|p| p.amount));
            only.amount_expression = None;
            result.parts = vec![only];
        }

        let to_note: Vec<String> = OperationField::ALL
            .iter()
            .filter(|f| removed.contains(f))
            .flat_map(|f| words.get(f).cloned().unwrap_or_default())
            .collect();
        (result, to_note)
    }

    /// The operation as the rules read it: what its kind does not have is taken away, on the
    /// value only, never written back. Only income can carry such fields.
    pub fn masked(entry: &TransactionEntry) -> std::borrow::Cow<'_, TransactionEntry> {
        if entry.transaction.kind != TransactionKind::Income {
            return std::borrow::Cow::Borrowed(entry);
        }
        let mut masked = entry.clone();
        masked.transaction.place_id = None;
        masked.transaction.credit_debt_id = None;
        for part in masked.parts.iter_mut() {
            part.event_id = None;
            part.for_whom = ForWhom::Me;
            part.for_person_id = None;
            part.debtor_person_id = None;
            part.reimbursable = false;
            part.reimbursement_status = None;
        }
        std::borrow::Cow::Owned(masked)
    }
}
