//! Port of CoreAccounting/Accounts/DigitalRuble.swift.

use core_kit::CurrencyCode;
use core_kit::model::PaymentMethod;

/// What is wrong with an account marked as a wallet of the digital ruble.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DigitalRubleIssue {
    HasInterest,
    HasCashback,
    NotRubles,
}

/// The digital ruble: rubles only, no interest and no cashback.
pub struct DigitalRuble;

impl DigitalRuble {
    pub fn issues(account: &PaymentMethod) -> Vec<DigitalRubleIssue> {
        if !account.digital_ruble {
            return Vec::new();
        }
        let mut found = Vec::new();
        if account.interest.is_some() {
            found.push(DigitalRubleIssue::HasInterest);
        }
        if account.cashback_points_account_id.is_some()
            || account.cashback_monthly_cap_e4.is_some()
            || account.cashback_choice_day.is_some()
            || account.cashback_payout.is_some()
        {
            found.push(DigitalRubleIssue::HasCashback);
        }
        let currency = account.currency.clone().unwrap_or_else(CurrencyCode::rub);
        if currency != CurrencyCode::rub() || !account.other_currencies.is_empty() {
            found.push(DigitalRubleIssue::NotRubles);
        }
        found
    }

    /// The account as a wallet of the digital ruble.
    pub fn made(account: &PaymentMethod) -> PaymentMethod {
        PaymentMethod {
            digital_ruble: true,
            interest: None,
            cashback_points_account_id: None,
            cashback_monthly_cap_e4: None,
            cashback_choice_day: None,
            cashback_payout: None,
            currency: Some(CurrencyCode::rub()),
            other_currencies: Vec::new(),
            ..account.clone()
        }
    }

    pub fn allows_interest_and_cashback(account: &PaymentMethod) -> bool {
        !account.digital_ruble
    }
}
