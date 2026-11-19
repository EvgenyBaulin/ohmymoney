//! Port of CoreAccounting/Accounts/AccountRules.swift.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use core_kit::kit::day_rates::DayRates;
use core_kit::kit::text;
use core_kit::model::{AccountGroup, BalanceKey, PaymentMethod, RateSource, TransactionDraft, TransactionEntry};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Uuid};

use crate::accounts::account_balances::AccountBalances;
use crate::collation::compare_case_insensitive;
use crate::refund_rules::RefundRules;

/// What is wrong with an account about to be saved.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AccountIssue {
    EmptyName,
    /// Another account is called that, or has it among its other names.
    NameTaken,
    /// A currency is listed twice.
    DuplicateCurrency,
    /// A currency of the account is not switched on.
    CurrencyNotEnabled(CurrencyCode),
    /// The currency is taken off the account while money is on it.
    RemovesCurrencyWithMoney(CurrencyCode),
    /// Into the archive with money still on it.
    ArchivesWithMoney,
    /// The main account goes into the archive: another becomes main first.
    ArchivesMain,
    /// The last live account goes into the archive.
    ArchivesLastLiveAccount,
    /// The main account in a group left out of the summary.
    MainInExcludedGroup,
}

/// What is wrong with a group about to be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountGroupIssue {
    EmptyName,
    /// The group holds the main account and is being left out of the summary.
    HoldsMain,
}

/// What becomes of «Списано со счёта» when an operation is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LegOutcome {
    /// The account holds the operation's currency: nothing is charged apart.
    Cleared,
    /// Worked out again from the rates; the amount is `None` when a rate is missing.
    Prefilled,
    /// Nothing it depends on changed.
    Kept,
    /// The figure was typed from the statement and is kept although the operation changed.
    KeptTyped,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LegEdit {
    pub outcome: LegOutcome,
    pub currency: Option<CurrencyCode>,
    pub amount: Option<AmountE4>,
}

impl LegEdit {
    pub fn new(outcome: LegOutcome, currency: Option<CurrencyCode>, amount: Option<AmountE4>) -> Self {
        LegEdit { outcome, currency, amount }
    }
}

/// A section of the sidebar: a group and its accounts, or the accounts of no group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSection {
    pub group: Option<AccountGroup>,
    pub accounts: Vec<PaymentMethod>,
}

/// The rules of the accounts that do not need the database: their order, their sections in the
/// sidebar, which account and currency a new operation takes, what an account charges for an
/// operation in a currency it does not hold, and what may be saved.
///
/// Names are ordered case-insensitively (`collation`); the locale of the Swift side has no
/// counterpart here.
pub struct AccountRules;

impl AccountRules {
    /// The order of every menu and list of accounts: the main account first, then by the place
    /// the owner dragged them to and by name.
    pub fn ordered(accounts: &[PaymentMethod], include_archived: bool) -> Vec<PaymentMethod> {
        let mut list: Vec<PaymentMethod> =
            accounts.iter().filter(|a| include_archived || !a.archived).cloned().collect();
        list.sort_by(Self::precedes);
        list
    }

    /// The sections of the sidebar, live accounts and groups only: the section of the main
    /// account first, then the other sections in the summary, the groups left out last.
    pub fn sidebar_sections(accounts: &[PaymentMethod], groups: &[AccountGroup]) -> Vec<AccountSection> {
        let live_groups: Vec<&AccountGroup> = groups.iter().filter(|g| !g.archived).collect();
        let known: HashSet<Uuid> = live_groups.iter().map(|g| g.id).collect();
        let live = Self::ordered(accounts, false);
        let members = |group: Option<Uuid>| -> Vec<PaymentMethod> {
            live.iter()
                .filter(|account| match account.group_id {
                    Some(id) if known.contains(&id) => Some(id) == group,
                    _ => group.is_none(),
                })
                .cloned()
                .collect()
        };
        let mut sorted_groups = live_groups.clone();
        sorted_groups.sort_by(|l, r| Self::group_order(l, r));
        let main_group = live
            .iter()
            .find(|a| a.is_default)
            .and_then(|main| main.group_id.and_then(|id| live_groups.iter().find(|g| g.id == id).copied()));
        let mut sections = Vec::new();
        let loose = members(None);
        if let Some(main_group) = main_group {
            sections.push(AccountSection { group: Some(main_group.clone()), accounts: members(Some(main_group.id)) });
            if !loose.is_empty() {
                sections.push(AccountSection { group: None, accounts: loose });
            }
        } else if !loose.is_empty() {
            sections.push(AccountSection { group: None, accounts: loose });
        }
        let main_id = main_group.map(|g| g.id);
        for in_summary in [true, false] {
            for group in sorted_groups.iter().filter(|g| g.in_summary == in_summary && Some(g.id) != main_id) {
                sections.push(AccountSection { group: Some((*group).clone()), accounts: members(Some(group.id)) });
            }
        }
        sections
    }

