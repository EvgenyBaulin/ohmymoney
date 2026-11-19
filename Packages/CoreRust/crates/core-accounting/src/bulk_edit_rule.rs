//! Port of CoreAccounting/BulkEditRule.swift.

use std::collections::{BTreeSet, HashMap, HashSet};

use core_kit::kit::day_rates::DayRates;
use core_kit::model::{
    Category, CategorySource, ForWhom, PaymentMethod, Quality, QualitySource, ReimbursementStatus, Transaction,
    TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Uuid, string_enum};

use crate::accounts::account_rules::AccountRules;
use crate::category_tree::CategoryTree;
use crate::edit_refusal::OperationEditRule;
use crate::kind_fields::{KindFields, OperationField};
use crate::quality_resolver::{ManualQualityHistory, QualityResolver};
use crate::refund_index::RefundIndex;
use crate::refund_rules::RefundRules;

/// One change made to many operations at once from the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkEdit {
    /// The most specific category chosen.
    Category(Uuid),
    /// The parts filed under one of `from` move to `to`; the other parts of a split stay.
    Refile {
        from: HashSet<Uuid>,
        to: Uuid,
    },
    Quality(Quality),
    /// A group of people. A particular person the part named is dropped with it.
    ForWhom(ForWhom),
    /// A particular person. A part that was «me» becomes «other».
    ForPerson(Uuid),
    /// `None` takes the event away.
    Event(Option<Uuid>),
    Place(Option<Uuid>),
    /// The account; `None` moves the operations to the main account.
    PaymentMethod(Option<Uuid>),
}

impl BulkEdit {
    /// Whether the change is made to the parts, and so reaches every part of a split.
    pub fn edits_parts(&self) -> bool {
        !matches!(self, BulkEdit::Place(_) | BulkEdit::PaymentMethod(_))
    }

    /// Whether a change made to the parts is made to this one.
    pub fn reaches(&self, part: &TransactionPart) -> bool {
        match self {
            BulkEdit::Refile { from, .. } => part.category_id.is_some_and(|c| from.contains(&c)),
            _ => true,
        }
    }
}

string_enum! {
    /// Why an operation, or some of its parts, stays as it was.
    pub enum BulkSkipReason {
        OtherKind = "otherKind",
        RetiredCategory = "retiredCategory",
        MoneyReturned = "moneyReturned",
        DebtPayment = "debtPayment",
        GoalContribution = "goalContribution",
        SystemCategory = "systemCategory",
        NoQuality = "noQuality",
        PaidForSomebodyElse = "paidForSomebodyElse",
        IncomeHasNoPlace = "incomeHasNoPlace",
        CreditPurchase = "creditPurchase",
        CreditPurchasePaid = "creditPurchasePaid",
        ClosedByReimbursement = "closedByReimbursement",
        FieldNotForKind = "fieldNotForKind",
        HasRefunds = "hasRefunds",
        NoRateForCharge = "noRateForCharge",
        ReconciliationDifference = "reconciliationDifference",
    }
}

/// An operation the change leaves alone, entirely or in part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BulkSkip {
    pub transaction_id: Uuid,
    pub reason: BulkSkipReason,
    /// Some parts of the operation change, and the parts with this reason do not.
    pub is_partial: bool,
}

impl BulkSkip {
    pub fn new(transaction_id: Uuid, reason: BulkSkipReason) -> Self {
        BulkSkip { transaction_id, reason, is_partial: false }
    }
}

/// What one operation comes to under a bulk change.
// The operation is kept by value, as the plan hands it on to be written.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkEditOutcome {
    /// The operation after the change, and why some of its parts stay as they were.
    Changed(TransactionEntry, Option<BulkSkipReason>),
    /// The change is already there: nothing to write.
    Unchanged,
    Skipped(BulkSkipReason),
}

impl BulkEditOutcome {
    pub fn changed_entry(&self) -> Option<&TransactionEntry> {
        match self {
            BulkEditOutcome::Changed(entry, _) => Some(entry),
            _ => None,
        }
    }
}

/// What a bulk change would do to the operations it was asked about.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BulkEditPlan {
    /// The operations as they will be after the change — only those that really change.
    pub changed: Vec<TransactionEntry>,
    pub skipped: Vec<BulkSkip>,
    /// How many of the changed operations are split, when the change is made to the parts.
    pub split_count: usize,
}

impl BulkEditPlan {
    pub fn touches_split(&self) -> bool {
        self.split_count > 0
    }

    pub fn changed_ids(&self) -> Vec<Uuid> {
        self.changed.iter().map(|e| e.id()).collect()
    }

