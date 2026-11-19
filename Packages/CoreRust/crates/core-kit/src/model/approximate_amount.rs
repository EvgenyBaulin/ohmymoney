//! Port of CoreKit/Model/ApproximateAmount.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// An operation in another currency, written in the default one: exact when the account was
/// charged in it or the rate is the owner's, approximate otherwise — with the day of the rate
/// when that rate is not the day's own.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ApproximateAmount {
    Approximate(AmountE4, CurrencyCode, Option<DateOnly>),
    Exact(AmountE4, CurrencyCode),
}

impl ApproximateAmount {
    pub fn of(
        transaction: &Transaction,
        day: DateOnly,
        default_currency: &CurrencyCode,
        rub_per_unit_of_default: Option<Decimal>,
    ) -> Option<ApproximateAmount> {
        if transaction.currency == *default_currency || transaction.is_deleted() {
            return None;
        }
        if transaction.account_currency.as_ref() == Some(default_currency)
            && let Some(charged) = transaction.account_amount_e4
        {
            return Some(Self::Exact(charged, default_currency.clone()));
        }
        if transaction.rate.is_none() || transaction.amount_rub_e4.raw == 0 {
            return None;
        }
        let amount = if *default_currency == CurrencyCode::rub() {
            transaction.amount_rub_e4
        } else {
            let per_unit = rub_per_unit_of_default.filter(|p| *p > Decimal::ZERO)?;
            let quotient = transaction.amount_rub_e4.decimal().checked_div(per_unit)?;
            AmountE4::from_decimal(decimal_math::round(quotient, 4)).ok()?
        };
        if transaction.rate_source.is_some_and(|source| source.is_protected()) {
            return Some(Self::Exact(amount, default_currency.clone()));
        }
        let stale = transaction.rate_provisional || transaction.rate_date.is_some_and(|d| d != day);
        Some(Self::Approximate(amount, default_currency.clone(), if stale { transaction.rate_date } else { None }))
    }
}
