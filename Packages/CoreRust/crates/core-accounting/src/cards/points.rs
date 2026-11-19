//! Port of CoreAccounting/Cards/PointsValue.swift.

use std::collections::HashMap;

use core_kit::kit::interest_math::InterestMath;
use core_kit::model::PaymentMethod;
use core_kit::{AmountE4, DateOnly, Decimal, Uuid};

use crate::accounts::deposit_schedule::DepositDays;
use crate::cards::cashback::{div, mul};

/// Which of two ways to be paid is worth more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointsVerdict {
    Points,
    Money,
    Same,
}

/// A cashback in points set against one in money.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PointsComparison {
    pub points_percent: Decimal,
    pub money_percent: Decimal,
    pub rub_per_point: Decimal,
    pub points_effective_percent: Decimal,
    pub points_rubles: AmountE4,
    pub money_rubles: AmountE4,
    pub verdict: PointsVerdict,
}

impl PointsComparison {
    pub fn difference(&self) -> AmountE4 {
        (self.points_rubles - self.money_rubles).magnitude()
    }
}

/// Points about to burn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BurnNotice {
    pub account_id: Uuid,
    pub on: DateOnly,
    pub days_left: i64,
    pub points: AmountE4,
    pub rubles: Option<AmountE4>,
}

/// Bank points counted in rubles, and what the burning of some of them costs.
pub struct PointsValue;

impl PointsValue {
    pub const BURN_LEAD_DAYS: i64 = 30;

    pub fn rubles(points: AmountE4, rub_per_point: Decimal) -> AmountE4 {
        InterestMath::cents(mul(points.decimal(), rub_per_point))
    }

    pub fn effective_percent(points_percent: Decimal, rub_per_point: Decimal) -> Decimal {
        mul(points_percent, rub_per_point)
    }

    pub fn compare(
        points_percent: Decimal,
        rub_per_point: Decimal,
        money_percent: Decimal,
        spent: AmountE4,
    ) -> PointsComparison {
        let effective = Self::effective_percent(points_percent, rub_per_point);
        let hundred = Decimal::from(100);
        let points = InterestMath::cents(div(mul(spent.decimal(), effective), hundred));
        let money = InterestMath::cents(div(mul(spent.decimal(), money_percent), hundred));
        let verdict = if points > money {
            PointsVerdict::Points
        } else if points < money {
            PointsVerdict::Money
        } else {
            PointsVerdict::Same
        };
        PointsComparison {
            points_percent,
            money_percent,
            rub_per_point,
            points_effective_percent: effective,
            points_rubles: points,
            money_rubles: money,
            verdict,
        }
    }

    /// The accounts whose points burn within `lead_days` of `today`, the nearest first.
    pub fn burning(
        accounts: &[PaymentMethod],
        today: DateOnly,
        balances: &HashMap<Uuid, AmountE4>,
        rub_per_point: &HashMap<Uuid, Decimal>,
        lead_days: i64,
    ) -> Vec<BurnNotice> {
        let horizon = DepositDays::adding_days(lead_days, today);
        let mut notices = Vec::new();
        for account in accounts.iter().filter(|a| !a.archived) {
            let Some(burn) = account.points_burn.as_ref().filter(|b| b.on >= today && b.on <= horizon) else {
                continue;
            };
            let points = burn.amount_e4.or(balances.get(&account.id).copied()).unwrap_or_default();
            if points.raw <= 0 {
                continue;
            }
            notices.push(BurnNotice {
                account_id: account.id,
                on: burn.on,
                days_left: DepositDays::serial(burn.on) - DepositDays::serial(today),
                points,
                rubles: rub_per_point.get(&account.id).map(|r| Self::rubles(points, *r)),
            });
        }
        notices.sort_by_key(|l| (l.on, l.account_id));
        notices
    }
}