    /// Operations the change does not reach at all.
    pub fn fully_skipped(&self) -> Vec<BulkSkip> {
        self.skipped.iter().filter(|s| !s.is_partial).copied().collect()
    }

    /// Operations that change, but not in every part.
    pub fn partly_skipped(&self) -> Vec<BulkSkip> {
        self.skipped.iter().filter(|s| s.is_partial).copied().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.changed.is_empty()
    }

    /// The reasons behind a list of skips, each once, in a fixed order.
    pub fn reasons(skips: &[BulkSkip]) -> Vec<BulkSkipReason> {
        let present: BTreeSet<BulkSkipReason> = skips.iter().map(|s| s.reason).collect();
        BulkSkipReason::ALL.iter().copied().filter(|r| present.contains(r)).collect()
    }
}

/// The rules of changing many operations at once. Operations are changed directly, never through
/// a draft; part ids never change.
pub struct BulkEditRule;

impl BulkEditRule {
    pub fn plan(
        edit: &BulkEdit,
        entries: &[TransactionEntry],
        tree: &CategoryTree,
        history: &ManualQualityHistory,
        accounts: &[PaymentMethod],
        rates: &DayRates,
        calendar: &CalendarContext,
    ) -> BulkEditPlan {
        let mut plan = BulkEditPlan::default();
        for entry in entries {
            match Self::apply(edit, entry, tree, history, accounts, rates, calendar) {
                BulkEditOutcome::Changed(changed, kept_parts) => {
                    if edit.edits_parts() && changed.is_split() && entry.parts.iter().all(|p| edit.reaches(p)) {
                        plan.split_count += 1;
                    }
                    plan.changed.push(changed);
                    if let Some(reason) = kept_parts {
                        plan.skipped.push(BulkSkip { transaction_id: entry.id(), reason, is_partial: true });
                    }
                }
                BulkEditOutcome::Unchanged => {}
                BulkEditOutcome::Skipped(reason) => plan.skipped.push(BulkSkip::new(entry.id(), reason)),
            }
        }
        plan
    }

    /// Deleting is a plan too: a purchase on credit is left for the Debts section, a purchase a
    /// reimbursement closed a part of is left while that reimbursement is there, a purchase
    /// refunds take money back from stays unless all of them go too.
    pub fn deletion(
        entries: &[TransactionEntry],
        refunds: &RefundIndex,
        deleted_debts: &HashSet<Uuid>,
        paid_debts: &HashSet<Uuid>,
    ) -> BulkEditPlan {
        let mut plan = BulkEditPlan::default();
        let deleted: HashSet<Uuid> = entries.iter().map(|e| e.id()).collect();
        for entry in entries {
            let refunded_by: Vec<Uuid> = entry.parts.iter().flat_map(|p| refunds.refunds(p.id)).collect();
            let credit = entry.transaction.credit_debt_id;
            let reason = if credit.is_some_and(|d| !deleted_debts.contains(&d)) {
                Some(BulkSkipReason::CreditPurchase)
            } else if credit.is_some_and(|d| paid_debts.contains(&d)) {
                Some(BulkSkipReason::CreditPurchasePaid)
            } else if entry.parts.iter().any(|p| p.reimbursement_status == Some(ReimbursementStatus::Returned)) {
                Some(BulkSkipReason::ClosedByReimbursement)
            } else if refunded_by.iter().any(|r| !deleted.contains(r)) {
                Some(BulkSkipReason::HasRefunds)
            } else {
                None
            };
            match reason {
                Some(reason) => plan.skipped.push(BulkSkip::new(entry.id(), reason)),
                None => plan.changed.push(entry.clone()),
            }
        }
        plan
    }

