//! Port of CoreAccounting/MyExpensesRule.swift.

use std::collections::{HashMap, HashSet};

use core_kit::model::{
    Debt, ForWhom, Quality, ReimbursementLink, ReimbursementStatus, Transaction, TransactionEntry, TransactionKind,
    TransactionPart,
};
use core_kit::{AmountE4, CurrencyCode, Instant, Uuid};

use crate::category_tree::CategoryTree;
use crate::debt_rules::DebtRules;
use crate::operation_link::OperationLink;
use crate::quality_resolver::{ManualQualityHistory, QualityResolver};

/// A part I paid for somebody else and still expect back — one line of the «Owed to me» list.
/// It is not my spending, and it is the input a reimbursement closes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OwedPart {
    pub part_id: Uuid,
    pub transaction_id: Uuid,
    pub occurred_at: Instant,
    pub debtor_person_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub for_whom: ForWhom,
    /// Whom the part was bought for, when that is somebody other than the debtor.
    pub for_person_id: Option<Uuid>,
    /// The event the purchase belongs to. A shortfall left of the part stays in it.
    pub event_id: Option<Uuid>,
    /// What I paid, in the currency of the operation.
    pub amount_e4: AmountE4,
    /// The same money in rubles, used by the totals.
    pub amount_rub_e4: AmountE4,
    /// The currency `amount_e4` is in — the currency of the operation.
    pub currency: CurrencyCode,
    /// The operation still converts at a stand-in rate that the pipeline refines later.
    pub rate_provisional: bool,
    pub note: Option<String>,
    /// What already came back for the part, in rubles, through live money back that did not
    /// close it.
    pub returned_rub_e4: AmountE4,
    /// The account the purchase was paid from.
    pub account_id: Option<Uuid>,
}

impl OwedPart {
    /// A part owed with the defaults of the Swift initializer: rubles equal to the amount.
    pub fn new(part_id: Uuid, transaction_id: Uuid, occurred_at: Instant, amount_e4: AmountE4) -> Self {
        OwedPart {
            part_id,
            transaction_id,
            occurred_at,
            debtor_person_id: None,
            category_id: None,
            for_whom: ForWhom::Me,
            for_person_id: None,
            event_id: None,
            amount_e4,
            amount_rub_e4: amount_e4,
            currency: CurrencyCode::rub(),
            rate_provisional: false,
            note: None,
            returned_rub_e4: AmountE4::ZERO,
            account_id: None,
        }
    }

    /// `returned` — the rubles already given back for the part through live money back.
    pub fn from_part(part: &TransactionPart, transaction: &Transaction, returned: AmountE4) -> Self {
        OwedPart {
            part_id: part.id,
            transaction_id: transaction.id,
            occurred_at: transaction.occurred_at,
            debtor_person_id: part.debtor_person_id,
            category_id: part.category_id,
            for_whom: part.for_whom,
            for_person_id: part.for_person_id,
            event_id: part.event_id,
            amount_e4: part.amount_e4,
            amount_rub_e4: part.amount_rub_e4,
            currency: transaction.currency.clone(),
            rate_provisional: transaction.rate_provisional,
            note: part.note.clone().or_else(|| transaction.note.clone()),
            returned_rub_e4: returned,
            account_id: transaction.payment_method_id,
        }
    }

    pub fn id(&self) -> Uuid {
        self.part_id
    }

    /// What is still owed, in rubles: the part less what already came back.
    pub fn remaining_rub_e4(&self) -> AmountE4 {
        std::cmp::max(AmountE4::ZERO, self.amount_rub_e4 - self.returned_rub_e4)
    }

    /// What is still owed on the part, in rubles — what a reimbursement settled by hand is
    /// matched against.
    pub fn in_rubles(&self) -> OwedPart {
        let mut copy = self.clone();
        copy.amount_e4 = self.remaining_rub_e4();
        copy.currency = CurrencyCode::rub();
        copy
    }
}

/// Spending split by category, with the parts that carry no category kept apart.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CategoryTotals {
    pub by_category: HashMap<Uuid, AmountE4>,
    pub uncategorized: AmountE4,
}

impl CategoryTotals {
    pub fn total(&self) -> AmountE4 {
        AmountE4::sum(self.by_category.values().copied()) + self.uncategorized
    }

    pub fn get(&self, category_id: Uuid) -> AmountE4 {
        self.by_category.get(&category_id).copied().unwrap_or_default()
    }

    /// Folds subcategory totals into their parents.
    pub fn rolled_up(&self, tree: &CategoryTree) -> CategoryTotals {
        let mut rolled: HashMap<Uuid, AmountE4> = HashMap::new();
        for (category_id, amount) in &self.by_category {
            let key = tree.root(Some(*category_id)).map(|c| c.id).unwrap_or(*category_id);
            *rolled.entry(key).or_default() += *amount;
        }
        CategoryTotals { by_category: rolled, uncategorized: self.uncategorized }
    }
}

