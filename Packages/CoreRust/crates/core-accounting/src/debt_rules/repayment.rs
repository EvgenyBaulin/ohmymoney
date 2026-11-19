//! Port of CoreAccounting/DebtRules+Repayment.swift.

use std::collections::HashMap;

use core_kit::kit::decimal_math;
use core_kit::model::{Debt, DebtDirection, DebtEntry, DebtEntryKind, Transaction};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Uuid};

use super::{DebtError, DebtRules, NewDebtEntry};
use crate::money_back::MoneyBack;
use crate::reimbursement_resolver::SurchargeIncome;

/// What money a person gives back on a debt owed to me does to that debt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebtRepaymentOutcome {
    /// The `payment` line of what the debt took; `None` when it took nothing.
    pub line: Option<DebtEntry>,
    /// What the debt took, in its currency.
    pub applied: AmountE4,
    /// The debt is paid off and closes in the same write.
    pub closes: bool,
    /// What came back above the debt: income in «Доплаты»; `None` below one kopeck.
    pub surplus: Option<SurchargeIncome>,
}

/// Why a repayment cannot be worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepaymentError {
    /// Not a debt owed to me, or money that grows it rather than pays it.
    NotARepayment,
    /// The money is not in the debt's currency: it is converted first (`convert`).
    OtherCurrency,
    /// `DebtError::NegativeAmount`.
    Debt(DebtError),
}

impl DebtRules {
    /// Money a person gives back on a debt owed to me: the balance takes what it can, the debt
    /// closes once it is covered, and what is over is income in «Доплаты».
    pub fn repayment(
        debt: &Debt,
        operation: &Transaction,
        balance: AmountE4,
        date: Option<DateOnly>,
        description: Option<&str>,
        rub_per_unit: Option<Decimal>,
        close_when_paid_off: bool,
        entry_id: Uuid,
    ) -> Result<DebtRepaymentOutcome, RepaymentError> {
        if debt.direction != DebtDirection::OwedToMe || Self::operation_grows(operation.kind, debt) {
            return Err(RepaymentError::NotARepayment);
        }
        if operation.currency != debt.currency {
            return Err(RepaymentError::OtherCurrency);
        }
        let amount = operation.amount_e4;
        if amount.raw <= 0 {
            return Err(RepaymentError::Debt(DebtError::NegativeAmount));
        }

        let owed = std::cmp::max(balance, AmountE4::ZERO);
        let applied = std::cmp::min(amount, owed);
        let closes = owed.is_zero() || amount > owed || (amount == owed && close_when_paid_off);
        let line = (applied.raw > 0).then(|| {
            Self::make_entry(NewDebtEntry {
                id: entry_id,
                date,
                description: description.map(str::to_string),
                transaction_id: Some(operation.id),
                ..NewDebtEntry::new(debt.id, DebtEntryKind::Payment, applied)
            })
        });

        let amount_rub = operation.amount_rub_e4;
        let applied_rub = if applied == amount {
            amount_rub
        } else {
            let rate = rub_per_unit
                .or_else(|| amount_rub.decimal().checked_div(amount.decimal()).map(|r| decimal_math::round(r, 4)));
            let converted =
                rate.and_then(|r| applied.decimal().checked_mul(r)).and_then(|v| AmountE4::from_decimal(v).ok());
            std::cmp::min(amount_rub, converted.unwrap_or(amount_rub))
        };
        let surplus_rub = amount_rub - applied_rub;
        if surplus_rub < MoneyBack::CRUMB {
            return Ok(DebtRepaymentOutcome { line, applied, closes, surplus: None });
        }
        let moved = operation.moved_money();
        let surplus = if moved.currency == CurrencyCode::rub() {
            SurchargeIncome {
                amount_e4: surplus_rub,
                currency: CurrencyCode::rub(),
                amount_rub_e4: surplus_rub,
                account_id: operation.payment_method_id,
            }
        } else {
            SurchargeIncome {
                amount_e4: amount - applied,
                currency: operation.currency.clone(),
                amount_rub_e4: surplus_rub,
                account_id: operation.payment_method_id,
            }
        };
        Ok(DebtRepaymentOutcome { line, applied, closes, surplus: Some(surplus) })
    }

    /// Rubles one unit of the debt cost me: the rubles of the money lent over its amount. `None`
    /// when nothing says, and for a debt in rubles.
    pub fn cost_rate(debt: &Debt, journal: &[DebtEntry], operations: &HashMap<Uuid, Transaction>) -> Option<Decimal> {
        if debt.currency == CurrencyCode::rub() {
            return None;
        }
        let mut units = Decimal::ZERO;
        let mut rubles = Decimal::ZERO;
        for line in journal.iter().filter(|l| l.debt_id == debt.id && l.kind == DebtEntryKind::Borrowed) {
            let amount = line.amount_e4.magnitude();
            if amount.raw <= 0 {
                continue;
            }
            if let Some(operation_id) = line.transaction_id {
                let Some(operation) = operations.get(&operation_id) else { continue };
                if operation.is_deleted() || operation.currency != debt.currency || operation.amount_rub_e4.raw <= 0 {
                    continue;
                }
                let share = operation
                    .amount_rub_e4
                    .decimal()
                    .checked_mul(amount.decimal())
                    .and_then(|v| v.checked_div(operation.amount_e4.decimal()));
                let Some(share) = share else { continue };
                units += amount.decimal();
                rubles += share;
            } else if line.account_currency == Some(CurrencyCode::rub())
                && let Some(leg) = line.account_amount_e4.filter(|l| l.raw > 0)
            {
                units += amount.decimal();
                rubles += leg.magnitude().decimal();
            }
        }
        if units <= Decimal::ZERO || rubles <= Decimal::ZERO {
            return None;
        }
        rubles.checked_div(units).map(|r| decimal_math::round(r, 4))
    }

    /// `money` — worth `money_rub_per_unit` rubles a unit — in units of the debt at
    /// `debt_rub_per_unit`, to four decimals. `None` for a rate that is not above zero.
    pub fn convert(money: AmountE4, money_rub_per_unit: Decimal, debt_rub_per_unit: Decimal) -> Option<AmountE4> {
        if money_rub_per_unit <= Decimal::ZERO || debt_rub_per_unit <= Decimal::ZERO {
            return None;
        }
        let value = money.decimal().checked_mul(money_rub_per_unit)?.checked_div(debt_rub_per_unit)?;
        AmountE4::from_decimal(value).ok()
    }
}