    /// The change applied to one operation.
    pub fn apply(
        edit: &BulkEdit,
        entry: &TransactionEntry,
        tree: &CategoryTree,
        history: &ManualQualityHistory,
        accounts: &[PaymentMethod],
        rates: &DayRates,
        calendar: &CalendarContext,
    ) -> BulkEditOutcome {
        let transaction = &entry.transaction;
        if let Some(reason) = Self::refusal(edit, transaction, tree) {
            return BulkEditOutcome::Skipped(reason);
        }
        let mut edited = entry.clone();
        let mut kept_parts: Option<BulkSkipReason> = None;
        match edit {
            BulkEdit::Place(place_id) => edited.transaction.place_id = *place_id,
            BulkEdit::PaymentMethod(method_id) => {
                let account = match method_id {
                    Some(id) => accounts.iter().find(|a| a.id == *id),
                    None => accounts.iter().find(|a| a.is_default && !a.archived),
                };
                edited.transaction.payment_method_id = method_id.or(account.map(|a| a.id));
                if let Some(account) = account {
                    let Some(charged) = Self::charge(entry, account, tree, rates, calendar) else {
                        return BulkEditOutcome::Skipped(BulkSkipReason::NoRateForCharge);
                    };
                    edited.transaction.account_currency = charged.as_ref().map(|c| c.0.clone());
                    edited.transaction.account_amount_e4 = charged.map(|c| c.1);
                }
                // A card belongs to its own account: moved to another, the operation names none.
                if edited.transaction.payment_method_id != transaction.payment_method_id {
                    edited.transaction.card_id = None;
                }
                edited.transaction.cashback = edited.transaction.kept_cashback();
            }
            _ => {
                let mut reached = 0;
                for part in edited.parts.iter_mut() {
                    if !edit.reaches(part) {
                        continue;
                    }
                    if let Some(reason) = Self::part_refusal(edit, part, tree) {
                        kept_parts = kept_parts.or(Some(reason));
                        continue;
                    }
                    reached += 1;
                    Self::change(part, edit, transaction, tree, history);
                }
                if reached == 0
                    && let Some(kept) = kept_parts
                {
                    return BulkEditOutcome::Skipped(kept);
                }
            }
        }
        if edited == *entry {
            return BulkEditOutcome::Unchanged;
        }
        BulkEditOutcome::Changed(edited, kept_parts)
    }

    /// What `entry` is charged on `account`: `Some(None)` when nothing is charged apart, the
    /// figure otherwise, and `None` when it cannot be worked out.
    #[allow(clippy::option_option)]
    fn charge(
        entry: &TransactionEntry,
        account: &PaymentMethod,
        tree: &CategoryTree,
        rates: &DayRates,
        calendar: &CalendarContext,
    ) -> Option<Option<(CurrencyCode, AmountE4)>> {
        let transaction = &entry.transaction;
        if KindFields::is_goal_only(entry, tree) {
            return Some(None);
        }
        let Some(leg) = AccountRules::leg_currency(&transaction.currency, account) else { return Some(None) };
        if transaction.account_currency.as_ref() == Some(&leg)
            && let Some(kept) = transaction.account_amount_e4
        {
            return Some(Some((leg, kept)));
        }
        let day = calendar.day_of_transaction(transaction);
        // A refund taken back from a purchase: at the rates of the refund's own day.
        if RefundRules::takes_back(entry) {
            return RefundRules::prefill_leg(transaction.amount_e4, &transaction.currency, day, account, rates)
                .map(|amount| Some((leg, amount)));
        }
        // A leg in rubles is the operation's rubles.
        if leg == CurrencyCode::rub() {
            return Some(Some((leg, transaction.amount_rub_e4)));
        }
        let amount = AccountRules::prefill_leg(
            transaction.amount_e4,
            &transaction.currency,
            transaction.rate,
            day,
            account,
            rates,
        )?;
        Some(Some((leg, amount)))
    }

    /// Puts back what a bulk change may have changed, taken from the snapshot made before it,
    /// onto the operation as it is now.
    pub fn revert(current: &TransactionEntry, snapshot: &TransactionEntry) -> TransactionEntry {
        let mut reverted = current.clone();
        let (t, s) = (&mut reverted.transaction, &snapshot.transaction);
        t.place_id = s.place_id;
        t.payment_method_id = s.payment_method_id;
        t.account_currency = s.account_currency.clone();
        t.account_amount_e4 = s.account_amount_e4;
        t.card_id = s.card_id;
        t.cashback = s.cashback.clone();
        t.is_one_off = s.is_one_off;
        let mut before: HashMap<Uuid, &TransactionPart> = HashMap::new();
        for part in &snapshot.parts {
            before.entry(part.id).or_insert(part);
        }
        for part in reverted.parts.iter_mut() {
            let Some(old) = before.get(&part.id) else { continue };
            part.category_id = old.category_id;
            part.category_source = old.category_source;
            part.quality = old.quality;
            part.quality_source = old.quality_source;
            part.for_whom = old.for_whom;
            part.for_person_id = old.for_person_id;
            part.event_id = old.event_id;
        }
        reverted
    }