    /// «Сортировать по алфавиту»: every place the owner dragged to is forgotten.
    pub fn alphabetized(accounts: &[PaymentMethod]) -> Vec<PaymentMethod> {
        accounts.iter().map(|a| PaymentMethod { sort: 0, ..a.clone() }).collect()
    }

    /// `accounts` in the order shown, the one with `id` moved to `index`, every account numbered
    /// 1…n in the new order.
    pub fn reordered(accounts: &[PaymentMethod], id: Uuid, index: i64) -> Vec<PaymentMethod> {
        let mut list = accounts.to_vec();
        if let Some(from) = list.iter().position(|a| a.id == id) {
            let moved = list.remove(from);
            let at = (index.max(0) as usize).min(list.len());
            list.insert(at, moved);
        }
        for (position, account) in list.iter_mut().enumerate() {
            account.sort = position as i64 + 1;
        }
        list
    }

    /// The place of a new account: after every other once the owner has dragged them.
    pub fn sort_for_new_account(accounts: &[PaymentMethod]) -> i64 {
        let highest = accounts.iter().map(|a| a.sort).max().unwrap_or(0);
        if highest > 0 { highest + 1 } else { 0 }
    }

    /// The account to become main when the main one leaves: the live account with the most live
    /// operations, by name where they are equal.
    pub fn main_hand_over_candidate(
        leaving: Uuid,
        accounts: &[PaymentMethod],
        live_operations: &HashMap<Uuid, i64>,
    ) -> Option<Uuid> {
        accounts
            .iter()
            .filter(|a| !a.archived && a.id != leaving)
            .min_by(|l, r| {
                let lc = live_operations.get(&l.id).copied().unwrap_or(0);
                let rc = live_operations.get(&r.id).copied().unwrap_or(0);
                rc.cmp(&lc).then_with(|| l.name.cmp(&r.name)).then_with(|| l.id.cmp(&r.id))
            })
            .map(|a| a.id)
    }

    /// The account of a new operation: typed, else the open account screen, else the last at
    /// the place, else the main account.
    pub fn account_for_new_operation(
        typed: Option<Uuid>,
        open_account_screen: Option<Uuid>,
        last_at_place: Option<Uuid>,
        main: Option<Uuid>,
    ) -> Option<Uuid> {
        typed.or(open_account_screen).or(last_at_place).or(main)
    }

    /// The currency of a new operation: typed; else the main currency of an account the owner
    /// chose; else the default currency.
    pub fn currency_for_new_operation(
        typed: Option<CurrencyCode>,
        chosen_account: Option<&PaymentMethod>,
        default_currency: CurrencyCode,
    ) -> CurrencyCode {
        typed.or_else(|| chosen_account.map(|a| a.main_currency())).unwrap_or(default_currency)
    }

    /// The currency the account is charged in for an operation in `currency`: its main currency
    /// when it does not hold that one; `None` when it does.
    pub fn leg_currency(currency: &CurrencyCode, account: &PaymentMethod) -> Option<CurrencyCode> {
        if account.holds(currency) { None } else { Some(account.main_currency()) }
    }

    /// `amount` in another currency through rubles, with one rounding: amount × from ÷ to.
    pub fn cross_convert(amount: AmountE4, from_per_unit: Decimal, to_per_unit: Decimal) -> Option<AmountE4> {
        if from_per_unit <= Decimal::ZERO || to_per_unit <= Decimal::ZERO {
            return None;
        }
        let value = amount.decimal().checked_mul(from_per_unit)?.checked_div(to_per_unit)?;
        AmountE4::from_decimal(value).ok()
    }

    /// What the account is charged for an operation of `amount` in `currency`, as the bank would
    /// show it — to prefill «Списано со счёта». `rate` is the operation's rubles for one unit;
    /// without one, the rate of `day`.
    pub fn prefill_leg(
        amount: AmountE4,
        currency: &CurrencyCode,
        rate: Option<Decimal>,
        day: DateOnly,
        account: &PaymentMethod,
        rates: &DayRates,
    ) -> Option<AmountE4> {
        let leg = Self::leg_currency(currency, account)?;
        Self::prefill(amount, currency, rate, day, &leg, rates)
    }

