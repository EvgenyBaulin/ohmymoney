//! Port of CoreAccounting/RefundRules.swift.

use std::collections::HashMap;

use core_kit::kit::day_rates::DayRates;
use core_kit::model::{
    Debt, DebtDirection, PartDraft, PaymentMethod, TransactionDraft, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Instant, Uuid, string_enum};

use crate::accounts::account_rules::AccountRules;
use crate::category_tree::CategoryTree;
use crate::operation_link::OperationLink;
use crate::quality_resolver::QualityResolver;
use crate::refund_index::RefundIndex;

/// Why a refund of a purchase cannot be made, or a purchase with refunds cannot go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefundError {
    /// The part is not something that can be refunded.
    NotRefundable,
    /// More than what is left of the part after the refunds already made.
    ExceedsRemaining,
    /// A refund of nothing, or of less than nothing.
    NotPositive,
    /// The purchase has refunds that take money back from it.
    PurchaseHasRefunds,
    /// A refund in another currency than its purchase.
    OtherCurrency,
}

impl std::fmt::Display for RefundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for RefundError {}

/// Refunds taken back from one part of one purchase: in the purchase's currency at the purchase's
/// rate, so taking back the whole part takes it to zero exactly.
pub struct RefundRules;

impl RefundRules {
    /// A live purchase of my own: not paid for somebody else, not bought on credit (but for a
    /// purchase on an instalment plan), not a payment on a debt, not a contribution to a goal,
    /// not a line the app wrote for its books.
    pub fn is_refundable(
        part: &TransactionPart,
        entry: &TransactionEntry,
        tree: &CategoryTree,
        credit_debt: Option<&Debt>,
    ) -> bool {
        let transaction = &entry.transaction;
        let on_a_plan = transaction.credit_debt_id.is_some()
            && transaction.credit_debt_id == credit_debt.map(|d| d.id)
            && credit_debt.is_some_and(|d| d.is_instalment_plan())
            && transaction.external_id.is_none();
        if transaction.is_deleted()
            || transaction.kind != TransactionKind::Expense
            || !(transaction.credit_debt_id.is_none() || on_a_plan)
            || transaction.debt_id.is_some()
            || !entry.parts.iter().any(|p| p.id == part.id)
        {
            return false;
        }
        if part.reimbursable {
            return false;
        }
        if QualityResolver::is_goal_contribution(part.goal_id, part.category_id, tree) {
            return false;
        }
        OperationLink::from_external_id(transaction.external_id.as_deref()).is_none_or(|l| !l.is_bookkeeping())
    }

    /// What `account` received for a refund of `amount` in `currency` on `day`, at the rates of
    /// the refund's own day.
    pub fn prefill_leg(
        amount: AmountE4,
        currency: &CurrencyCode,
        day: DateOnly,
        account: &PaymentMethod,
        rates: &DayRates,
    ) -> Option<AmountE4> {
        AccountRules::prefill_leg(amount, currency, None, day, account, rates)
    }

    /// Whether the operation is a refund that takes money back from a purchase part.
    pub fn takes_back(entry: &TransactionEntry) -> bool {
        entry.transaction.kind == TransactionKind::Refund && entry.parts.iter().any(|p| p.refund_of_part_id.is_some())
    }

    /// The same for a draft.
    pub fn takes_back_draft(draft: &TransactionDraft) -> bool {
        draft.kind == TransactionKind::Refund && draft.parts.iter().any(|p| p.refund_of_part_id.is_some())
    }

    /// What is left of the part to refund, in the purchase's currency.
    pub fn remaining(part: &TransactionPart, index: &RefundIndex) -> AmountE4 {
        std::cmp::max(AmountE4::ZERO, part.amount_e4 - index.refunded(part.id))
    }

    /// The rubles a new refund of `amount` stores: what is left of the part's rubles when it
    /// completes the part, otherwise its share of the part's rubles.
    pub fn rubles(amount: AmountE4, part: &TransactionPart, refunded_before: (AmountE4, AmountE4)) -> AmountE4 {
        let rest = part.amount_rub_e4 - refunded_before.1;
        if amount == part.amount_e4 - refunded_before.0 && rest.raw > 0 {
            return rest;
        }
        if part.amount_e4.is_zero() {
            return AmountE4::ZERO;
        }
        amount
            .decimal()
            .checked_mul(part.amount_rub_e4.decimal())
            .and_then(|v| v.checked_div(part.amount_e4.decimal()))
            .and_then(|v| AmountE4::from_decimal(v).ok())
            .unwrap_or_default()
    }

    /// What the refunds of the part already took back, in amount and in stored rubles.
    pub fn refunded_before(part: &TransactionPart, index: &RefundIndex) -> (AmountE4, AmountE4) {
        (index.refunded(part.id), index.refunded_stored_rub(part.id))
    }