    /// Why the operation as a whole cannot take the change.
    fn refusal(edit: &BulkEdit, transaction: &Transaction, tree: &CategoryTree) -> Option<BulkSkipReason> {
        if OperationEditRule::is_reconcile_difference(transaction) {
            match edit {
                BulkEdit::PaymentMethod(_) => return Some(BulkSkipReason::ReconciliationDifference),
                BulkEdit::Category(id) | BulkEdit::Refile { to: id, .. } if tree.system_role(Some(*id)).is_some() => {
                    return Some(BulkSkipReason::ReconciliationDifference);
                }
                _ => {}
            }
        }
        match edit {
            BulkEdit::Category(category_id) | BulkEdit::Refile { to: category_id, .. } => {
                if transaction.kind == TransactionKind::Reimbursement {
                    return Some(BulkSkipReason::MoneyReturned);
                }
                if transaction.debt_id.is_some() {
                    return Some(BulkSkipReason::DebtPayment);
                }
                let Some(target) = tree.get(*category_id).filter(|t| Self::is_live(t, tree)) else {
                    return Some(BulkSkipReason::RetiredCategory);
                };
                if tree.system_role(Some(target.id)).is_some() {
                    return Some(BulkSkipReason::SystemCategory);
                }
                if target.kind != transaction.kind.category_kind() {
                    return Some(BulkSkipReason::OtherKind);
                }
                None
            }
            BulkEdit::Quality(_) => (!transaction.kind.has_quality()).then_some(BulkSkipReason::NoQuality),
            BulkEdit::ForWhom(_) | BulkEdit::ForPerson(_) => match transaction.kind {
                TransactionKind::Reimbursement => Some(BulkSkipReason::MoneyReturned),
                TransactionKind::Income => Some(BulkSkipReason::FieldNotForKind),
                TransactionKind::Expense | TransactionKind::Refund => None,
            },
            BulkEdit::Place(_) => match transaction.kind {
                TransactionKind::Income => Some(BulkSkipReason::IncomeHasNoPlace),
                TransactionKind::Reimbursement => Some(BulkSkipReason::FieldNotForKind),
                TransactionKind::Expense | TransactionKind::Refund => None,
            },
            BulkEdit::Event(_) => (!KindFields::fields(transaction.kind).contains(&OperationField::Event))
                .then_some(BulkSkipReason::FieldNotForKind),
            BulkEdit::PaymentMethod(_) => None,
        }
    }

    /// A category that can still be chosen: neither it nor its parent is archived.
    fn is_live(category: &Category, tree: &CategoryTree) -> bool {
        !category.archived && !tree.parent(Some(category.id)).is_some_and(|p| p.archived)
    }

    /// Why one part cannot take a change the operation as a whole accepts.
    fn part_refusal(edit: &BulkEdit, part: &TransactionPart, tree: &CategoryTree) -> Option<BulkSkipReason> {
        match edit {
            BulkEdit::Category(_) | BulkEdit::Refile { .. } => {
                if QualityResolver::is_goal_contribution(part.goal_id, part.category_id, tree) {
                    return Some(BulkSkipReason::GoalContribution);
                }
                tree.system_role(part.category_id).map(|_| BulkSkipReason::SystemCategory)
            }
            BulkEdit::Quality(_) => (!QualityResolver::can_rate_by_hand(part.goal_id, part.category_id, tree))
                .then_some(BulkSkipReason::GoalContribution),
            BulkEdit::ForWhom(_) | BulkEdit::ForPerson(_) => {
                part.reimbursable.then_some(BulkSkipReason::PaidForSomebodyElse)
            }
            BulkEdit::Event(_) | BulkEdit::Place(_) | BulkEdit::PaymentMethod(_) => None,
        }
    }

    fn change(
        part: &mut TransactionPart,
        edit: &BulkEdit,
        transaction: &Transaction,
        tree: &CategoryTree,
        history: &ManualQualityHistory,
    ) {
        match edit {
            BulkEdit::Category(category_id) | BulkEdit::Refile { to: category_id, .. } => {
                part.category_id = Some(*category_id);
                part.category_source = CategorySource::Manual;
                if !transaction.kind.has_quality() {
                    part.quality = None;
                    part.quality_source = None;
                    return;
                }
                // A rating I set by hand stays; anything else follows the new category, unless
                // my history remembers the description.
                let decision = QualityResolver::resolve_part(part, transaction, tree, history);
                part.quality = Some(decision.quality);
                part.quality_source = Some(decision.source);
            }
            BulkEdit::Quality(quality) => {
                part.quality = Some(*quality);
                part.quality_source = Some(QualitySource::Manual);
            }
            BulkEdit::ForWhom(for_whom) => {
                part.for_whom = *for_whom;
                part.for_person_id = None;
            }
            BulkEdit::ForPerson(person_id) => {
                part.for_person_id = Some(*person_id);
                if part.for_whom == ForWhom::Me {
                    part.for_whom = ForWhom::Other;
                }
            }
            BulkEdit::Event(event_id) => part.event_id = *event_id,
            BulkEdit::Place(_) | BulkEdit::PaymentMethod(_) => {}
        }
    }
}