/// What counts as money I actually spent.
///
/// My spending is every `expense` part that was not paid for somebody else, plus the parts paid
/// for others that I later wrote off, minus refunds of my own purchases. «Для кого» is an
/// analytics cut only; a purchase made in instalments is an expense exactly once. Debt balances
/// are not spending at all.
pub struct MyExpensesRule;

impl MyExpensesRule {
    /// A count's operation corrects a balance, never spending, wherever it is filed.
    pub fn is_count_difference(link: Option<&OperationLink>) -> bool {
        matches!(link, Some(OperationLink::Reconciliation(_)) | Some(OperationLink::ReconciledBalance { .. }))
    }

    /// Does this part add to my expenses? `debt` is the debt the operation pays off, `creditDebt`
    /// the debt a purchase was made on. An operation pointing at a debt it pays off that the
    /// caller did not supply is left out.
    pub fn is_my_spending(
        part: &TransactionPart,
        transaction: &Transaction,
        debt: Option<&Debt>,
        credit_debt: Option<&Debt>,
    ) -> bool {
        if transaction.is_deleted()
            || transaction.kind != TransactionKind::Expense
            || Self::is_count_difference(OperationLink::from_external_id(transaction.external_id.as_deref()).as_ref())
        {
            return false;
        }
        if !Self::debt_allows_counting(transaction, debt, credit_debt) {
            return false;
        }
        if !part.reimbursable {
            return true;
        }
        // Paid for somebody else: mine only once I gave up on getting it back.
        part.reimbursement_status == Some(ReimbursementStatus::WrittenOff)
    }

    /// The signed contribution of one part to my expenses, in rubles: the amount for spending,
    /// minus the amount for a refund of a purchase, zero for everything else.
    pub fn contribution(
        part: &TransactionPart,
        transaction: &Transaction,
        debt: Option<&Debt>,
        credit_debt: Option<&Debt>,
    ) -> AmountE4 {
        if Self::is_my_spending(part, transaction, debt, credit_debt) {
            return part.amount_rub_e4;
        }
        // A refund goes through the same debt gate as the expense it takes back; a refund still
        // waited for takes nothing off until it is credited.
        if transaction.is_deleted()
            || transaction.kind != TransactionKind::Refund
            || transaction.refund_waiting_until.is_some()
            || Self::is_count_difference(OperationLink::from_external_id(transaction.external_id.as_deref()).as_ref())
            || !Self::debt_allows_counting(transaction, debt, credit_debt)
        {
            return AmountE4::ZERO;
        }
        // A refund of something bought for somebody else takes back money that was never mine.
        if part.reimbursable {
            return AmountE4::ZERO;
        }
        -part.amount_rub_e4
    }

    /// The gate a debt puts on an operation, the same one for an expense and for its refund.
    fn debt_allows_counting(transaction: &Transaction, debt: Option<&Debt>, credit_debt: Option<&Debt>) -> bool {
        if transaction.debt_id.is_some() {
            match debt {
                Some(debt) if DebtRules::payment_is_expense(debt) => {}
                _ => return false,
            }
        }
        if transaction.credit_debt_id.is_some()
            && let Some(credit_debt) = credit_debt
            && !DebtRules::purchase_is_expense(credit_debt)
        {
            return false;
        }
        true
    }

    pub fn total(entries: &[TransactionEntry], debts: &HashMap<Uuid, Debt>) -> AmountE4 {
        let mut total = AmountE4::ZERO;
        Self::for_each_contribution(entries, debts, |_, _, amount| total += amount);
        total
    }

    /// Spending by «для кого». The cut splits the same total — it never changes it.
    pub fn by_for_whom(entries: &[TransactionEntry], debts: &HashMap<Uuid, Debt>) -> HashMap<ForWhom, AmountE4> {
        let mut totals: HashMap<ForWhom, AmountE4> = HashMap::new();
        Self::for_each_contribution(entries, debts, |part, _, amount| {
            *totals.entry(part.for_whom).or_default() += amount
        });
        totals
    }

    /// Spending by category. A refund lands in the category of the part it refunds.
    pub fn by_category(entries: &[TransactionEntry], debts: &HashMap<Uuid, Debt>) -> CategoryTotals {
        let mut totals = CategoryTotals::default();
        Self::for_each_contribution(entries, debts, |part, _, amount| match part.category_id {
            None => totals.uncategorized += amount,
            Some(id) => *totals.by_category.entry(id).or_default() += amount,
        });
        totals
    }

