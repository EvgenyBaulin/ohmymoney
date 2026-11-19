//! Port of CoreAccounting/Cards/CashbackCaps.swift.

use std::collections::{BTreeMap, HashMap};

use core_kit::kit::decimal_math::{self, RoundingMode};
use core_kit::model::{CashbackRule, PaymentMethod, TransactionEntry};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal, Money, MonthKey, Uuid};

use crate::cards::cashback::{
    CashbackExpectation, CashbackHolder, CashbackMath, CashbackRuleBook, CashbackSource, div, mul,
};
use crate::category_tree::CategoryTree;

/// The monthly ceilings of cashback: of a rule, and of a whole account. Rubles.
#[derive(Debug, Clone, Default)]
pub struct CashbackCaps {
    by_rule: HashMap<Uuid, AmountE4>,
    by_account: HashMap<Uuid, AmountE4>,
}

impl CashbackCaps {
    pub fn new(rules: &[CashbackRule], accounts: &[PaymentMethod]) -> Self {
        let mut caps = CashbackCaps::default();
        for rule in rules {
            if let Some(cap) = rule.monthly_cap_e4.filter(|c| !c.is_negative()) {
                caps.by_rule.insert(rule.id, cap);
            }
        }
        for account in accounts {
            if let Some(cap) = account.cashback_monthly_cap_e4.filter(|c| !c.is_negative()) {
                caps.by_account.insert(account.id, cap);
            }
        }
        caps
    }

    pub fn is_empty(&self) -> bool {
        self.by_rule.is_empty() && self.by_account.is_empty()
    }

    pub fn cap_of_rule(&self, id: Uuid) -> Option<AmountE4> {
        self.by_rule.get(&id).copied()
    }

    pub fn cap_of_account(&self, id: Uuid) -> Option<AmountE4> {
        self.by_account.get(&id).copied()
    }
}

/// The cashback a month has earned so far under each ceiling, purchase by purchase.
#[derive(Debug, Clone)]
pub struct CashbackCapTracker {
    pub caps: CashbackCaps,
    by_rule: HashMap<(MonthKey, Uuid), Decimal>,
    by_account: HashMap<(MonthKey, Uuid), Decimal>,
}

impl CashbackCapTracker {
    pub fn new(caps: CashbackCaps) -> Self {
        CashbackCapTracker { caps, by_rule: HashMap::new(), by_account: HashMap::new() }
    }

    pub fn earned_account(&self, account: Uuid, month: MonthKey) -> Decimal {
        self.by_account.get(&(month, account)).copied().unwrap_or(Decimal::ZERO)
    }

    pub fn earned_rule(&self, rule: Uuid, month: MonthKey) -> Decimal {
        self.by_rule.get(&(month, rule)).copied().unwrap_or(Decimal::ZERO)
    }

    /// Rubles still to be earned this month under the rule's and the account's ceilings.
    pub fn room(&self, rule: Option<Uuid>, account: Option<Uuid>, month: MonthKey) -> Option<Decimal> {
        let mut room = None;
        if let Some(rule) = rule
            && let Some(cap) = self.caps.cap_of_rule(rule)
        {
            room = Some((cap.decimal() - self.earned_rule(rule, month)).max(Decimal::ZERO));
        }
        if let Some(account) = account
            && let Some(cap) = self.caps.cap_of_account(account)
        {
            let left = (cap.decimal() - self.earned_account(account, month)).max(Decimal::ZERO);
            room = Some(room.map_or(left, |r: Decimal| r.min(left)));
        }
        room
    }

    fn take(amount: Decimal, book: &mut HashMap<(MonthKey, Uuid), Decimal>, slot: (MonthKey, Uuid)) {
        let current = book.get(&slot).copied().unwrap_or(Decimal::ZERO);
        book.insert(slot, (current - amount).max(Decimal::ZERO));
    }

