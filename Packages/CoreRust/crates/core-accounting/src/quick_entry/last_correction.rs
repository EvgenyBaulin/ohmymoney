//! Port of CoreAccounting/QuickEntry/LastCorrection.swift.

use std::collections::HashSet;

use core_kit::model::{ReimbursementStatus, TransactionEntry, TransactionKind};
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant, Uuid};

use crate::purchase_rate::PurchaseRate;

/// Which operation «ой, 350» corrects: the last one the owner wrote, by the time it was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrectionTarget {
    Recent(TransactionEntry),
    Stale(TransactionEntry),
    None,
}

impl CorrectionTarget {
    /// A correction right after the slip is meant: an hour, in milliseconds.
    pub const FRESHNESS_MILLIS: i64 = 3_600_000;

    /// Operations of the owner's own hand only.
    pub fn is_typed(entry: &TransactionEntry) -> bool {
        let t = &entry.transaction;
        if t.is_deleted() || t.import_batch_id.is_some() {
            return false;
        }
        !t.external_id.as_deref().is_some_and(|k| !k.is_empty())
    }

    pub fn find(entries: &[TransactionEntry], now: Instant) -> CorrectionTarget {
        let last = entries
            .iter()
            .filter(|e| Self::is_typed(e))
            .max_by(|l, r| l.transaction.created_at.cmp(&r.transaction.created_at).then_with(|| l.id().cmp(&r.id())));
        let Some(last) = last else { return CorrectionTarget::None };
        let age = now.millis - last.transaction.created_at.millis;
        if age < Self::FRESHNESS_MILLIS {
            CorrectionTarget::Recent(last.clone())
        } else {
            CorrectionTarget::Stale(last.clone())
        }
    }
}

/// Why an operation is not written again with another amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CorrectionRefusal {
    NotAnAmount,
    OtherCurrency,
    NoRate,
    AccountAmountUnknown,
    DebtOperation,
    MoneyBack,
    SettledParts,
    PartsLeanedOn,
}

/// An operation written again with another amount.
pub struct CorrectedAmount;

impl CorrectedAmount {
    /// The entry with `amount` in place of the old one: parts in proportion, rubles at the
    /// operation's rate, a charge in rubles following.
    pub fn apply(
        entry: &TransactionEntry,
        amount: Decimal,
        currency: Option<&CurrencyCode>,
        expression: Option<&str>,
        leaned: &HashSet<Uuid>,
        now: Instant,
    ) -> Result<TransactionEntry, CorrectionRefusal> {
        let new = match AmountE4::from_decimal(amount) {
            Ok(new) if new > AmountE4::ZERO && new <= AmountE4::INPUT_LIMIT => new,
            _ => return Err(CorrectionRefusal::NotAnAmount),
        };
        let mut result = entry.clone();
        let old = &entry.transaction;
        if old.debt_id.is_some() || old.credit_debt_id.is_some() {
            return Err(CorrectionRefusal::DebtOperation);
        }
        if old.kind == TransactionKind::Reimbursement {
            return Err(CorrectionRefusal::MoneyBack);
        }
        if entry.parts.iter().any(|p| {
            p.refund_of_part_id.is_some()
                || (p.reimbursable
                    && p.reimbursement_status.unwrap_or(ReimbursementStatus::Expected) != ReimbursementStatus::Expected)
        }) {
            return Err(CorrectionRefusal::SettledParts);
        }
        if entry.parts.iter().any(|p| leaned.contains(&p.id)) {
            return Err(CorrectionRefusal::PartsLeanedOn);
        }
        if currency.is_some_and(|c| *c != old.currency) {
            return Err(CorrectionRefusal::OtherCurrency);
        }
        let old_weights: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_e4).collect();
        let shares = new.allocated(&old_weights, old.amount_e4);
        if shares.is_empty() || !shares.iter().all(|s| *s > AmountE4::ZERO) {
            return Err(CorrectionRefusal::NotAnAmount);
        }
        let rubles = if old.currency == CurrencyCode::rub() {
            new
        } else {
            let rate = old.rate.or_else(|| PurchaseRate::cost_rate(old)).ok_or(CorrectionRefusal::NoRate)?;
            new.decimal()
                .checked_mul(rate)
                .and_then(|v| AmountE4::from_decimal(v).ok())
                .ok_or(CorrectionRefusal::NoRate)?
        };
        result.transaction.amount_e4 = new;
        result.transaction.amount_expr = expression.map(str::to_string);
        result.transaction.amount_rub_e4 = rubles;
        let ruble_shares = rubles.allocated(&shares, new);
        for (index, part) in result.parts.iter_mut().enumerate() {
            part.amount_e4 = shares[index];
            part.amount_rub_e4 = ruble_shares[index];
        }
        if let Some(account_currency) = &old.account_currency {
            if *account_currency == old.currency {
                result.transaction.account_amount_e4 = Some(new);
            } else if *account_currency == CurrencyCode::rub() {
                result.transaction.account_amount_e4 = Some(rubles);
            } else {
                return Err(CorrectionRefusal::AccountAmountUnknown);
            }
        }
        result.transaction.updated_at = now;
        Ok(result)
    }
}