    /// The prefill in the currency `leg`, whatever the account.
    pub(crate) fn prefill(
        amount: AmountE4,
        currency: &CurrencyCode,
        rate: Option<Decimal>,
        day: DateOnly,
        leg: &CurrencyCode,
        rates: &DayRates,
    ) -> Option<AmountE4> {
        let own = if *currency == CurrencyCode::rub() {
            Some(Decimal::ONE)
        } else {
            rate.or_else(|| rates.per_unit(currency, day))
        };
        let own = own.filter(|o| *o > Decimal::ZERO)?;
        if *leg == CurrencyCode::rub() {
            return amount.decimal().checked_mul(own).and_then(|v| AmountE4::from_decimal(v).ok());
        }
        let target = rates.per_unit(leg, day)?;
        Self::cross_convert(amount, own, target)
    }

    /// «Списано со счёта» after an operation is edited (`before` → `after`, on `account`).
    pub fn leg_after_edit(
        before: &TransactionEntry,
        after: &TransactionDraft,
        account: &PaymentMethod,
        rates: &DayRates,
        calendar: &CalendarContext,
    ) -> LegEdit {
        let Some(leg) = Self::leg_currency(&after.currency, account) else {
            return LegEdit::new(LegOutcome::Cleared, None, None);
        };
        let old = &before.transaction;
        let old_day = calendar.day_of_transaction(old);
        // An edit that leaves the moment where it was keeps the zone it was recorded in.
        let new_day = if after.occurred_at == old.occurred_at { old_day } else { calendar.day_of(after.occurred_at) };
        let was_refund = RefundRules::takes_back(before);
        let is_refund = RefundRules::takes_back_draft(after);
        let rate_changed =
            !is_refund && old.currency == after.currency && after.rate.is_some() && after.rate != old.rate;
        let changed = old.currency != after.currency
            || old.amount_e4 != after.amount
            || old_day != new_day
            || old.payment_method_id != after.payment_method_id
            || rate_changed;
        if !changed {
            return LegEdit::new(LegOutcome::Kept, old.account_currency.clone(), old.account_amount_e4);
        }
        let refill_rate = if is_refund {
            None
        } else if after.currency == old.currency {
            after.rate.or(old.rate)
        } else {
            after.rate
        };
        let refill = LegEdit::new(
            LegOutcome::Prefilled,
            Some(leg.clone()),
            Self::prefill(after.amount, &after.currency, refill_rate, new_day, &leg, rates),
        );
        let (Some(stored_currency), Some(stored)) = (old.account_currency.clone(), old.account_amount_e4) else {
            return refill;
        };
        if stored_currency != leg {
            return refill;
        }
        if rate_changed && stored_currency == CurrencyCode::rub() {
            return refill;
        }
        let typed = if stored_currency == CurrencyCode::rub() && !was_refund {
            old.rate_source == Some(RateSource::Manual)
        } else {
            let original = Self::prefill(
                old.amount_e4,
                &old.currency,
                if was_refund { None } else { old.rate },
                old_day,
                &stored_currency,
                rates,
            );
            original != Some(stored)
        };
        if typed { LegEdit::new(LegOutcome::KeptTyped, Some(leg), Some(stored)) } else { refill }
    }