    /// The expectation as the ceilings leave it, and the month's tally moved on.
    pub fn admit(
        &mut self,
        expectation: &CashbackExpectation,
        month: MonthKey,
        account: Option<Uuid>,
    ) -> CashbackExpectation {
        let rubles = expectation.rubles.decimal();
        if rubles <= Decimal::ZERO {
            // A refund: the room comes back, the figure stays.
            if let Some(account) = account {
                Self::take(-rubles, &mut self.by_account, (month, account));
            }
            let total: Decimal = expectation.by_rule.values().copied().sum();
            if !total.is_zero() {
                for (rule, share) in &expectation.by_rule {
                    Self::take(div(mul(-rubles, *share), total), &mut self.by_rule, (month, *rule));
                }
            }
            return expectation.clone();
        }
        if !matches!(expectation.source, CashbackSource::Rules(_)) {
            if let Some(account) = account {
                *self.by_account.entry((month, account)).or_default() += rubles;
            }
            return expectation.clone();
        }
        let total: Decimal = expectation.by_rule.values().copied().sum();
        let mut allowed: BTreeMap<Uuid, Decimal> = BTreeMap::new();
        if total > Decimal::ZERO {
            for (rule, share) in &expectation.by_rule {
                let mut part = div(mul(rubles, *share), total);
                if let Some(cap) = self.caps.cap_of_rule(*rule) {
                    part = part.min((cap.decimal() - self.earned_rule(*rule, month)).max(Decimal::ZERO));
                }
                allowed.insert(*rule, part.max(Decimal::ZERO));
            }
        }
        let mut kept: Decimal = if total > Decimal::ZERO { allowed.values().copied().sum() } else { rubles };
        if let Some(account) = account
            && let Some(cap) = self.caps.cap_of_account(account)
        {
            let left = (cap.decimal() - self.earned_account(account, month)).max(Decimal::ZERO);
            if kept > left {
                let factor = if kept.is_zero() { Decimal::ZERO } else { div(left, kept) };
                for value in allowed.values_mut() {
                    *value = mul(*value, factor);
                }
                kept = left;
            }
        }
        // To the kopeck, down: a ceiling is never passed by a rounding.
        let kept_rubles = decimal_math::round_with(kept, 2, RoundingMode::Down);
        for (rule, part) in &allowed {
            *self.by_rule.entry((month, *rule)).or_default() += *part;
        }
        if let Some(account) = account {
            *self.by_account.entry((month, account)).or_default() += kept_rubles;
        }
        if kept_rubles >= rubles {
            return expectation.clone();
        }
        let mut result = expectation.clone();
        result.rubles = AmountE4::from_decimal(kept_rubles).unwrap_or(AmountE4::ZERO);
        let money = &expectation.money;
        if money.currency == CurrencyCode::rub() {
            result.money = Money::new(result.rubles, CurrencyCode::rub());
        } else {
            let scaled =
                decimal_math::round_with(div(mul(money.amount.decimal(), kept_rubles), rubles), 2, RoundingMode::Down);
            result.money = Money::new(AmountE4::from_decimal(scaled).unwrap_or(AmountE4::ZERO), money.currency.clone());
        }
        result.by_rule = allowed.into_iter().map(|(k, v)| (k, div(mul(v, money.amount.decimal()), rubles))).collect();
        result
    }
}

impl CashbackMath {
    /// The expectations of `entries` with the monthly ceilings applied, by operation id, the
    /// entries taken in the order they were made.
    pub fn capped_expectations(
        entries: &[TransactionEntry],
        holder: &dyn Fn(&TransactionEntry) -> Option<CashbackHolder>,
        book: &CashbackRuleBook,
        caps: &CashbackCaps,
        tree: &CategoryTree,
        calendar: &CalendarContext,
        refunded: &dyn Fn(Uuid) -> AmountE4,
    ) -> HashMap<Uuid, CashbackExpectation> {
        let mut tracker = CashbackCapTracker::new(caps.clone());
        let mut result = HashMap::new();
        let mut ordered: Vec<&TransactionEntry> = entries.iter().collect();
        ordered.sort_by(|l, r| {
            l.transaction
                .occurred_at
                .cmp(&r.transaction.occurred_at)
                .then_with(|| l.transaction.id.cmp(&r.transaction.id))
        });
        for entry in ordered {
            let held = holder(entry);
            let Some(expectation) = Self::expected(entry, held, book, tree, calendar, refunded) else { continue };
            let transaction = &entry.transaction;
            let month = calendar.day_of_transaction(transaction).month_key();
            let account = held.and_then(|h| book.account(h)).or(transaction.payment_method_id);
            let value = if caps.is_empty() { expectation } else { tracker.admit(&expectation, month, account) };
            result.insert(transaction.id, value);
        }
        result
    }
}