    /// The live refunds of a purchase as they follow it once its rate or rubles changed. Only the
    /// refunds that change come back.
    pub fn following(purchase: &TransactionEntry, refunds: &[TransactionEntry]) -> Vec<TransactionEntry> {
        let mut parts: HashMap<Uuid, &TransactionPart> = HashMap::new();
        for part in &purchase.parts {
            parts.entry(part.id).or_insert(part);
        }
        let mut before: HashMap<Uuid, (AmountE4, AmountE4)> = HashMap::new();
        let mut changed = Vec::new();
        for refund in
            refunds.iter().filter(|r| !r.transaction.is_deleted() && r.transaction.kind == TransactionKind::Refund)
        {
            let mut next = refund.clone();
            let mut touched = false;
            for next_part in next.parts.iter_mut() {
                let Some(part_id) = next_part.refund_of_part_id else { continue };
                let Some(part) = parts.get(&part_id) else { continue };
                touched = true;
                let taken = before.get(&part_id).copied().unwrap_or_default();
                let rubles = Self::rubles(next_part.amount_e4, part, taken);
                before.insert(part_id, (taken.0 + next_part.amount_e4, taken.1 + rubles));
                next_part.amount_rub_e4 = rubles;
            }
            if !touched {
                continue;
            }
            let source = &purchase.transaction;
            next.transaction.rate = source.rate;
            next.transaction.rate_date = source.rate_date;
            next.transaction.rate_source = source.rate_source;
            next.transaction.rate_provisional = source.rate_provisional;
            next.transaction.amount_rub_e4 = AmountE4::sum(next.parts.iter().map(|p| p.amount_rub_e4));
            if next != *refund {
                changed.push(next);
            }
        }
        changed
    }

    /// The refund of `amount` of `part` — «Вся сумма» when `amount` is `None`.
    #[allow(clippy::too_many_arguments)]
    pub fn draft(
        part: &TransactionPart,
        purchase: &TransactionEntry,
        amount: Option<AmountE4>,
        occurred_at: Instant,
        account_id: Option<Uuid>,
        index: &RefundIndex,
        tree: &CategoryTree,
    ) -> Result<TransactionDraft, RefundError> {
        if !Self::is_refundable(part, purchase, tree, None) {
            return Err(RefundError::NotRefundable);
        }
        let left = Self::remaining(part, index);
        let refund = amount.unwrap_or(left);
        if refund.raw <= 0 {
            return Err(if amount.is_none() { RefundError::ExceedsRemaining } else { RefundError::NotPositive });
        }
        if refund > left {
            return Err(RefundError::ExceedsRemaining);
        }
        let transaction = &purchase.transaction;
        Ok(TransactionDraft {
            kind: TransactionKind::Refund,
            occurred_at,
            currency: transaction.currency.clone(),
            amount: refund,
            rate: transaction.rate,
            rate_date: transaction.rate_date,
            rate_source: transaction.rate_source,
            rate_provisional: transaction.rate_provisional,
            note: part.note.clone().or_else(|| transaction.note.clone()),
            place_id: transaction.place_id,
            payment_method_id: account_id.or(transaction.payment_method_id),
            parts: vec![PartDraft {
                category_id: part.category_id,
                category_source: part.category_source,
                quality: part.quality,
                quality_source: part.quality_source,
                amount: refund,
                for_whom: part.for_whom,
                for_person_id: part.for_person_id,
                event_id: part.event_id,
                refund_of_part_id: Some(part.id),
                ..Default::default()
            }],
            ..Default::default()
        })
    }

    /// How the money of a returned thing bought in instalments splits: with `ReducesDebt`, what
    /// was already paid off comes back to the account, the rest closes the debt; with `ToCard`
    /// all of it goes to the account.
    pub fn instalment_return(
        refund: AmountE4,
        debt: &Debt,
        balance: AmountE4,
        paid_principal: AmountE4,
        choice: InstalmentReturnChoice,
    ) -> InstalmentReturnSplit {
        let money = refund.magnitude();
        if choice != InstalmentReturnChoice::ReducesDebt || debt.direction != DebtDirection::IOwe || debt.closed {
            return InstalmentReturnSplit { to_debt_e4: AmountE4::ZERO, to_account_e4: money };
        }
        let back = std::cmp::min(money, std::cmp::max(paid_principal, AmountE4::ZERO));
        let to_debt = std::cmp::min(money - back, std::cmp::max(balance, AmountE4::ZERO));
        InstalmentReturnSplit { to_debt_e4: to_debt, to_account_e4: money - to_debt }
    }

    /// The key of the part of an instalment return that lowers the debt: `instreturn:<return>:debt`.
    pub fn instalment_return_key(refund_id: Uuid) -> String {
        format!("instreturn:{}:debt", refund_id.uuid_string().to_lowercase())
    }

    /// `key` when it is the key of the part of an instalment return that lowers the debt.
    pub fn instalment_return_key_of(key: Option<&str>) -> Option<&str> {
        let key = key?;
        (key.starts_with("instreturn:") && key.ends_with(":debt")).then_some(key)
    }
}

string_enum! {
    /// What a returned thing bought in instalments does to the money.
    pub enum InstalmentReturnChoice {
        ReducesDebt = "reducesDebt",
        ToCard = "toCard",
    }
}

/// The money of a returned thing bought in instalments: what goes to the account, what lowers
/// the debt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InstalmentReturnSplit {
    pub to_debt_e4: AmountE4,
    pub to_account_e4: AmountE4,
}