    /// What is wrong with `account` about to be saved over `previous` (`None` for a new one).
    pub fn validate(
        account: &PaymentMethod,
        previous: Option<&PaymentMethod>,
        balances: &AccountBalances,
        enabled: &[CurrencyCode],
        others: &[PaymentMethod],
        groups: &[AccountGroup],
    ) -> Vec<AccountIssue> {
        let mut issues = Vec::new();
        let name = Self::folded(&account.name);
        if name.is_empty() {
            issues.push(AccountIssue::EmptyName);
        }
        let rivals: Vec<&PaymentMethod> = others.iter().filter(|o| o.id != account.id).collect();
        if !account.archived
            && !name.is_empty()
            && rivals.iter().any(|r| {
                !r.archived && (Self::folded(&r.name) == name || r.aliases.iter().any(|a| Self::folded(a) == name))
            })
        {
            issues.push(AccountIssue::NameTaken);
        }
        let mut listed = vec![account.main_currency()];
        listed.extend(account.other_currencies.iter().cloned());
        let unique: HashSet<&CurrencyCode> = listed.iter().collect();
        if unique.len() != listed.len() {
            issues.push(AccountIssue::DuplicateCurrency);
        }
        for currency in account.currencies() {
            if !enabled.contains(&currency) {
                issues.push(AccountIssue::CurrencyNotEnabled(currency));
            }
        }
        if let Some(previous) = previous {
            for currency in previous.currencies() {
                if account.holds(&currency) {
                    continue;
                }
                let key = BalanceKey::new(account.id, currency.clone());
                if Self::has_money(&key, balances) {
                    issues.push(AccountIssue::RemovesCurrencyWithMoney(currency));
                }
            }
            if account.archived && !previous.archived {
                let mut keys: Vec<BalanceKey> =
                    previous.currencies().into_iter().map(|c| BalanceKey::new(account.id, c)).collect();
                keys.extend(balances.keys().iter().filter(|k| k.account_id == account.id).cloned());
                if keys.iter().any(|k| Self::has_money(k, balances)) {
                    issues.push(AccountIssue::ArchivesWithMoney);
                }
                if previous.is_default || account.is_default {
                    issues.push(AccountIssue::ArchivesMain);
                }
                if !rivals.iter().any(|r| !r.archived) {
                    issues.push(AccountIssue::ArchivesLastLiveAccount);
                }
            }
        }
        if account.is_default
            && let Some(group_id) = account.group_id
            && groups.iter().find(|g| g.id == group_id).is_some_and(|g| !g.in_summary)
        {
            issues.push(AccountIssue::MainInExcludedGroup);
        }
        issues
    }

    /// The account whose name `name` would clash with, for the account `account` about to take
    /// it; `true` when the clash is by another name.
    pub fn rival<'a>(name: &str, account: Uuid, accounts: &'a [PaymentMethod]) -> Option<(&'a PaymentMethod, bool)> {
        let folded = Self::folded(name);
        if folded.is_empty() {
            return None;
        }
        let others: Vec<&PaymentMethod> = accounts.iter().filter(|a| a.id != account).collect();
        if let Some(named) = others.iter().find(|a| Self::folded(&a.name) == folded) {
            return Some((named, false));
        }
        others.iter().find(|a| a.aliases.iter().any(|x| Self::folded(x) == folded)).map(|a| (*a, true))
    }

    /// What is wrong with `group` about to be saved.
    pub fn validate_group(group: &AccountGroup, accounts: &[PaymentMethod]) -> Vec<AccountGroupIssue> {
        let mut issues = Vec::new();
        if text::trimmed(&group.name).is_empty() {
            issues.push(AccountGroupIssue::EmptyName);
        }
        if !group.in_summary && accounts.iter().any(|a| a.is_default && !a.archived && a.group_id == Some(group.id)) {
            issues.push(AccountGroupIssue::HoldsMain);
        }
        issues
    }

    /// Money is on the key: a balance that is not zero now or ahead, or movements on a key never
    /// counted.
    pub(crate) fn has_money(key: &BalanceKey, balances: &AccountBalances) -> bool {
        if let Some(amount) = balances.balance_ahead(key) {
            return !amount.is_zero() || !balances.balance(key, balances.now()).unwrap_or_default().is_zero();
        }
        balances.has_history(key)
    }

    pub fn precedes(left: &PaymentMethod, right: &PaymentMethod) -> Ordering {
        let left_main = left.is_default && !left.archived;
        let right_main = right.is_default && !right.archived;
        if left_main != right_main {
            return if left_main { Ordering::Less } else { Ordering::Greater };
        }
        left.sort
            .cmp(&right.sort)
            .then_with(|| compare_case_insensitive(&left.name, &right.name))
            .then_with(|| left.id.cmp(&right.id))
    }

    /// The order of the groups: the place the owner dragged them to, then the name, then the id.
    pub fn group_order(left: &AccountGroup, right: &AccountGroup) -> Ordering {
        left.sort
            .cmp(&right.sort)
            .then_with(|| compare_case_insensitive(&left.name, &right.name))
            .then_with(|| left.id.cmp(&right.id))
    }

    pub fn group_precedes(left: &AccountGroup, right: &AccountGroup) -> bool {
        Self::group_order(left, right) == Ordering::Less
    }

    /// A name as the entry line reads it: case, «ё» against «е» and the spaces around do not count.
    fn folded(name: &str) -> String {
        text::trimmed(name).to_lowercase().chars().map(|c| if c == 'ё' { 'е' } else { c }).collect()
    }
}
