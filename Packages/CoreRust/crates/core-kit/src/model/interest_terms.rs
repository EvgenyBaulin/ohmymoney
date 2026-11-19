//! Port of CoreKit/Model/InterestTerms.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The grace period of a loan — an education loan, typically: until `mainFrom` each due is the
/// grace payment, from it on the main one (`Debt.monthlyPaymentE4`, or the annuity over
/// `Debt.repayMonths`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebtGrace {
    /// The first day of the main schedule: a due on it or after it is a main one.
    pub main_from: DateOnly,
    pub payment: GracePayment,
}

impl Default for DebtGrace {
    fn default() -> Self {
        DebtGrace { main_from: Default::default(), payment: Default::default() }
    }
}

/// What is paid in a grace period of a loan: the interest, the programme's share of it by year,
/// or a fixed sum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GracePayment {
    Interest,
    Programme,
    Fixed(AmountE4),
}

impl GracePayment {
    pub fn stored_kind(&self) -> &'static str {
        match self {
            Self::Interest => "interest",
            Self::Programme => "programme",
            Self::Fixed(_) => "fixed",
        }
    }

    /// The share of the interest due in a year of the loan; `None` for a fixed sum.
    pub fn interest_share(&self, loan_year: i64) -> Option<Decimal> {
        match self {
            Self::Interest => Some(Decimal::ONE),
            Self::Programme => Some(if loan_year <= 1 {
                Decimal::new(4, 1)
            } else if loan_year == 2 {
                Decimal::new(6, 1)
            } else {
                Decimal::ONE
            }),
            Self::Fixed(_) => None,
        }
    }

    pub fn fixed_amount(&self) -> Option<AmountE4> {
        match self {
            Self::Fixed(amount) => Some(*amount),
            _ => None,
        }
    }

    pub fn from_stored(kind: Option<&str>, amount: Option<AmountE4>) -> Option<Self> {
        match kind? {
            "interest" => Some(Self::Interest),
            "programme" => Some(Self::Programme),
            "fixed" => amount.filter(|a| a.raw > 0).map(Self::Fixed),
            _ => None,
        }
    }
}

string_enum! {
    /// How often a deposit or a savings account pays its interest.
    pub enum InterestPeriod {
        Monthly = "monthly",
        Quarterly = "quarterly",
        /// Once, on the day the deposit ends.
        AtEnd = "end",
    }
}

string_enum! {
    /// What a bank counts the interest of a savings account on.
    pub enum InterestBase {
        /// The balance at the end of each day.
        Daily = "daily",
        /// The lowest balance of the month: money taken out for a day lowers the interest of all of it.
        MinBalance = "min_balance",
    }
}

/// The interest an account earns: a deposit (with an end) or a savings account (without one).
/// Interest is worked out on the balance of each day in the account's main currency; it is never
/// stored — only the income the owner records is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DepositTerms {
    /// The yearly rate, in percent: 16 is 16 %.
    pub rate: Decimal,
    pub period: InterestPeriod,
    /// The day of the month it is paid on (1…31, 31 is the end of any month); `nil` — the day the
    /// deposit was opened, else the last day of the month. Never with `.atEnd`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<i64>,
    /// The account the interest is paid to; `nil` — to the account itself, where it earns
    /// interest in turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payout_account_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_on: Option<DateOnly>,
    /// The day the deposit ends; `nil` — a savings account. Interest paid at the end needs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_on: Option<DateOnly>,
    /// What the interest is counted on; the balance of each day unless the bank says otherwise.
    #[serde(default)]
    pub base: InterestBase,
    /// The rate the bank has announced and the first day it holds; from that day the interest is
    /// worked out at it. Both or neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_rate: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_rate_on: Option<DateOnly>,
}

impl Default for DepositTerms {
    fn default() -> Self {
        DepositTerms {
            rate: Default::default(),
            period: Default::default(),
            day: None,
            payout_account_id: None,
            opened_on: None,
            ends_on: None,
            base: InterestBase::Daily,
            next_rate: None,
            next_rate_on: None,
        }
    }
}

impl DepositTerms {
    /// Interest stays on the deposit unless it is paid out to another account.
    pub fn capitalizes(&self) -> bool {
        self.payout_account_id.is_none()
    }

    /// The rate in force on `day`: the next rate from its day on.
    pub fn rate_on(&self, day: DateOnly) -> Decimal {
        match (self.next_rate, self.next_rate_on) {
            (Some(next), Some(from)) if day >= from => next,
            _ => self.rate,
        }
    }
}

impl Default for GracePayment {
    fn default() -> Self {
        GracePayment::Interest
    }
}
