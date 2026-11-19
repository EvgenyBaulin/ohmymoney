//! Port of CoreAccounting/CreditCards/CreditCardDebtMerge.swift.

use core_kit::Decimal;
use core_kit::Instant;
use core_kit::model::{Debt, DebtDirection, DebtType, PaymentMethod};

/// A credit card kept both as an account and as a debt: «Оставить только счёт».
pub struct CreditCardDebtMerge;

impl CreditCardDebtMerge {
    pub fn offered(debt: &Debt) -> bool {
        debt.type_ == DebtType::CreditCard && debt.direction == DebtDirection::IOwe && debt.deleted_at.is_none()
    }

    /// The debt deleted softly at `now`, its rate given to the account when it has none.
    pub fn keep_only_account(debt: &Debt, account: &PaymentMethod, now: Instant) -> (PaymentMethod, Debt) {
        let mut debt = debt.clone();
        if debt.deleted_at.is_none() {
            debt.deleted_at = Some(now);
        }
        let mut account = account.clone();
        if let Some(terms) = account.credit.as_mut()
            && terms.purchase_rate.is_none()
            && let Some(rate) = debt.interest_rate.filter(|r| *r > Decimal::ZERO)
        {
            terms.purchase_rate = Some(rate);
        }
        (account, debt)
    }
}