    /// Spending by quality. A part stored with no quality is resolved the way the ledger resolves
    /// it — `neutral` only when nothing says anything.
    pub fn by_quality(
        entries: &[TransactionEntry],
        debts: &HashMap<Uuid, Debt>,
        categories: &CategoryTree,
    ) -> HashMap<Quality, AmountE4> {
        let unrated = entries.iter().any(|e| e.parts.iter().any(|p| p.quality.is_none()));
        let history =
            if unrated { ManualQualityHistory::from_entries(entries) } else { ManualQualityHistory::default() };
        let mut totals: HashMap<Quality, AmountE4> = HashMap::new();
        Self::for_each_contribution(entries, debts, |part, transaction, amount| {
            let quality = part
                .quality
                .unwrap_or_else(|| QualityResolver::resolve_part(part, transaction, categories, &history).quality);
            *totals.entry(quality).or_default() += amount;
        });
        totals
    }

    /// Net progress of every goal: contributions minus refunds taken back out of the goal.
    pub fn goal_progress(entries: &[TransactionEntry]) -> HashMap<Uuid, AmountE4> {
        let mut totals: HashMap<Uuid, AmountE4> = HashMap::new();
        for entry in entries.iter().filter(|e| !e.transaction.is_deleted()) {
            let positive = match entry.transaction.kind {
                TransactionKind::Expense => true,
                TransactionKind::Refund => false,
                TransactionKind::Income | TransactionKind::Reimbursement => continue,
            };
            for part in &entry.parts {
                let Some(goal_id) = part.goal_id else { continue };
                let signed = if positive { part.amount_rub_e4 } else { -part.amount_rub_e4 };
                *totals.entry(goal_id).or_default() += signed;
            }
        }
        totals
    }

    /// The parts I paid for other people and have not been paid back for yet, oldest first.
    pub fn owed_to_me(entries: &[TransactionEntry], links: &[ReimbursementLink]) -> Vec<OwedPart> {
        let gone: HashSet<Uuid> = entries
            .iter()
            .filter(|e| e.transaction.is_deleted() || e.transaction.kind != TransactionKind::Reimbursement)
            .map(|e| e.id())
            .collect();
        let mut returned: HashMap<Uuid, AmountE4> = HashMap::new();
        for link in links.iter().filter(|l| !gone.contains(&l.reimbursement_tx_id)) {
            *returned.entry(link.part_id).or_default() += link.amount_e4;
        }
        let mut result: Vec<OwedPart> = Vec::new();
        for entry in entries.iter().filter(|e| !e.transaction.is_deleted()) {
            if entry.transaction.kind != TransactionKind::Expense {
                continue;
            }
            for part in entry.parts.iter().filter(|p| p.reimbursable) {
                if part.reimbursement_status.unwrap_or(ReimbursementStatus::Expected) != ReimbursementStatus::Expected {
                    continue;
                }
                let owed =
                    OwedPart::from_part(part, &entry.transaction, returned.get(&part.id).copied().unwrap_or_default());
                if owed.remaining_rub_e4().raw <= 0 {
                    continue;
                }
                result.push(owed);
            }
        }
        result.sort_by(Self::oldest_first_order);
        result
    }

    /// What the parts still waiting come to, in rubles: what is left of each.
    pub fn total_owed_to_me(entries: &[TransactionEntry], links: &[ReimbursementLink]) -> AmountE4 {
        AmountE4::sum(Self::owed_to_me(entries, links).iter().map(|o| o.remaining_rub_e4()))
    }

    /// Oldest first, with a stable tiebreaker so the order never depends on hashing.
    pub fn oldest_first(left: &OwedPart, right: &OwedPart) -> bool {
        if left.occurred_at != right.occurred_at {
            return left.occurred_at < right.occurred_at;
        }
        left.part_id < right.part_id
    }

    pub fn oldest_first_order(left: &OwedPart, right: &OwedPart) -> std::cmp::Ordering {
        (left.occurred_at, left.part_id).cmp(&(right.occurred_at, right.part_id))
    }

    fn for_each_contribution(
        entries: &[TransactionEntry],
        debts: &HashMap<Uuid, Debt>,
        mut body: impl FnMut(&TransactionPart, &Transaction, AmountE4),
    ) {
        for entry in entries {
            let transaction = &entry.transaction;
            if transaction.is_deleted() {
                continue;
            }
            let debt = transaction.debt_id.and_then(|id| debts.get(&id));
            let credit_debt = transaction.credit_debt_id.and_then(|id| debts.get(&id));
            for part in &entry.parts {
                let amount = Self::contribution(part, transaction, debt, credit_debt);
                if amount.is_zero() {
                    continue;
                }
                body(part, transaction, amount);
            }
        }
    }
}
