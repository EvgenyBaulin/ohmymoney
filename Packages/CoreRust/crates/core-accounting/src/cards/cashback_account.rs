//! Port of CoreAccounting/Cards/CashbackAccountMode.swift, CashbackAccountSettings.swift,
//! CashbackIncomeMonth.swift, CashbackPoints.swift and CashbackSchedule.swift.

use std::collections::{HashMap, HashSet};

use core_kit::model::{CashbackPayout, CashbackRounding, CashbackRule, PaymentCard, PaymentMethod};
use core_kit::{AmountE4, CalendarContext, DateOnly, MonthKey, Uuid, string_enum};

use crate::category_tree::CategoryTree;

string_enum! {
    /// How an account earns cashback, read from what it holds.
    pub enum CashbackAccountMode {
        None = "none",
        Constant = "constant",
        Monthly = "monthly",
    }
}

impl CashbackAccountMode {
    pub fn of(account: &PaymentMethod, cards: &[PaymentCard], rules: &[CashbackRule]) -> Self {
        if account.cashback_choice_day.is_some() {
            return CashbackAccountMode::Monthly;
        }
        let own: HashSet<Uuid> = cards.iter().filter(|c| c.account_id == account.id).map(|c| c.id).collect();
        let ruled = rules.iter().any(|r| r.account_id == account.id || r.card_id.is_some_and(|c| own.contains(&c)));
        if ruled { CashbackAccountMode::Constant } else { CashbackAccountMode::None }
    }

    pub fn shows_block(self) -> bool {
        self != CashbackAccountMode::None
    }

    pub fn reminds_monthly_choice(self) -> bool {
        self == CashbackAccountMode::Monthly
    }
}

/// What the cashback sheet of an account holds besides its rules.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct CashbackAccountSettings {
    pub rounding: CashbackRounding,
    pub payout: Option<CashbackPayout>,
    pub points_account_id: Option<Uuid>,
    pub monthly_cap_e4: Option<AmountE4>,
    pub choice_day: Option<i64>,
}

impl CashbackAccountSettings {
    pub fn of(account: &PaymentMethod) -> Self {
        CashbackAccountSettings {
            rounding: account.cashback_rounding.clone(),
            payout: account.cashback_payout.clone(),
            points_account_id: account.cashback_points_account_id,
            monthly_cap_e4: account.cashback_monthly_cap_e4,
            choice_day: account.cashback_choice_day,
        }
    }

    pub fn applied(&self, account: &PaymentMethod) -> PaymentMethod {
        PaymentMethod {
            cashback_rounding: self.rounding.clone(),
            cashback_payout: self.payout.clone(),
            cashback_points_account_id: self.points_account_id,
            cashback_monthly_cap_e4: self.monthly_cap_e4,
            cashback_choice_day: self.choice_day,
            ..account.clone()
        }
    }

    pub fn differs(&self, account: &PaymentMethod) -> bool {
        *self != Self::of(account)
    }
}

/// The month a new cashback income is for by default.
pub struct CashbackIncomeMonth;

impl CashbackIncomeMonth {
    pub fn is_cashback(category_id: Option<Uuid>, cashback_category_id: Option<Uuid>, tree: &CategoryTree) -> bool {
        let (Some(category_id), Some(cashback)) = (category_id, cashback_category_id) else { return false };
        category_id == cashback || tree.parent(Some(category_id)).map(|p| p.id) == Some(cashback)
    }

    /// The month an income dated `day` is for by default.
    pub fn month(
        day: DateOnly,
        category_ids: &[Option<Uuid>],
        account_id: Option<Uuid>,
        cashback_category_id: Option<Uuid>,
        tree: &CategoryTree,
        accounts: &[PaymentMethod],
        calendar: &CalendarContext,
    ) -> MonthKey {
        let own = day.month_key();
        if category_ids.is_empty() || !category_ids.iter().all(|c| Self::is_cashback(*c, cashback_category_id, tree)) {
            return own;
        }
        let Some(account_id) = account_id else { return own };
        let earner = CashbackPoints::owners(accounts).get(&account_id).copied().unwrap_or(account_id);
        let Some(payout) = accounts.iter().find(|a| a.id == earner).and_then(|a| a.cashback_payout.as_ref()) else {
            return own;
        };
        match payout.due_date(own.previous(), calendar) {
            Some(due) if day <= due => own.previous(),
            _ => own,
        }
    }
}

/// What is wrong with the account a cashback comes to as points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CashbackPointsIssue {
    IsItself,
    NotFound,
    Archived,
}

/// Cashback paid as points to a separate account.
pub struct CashbackPoints;

impl CashbackPoints {
    pub fn issues(
        account: Uuid,
        points_account_id: Option<Uuid>,
        accounts: &[PaymentMethod],
    ) -> Vec<CashbackPointsIssue> {
        let Some(points_id) = points_account_id else { return Vec::new() };
        if points_id == account {
            return vec![CashbackPointsIssue::IsItself];
        }
        match accounts.iter().find(|a| a.id == points_id) {
            None => vec![CashbackPointsIssue::NotFound],
            Some(points) if points.archived => vec![CashbackPointsIssue::Archived],
            Some(_) => Vec::new(),
        }
    }

    /// The account whose cashback each points account holds, for the points accounts exactly one
    /// account names.
    pub fn owners(accounts: &[PaymentMethod]) -> HashMap<Uuid, Uuid> {
        let mut owners: HashMap<Uuid, Uuid> = HashMap::new();
        let mut ambiguous: HashSet<Uuid> = HashSet::new();
        for account in accounts {
            let Some(points) = account.cashback_points_account_id.filter(|p| *p != account.id) else { continue };
            if let std::collections::hash_map::Entry::Vacant(e) = owners.entry(points) {
                e.insert(account.id);
            } else {
                ambiguous.insert(points);
            }
        }
        for points in ambiguous {
            owners.remove(&points);
        }
        owners
    }

    pub fn choices(account: Uuid, accounts: &[PaymentMethod]) -> Vec<PaymentMethod> {
        accounts.iter().filter(|a| !a.archived && a.id != account).cloned().collect()
    }
}

/// Where the cashback of one month stands against the day its bank pays it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CashbackPayoutStatus {
    Unknown,
    Immediately,
    Due(DateOnly),
    Late { since: DateOnly, expected_rub: AmountE4 },
    Paid(DateOnly),
}

pub struct CashbackSchedule;

impl CashbackSchedule {
    pub fn status(
        month: MonthKey,
        payout: Option<&CashbackPayout>,
        today: DateOnly,
        expected_rub: AmountE4,
        received_rub: AmountE4,
        calendar: &CalendarContext,
    ) -> CashbackPayoutStatus {
        let Some(payout) = payout else { return CashbackPayoutStatus::Unknown };
        let Some(due) = payout.due_date(month, calendar) else { return CashbackPayoutStatus::Immediately };
        if today <= due {
            return CashbackPayoutStatus::Due(due);
        }
        if received_rub.is_zero() && expected_rub > AmountE4::ZERO {
            return CashbackPayoutStatus::Late { since: due, expected_rub };
        }
        if received_rub.is_zero() { CashbackPayoutStatus::Due(due) } else { CashbackPayoutStatus::Paid(due) }
    }
}
