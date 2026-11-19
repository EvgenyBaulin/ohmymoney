//! Port of CoreAccounting/PurchaseRate.swift.

use std::collections::HashMap;

use core_kit::model::{RateSource, Transaction, TransactionEntry};
use core_kit::{AmountE4, CoreError, CurrencyCode, DateOnly, Decimal, Uuid};

use crate::my_expenses_rule::OwedPart;

/// The rate a purchase in another currency cost me, and the purchase written again at a rate typed
/// from the statement.
pub struct PurchaseRate;

impl PurchaseRate {
    /// Rubles per unit of the purchase's currency: its rubles over its amount. `None` for a
    /// purchase in rubles or of nothing.
    pub fn cost_rate(transaction: &Transaction) -> Option<Decimal> {
        if transaction.currency == CurrencyCode::rub()
            || transaction.amount_e4.raw <= 0
            || transaction.amount_rub_e4.raw <= 0
        {
            return None;
        }
        transaction.amount_rub_e4.decimal().checked_div(transaction.amount_e4.decimal())
    }

    /// The purchase at a rate typed by hand: manual, no longer provisional, dated `day`; its
    /// rubles are amount × rate, the parts take their shares, a ruble charge follows.
    pub fn repriced(entry: &TransactionEntry, rate: Decimal, day: DateOnly) -> Result<TransactionEntry, CoreError> {
        let transaction = &entry.transaction;
        if transaction.currency == CurrencyCode::rub() {
            return Ok(entry.clone());
        }
        if rate <= Decimal::ZERO {
            return Err(CoreError::AmountOutOfRange);
        }
        let rubles = AmountE4::from_decimal(
            transaction.amount_e4.decimal().checked_mul(rate).ok_or(CoreError::AmountOutOfRange)?,
        )?;
        let mut repriced = entry.clone();
        repriced.transaction.rate = Some(rate);
        repriced.transaction.rate_date = Some(day);
        repriced.transaction.rate_source = Some(RateSource::Manual);
        repriced.transaction.rate_provisional = false;
        repriced.transaction.amount_rub_e4 = rubles;
        if transaction.account_currency == Some(CurrencyCode::rub()) {
            repriced.transaction.account_amount_e4 = Some(rubles);
        }
        let weights: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_e4).collect();
        let shares = rubles.allocated(&weights, transaction.amount_e4);
        for (part, share) in repriced.parts.iter_mut().zip(shares) {
            part.amount_rub_e4 = share;
        }
        Ok(repriced)
    }

    /// The owed parts of the repriced purchase as it has them now.
    pub fn repriced_parts(parts: &[OwedPart], repriced: &TransactionEntry) -> Vec<OwedPart> {
        let mut rubles: HashMap<Uuid, AmountE4> = HashMap::new();
        for part in &repriced.parts {
            rubles.entry(part.id).or_insert(part.amount_rub_e4);
        }
        parts
            .iter()
            .map(|part| {
                if part.transaction_id != repriced.id() {
                    return part.clone();
                }
                let Some(now) = rubles.get(&part.part_id) else { return part.clone() };
                OwedPart {
                    amount_rub_e4: *now,
                    rate_provisional: repriced.transaction.rate_provisional,
                    ..part.clone()
                }
            })
            .collect()
    }
}
