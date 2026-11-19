//! Port of CoreAccounting/Accounts/ArchivedMoney.swift.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use core_kit::model::{BalanceKey, PaymentMethod, Transfer};
use core_kit::{AmountE4, CurrencyCode, Instant, Uuid};

use crate::accounts::account_balances::{AccountBalances, AccountMovement, MovementSource, MovementTiming};
use crate::accounts::account_rules::AccountRules;

/// Money a change would leave on a key of an account in the archive.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArchivedLeftover {
    pub key: BalanceKey,
    /// Plus: money left on the archived key; minus: the key taken below its count.
    pub amount: AmountE4,
    /// The latest moment the change puts on this key.
    pub latest: Instant,
    /// For the whole balance of a key: what it holds now; `None` for what a change leaves.
    pub held_now: Option<AmountE4>,
    /// For what a change leaves: the moment of the last movement of the key once the change is
    /// made, or of its latest count when later; `None` for a whole balance.
    pub settle_after: Option<Instant>,
}

impl ArchivedLeftover {
    pub fn new(key: BalanceKey, amount: AmountE4, latest: Instant) -> Self {
        ArchivedLeftover { key, amount, latest, held_now: None, settle_after: None }
    }

    /// The money the question about the key names: what it holds now when that is not zero,
    /// else `amount`.
    pub fn shown_amount(&self) -> AmountE4 {
        match self.held_now {
            Some(held) if !held.is_zero() => held,
            _ => self.amount,
        }
    }
}

/// What a change leaves on archived accounts: the leftovers to move, and the keys that moved but
/// were never counted.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct ArchivedMoneyCheck {
    pub leftovers: Vec<ArchivedLeftover>,
    pub unknown: Vec<BalanceKey>,
}

/// When a leg of a settling is dated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettlingWhen {
    /// Dated in the past, right after the last movement of the archived account.
    Earlier,
    /// Dated now.
    Now,
    /// Dated with an operation typed ahead.
    Later,
}

/// One transfer of a settling, told for the question that asks where the money goes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SettlingLeg {
    pub when: SettlingWhen,
    pub at: Instant,
    /// The amount, above zero, in `currency`.
    pub amount: AmountE4,
    pub currency: CurrencyCode,
    pub from: Uuid,
    pub to: Uuid,
    /// The money comes into the archived account to pay for what is typed ahead on it.
    pub returns_to_archived: bool,
}

/// An account in the archive stays at zero: a change that would leave money on it, or take money
/// from it, is paired with a transfer between the archived key and a live account of the same
/// currency.
pub struct ArchivedMoney;

impl ArchivedMoney {
    /// What the change — `old` movements taken away, `new` ones put in — leaves on every key of an
    /// archived account among `accounts`, the non-zero ones only, in key order.
    pub fn leftovers(
        old: &[AccountMovement],
        new: &[AccountMovement],
        balances: &AccountBalances,
        accounts: &[PaymentMethod],
    ) -> ArchivedMoneyCheck {
        let archived: HashSet<Uuid> = accounts.iter().filter(|a| a.archived).map(|a| a.id).collect();
        let mut sums: BTreeMap<BalanceKey, AmountE4> = BTreeMap::new();
        let mut latest: BTreeMap<BalanceKey, Instant> = BTreeMap::new();
        let mut unknown: BTreeSet<BalanceKey> = BTreeSet::new();
        let mut add = |movement: &AccountMovement, positive: bool| {
            if !archived.contains(&movement.key.account_id) || movement.amount_e4.is_zero() {
                return;
            }
            let Some(effect) = balances.effect_after_latest_count(movement) else {
                unknown.insert(movement.key.clone());
                return;
            };
            if effect.is_zero() {
                return;
            }
            *sums.entry(movement.key.clone()).or_default() += if positive { effect } else { -effect };
            let entry = latest.entry(movement.key.clone()).or_insert(movement.at);
            *entry = (*entry).max(movement.at);
        };
        for movement in old {
            add(movement, false);
        }
        for movement in new {
            add(movement, true);
        }
        let leftovers = sums
            .iter()
            .filter(|(_, amount)| !amount.is_zero())
            .map(|(key, amount)| ArchivedLeftover {
                key: key.clone(),
                amount: *amount,
                latest: latest.get(key).copied().unwrap_or(balances.now()),
                held_now: None,
                settle_after: Self::last_moment(key, old, new, balances),
            })
            .collect();
        ArchivedMoneyCheck { leftovers, unknown: unknown.into_iter().collect() }
    }

    /// The last movement of the key once the change is made, or its latest count when later.
    fn last_moment(
        key: &BalanceKey,
        old: &[AccountMovement],
        new: &[AccountMovement],
        balances: &AccountBalances,
    ) -> Option<Instant> {
        let mut moments: Vec<Instant> =
            new.iter().filter(|m| m.key == *key).filter_map(|m| balances.last_instant(m)).collect();
        if let Some(kept) = balances.latest_instant(key, old) {
            moments.push(kept);
        }
        if let Some((_, at)) = balances.latest_anchor(key) {
            moments.push(at);
        }
        moments.into_iter().max()
    }

    /// The moment of the latest count of the live account's key that takes or gives the money of
    /// `key`, `None` while it was never counted.
    pub fn counterpart_count(counterpart: Uuid, key: &BalanceKey, balances: &AccountBalances) -> Option<Instant> {
        balances.latest_anchor(&BalanceKey::new(counterpart, key.currency.clone())).map(|(_, at)| at)
    }

    /// What archiving `account` leaves — or what an archived account still holds: every counted
    /// key with money now or ahead, in key order; a key that moved but was never counted goes to
    /// `unknown`.
    pub fn balances_to_move(account: &PaymentMethod, balances: &AccountBalances) -> ArchivedMoneyCheck {
        let mut keys: BTreeSet<BalanceKey> =
            account.currencies().into_iter().map(|c| BalanceKey::new(account.id, c)).collect();
        keys.extend(balances.keys().iter().filter(|k| k.account_id == account.id).cloned());
        let mut check = ArchivedMoneyCheck::default();
        for key in keys {
            if let Some(amount) = balances.balance_ahead(&key) {
                let now = balances.balance(&key, balances.now());
                if amount.is_zero() && now.unwrap_or_default().is_zero() {
                    continue;
                }
                check.leftovers.push(ArchivedLeftover {
                    latest: balances.moment_ahead(&key),
                    held_now: now,
                    ..ArchivedLeftover::new(key, amount, Instant::EPOCH)
                });
            } else if balances.has_history(&key) {
                check.unknown.push(key);
            }
        }
        check
    }

    /// The live accounts that hold the key's currency and can take its money, in the order of
    /// every menu. Never the archived account itself.
    pub fn counterparts(key: &BalanceKey, accounts: &[PaymentMethod]) -> Vec<PaymentMethod> {
        let live: Vec<PaymentMethod> = accounts
            .iter()
            .filter(|a| !a.archived && a.id != key.account_id && a.holds(&key.currency))
            .cloned()
            .collect();
        AccountRules::ordered(&live, false)
    }

    /// The transfer that brings the key back to zero, dated a second after the key's last
    /// movement, after the counterpart's latest count too.
    pub fn settling_transfer(
        leftover: &ArchivedLeftover,
        counterpart: Uuid,
        counterpart_counted_at: Option<Instant>,
        now: Instant,
        note: Option<&str>,
        id: Uuid,
    ) -> Transfer {
        Self::transfer(
            leftover.amount,
            &leftover.key,
            counterpart,
            Self::settling_moment(leftover, counterpart_counted_at, now),
            now,
            note,
            id,
        )
    }

    /// The moment `settling_transfer` dates its transfer.
    pub(crate) fn settling_moment(
        leftover: &ArchivedLeftover,
        counterpart_counted_at: Option<Instant>,
        now: Instant,
    ) -> Instant {
        let Some(mut after) = leftover.settle_after else { return now.max(leftover.latest) };
        if let Some(counted) = counterpart_counted_at
            && counted > after
        {
            after = counted;
        }
        let next = after.adding_seconds(1);
        if after <= now { next.min(now) } else { next }
    }

    /// The transfers that keep the key at zero from now on: one for what a change leaves; for a
    /// whole balance what it holds now dated `now` and the rest dated with the latest movement.
    pub fn settling_transfers(
        leftover: &ArchivedLeftover,
        counterpart: Uuid,
        counterpart_counted_at: Option<Instant>,
        now: Instant,
        note: Option<&str>,
        ids: &mut dyn FnMut() -> Uuid,
    ) -> Vec<Transfer> {
        let later = now.max(leftover.latest);
        let Some(held) = leftover.held_now.filter(|_| later > now) else {
            return vec![Self::settling_transfer(leftover, counterpart, counterpart_counted_at, now, note, ids())];
        };
        let mut legs: Vec<(AmountE4, Instant)> = Vec::new();
        if !held.is_zero() {
            legs.push((held, now));
        }
        let rest = leftover.amount - held;
        if !rest.is_zero() {
            legs.push((rest, later));
        }
        legs.into_iter()
            .map(|(amount, at)| Self::transfer(amount, &leftover.key, counterpart, at, now, note, ids()))
            .collect()
    }

    /// The transfers of a settling told one by one, in the order given.
    pub fn legs(transfers: &[Transfer], archived: Uuid, now: Instant) -> Vec<SettlingLeg> {
        transfers
            .iter()
            .map(|t| SettlingLeg {
                when: if t.occurred_at > now {
                    SettlingWhen::Later
                } else if t.occurred_at < now {
                    SettlingWhen::Earlier
                } else {
                    SettlingWhen::Now
                },
                at: t.occurred_at,
                amount: t.from_amount_e4,
                currency: t.from_currency.clone(),
                from: t.from_account_id,
                to: t.to_account_id,
                returns_to_archived: t.to_account_id == archived,
            })
            .collect()
    }

    /// `amount` between the key and `counterpart`: plus leaves the key, minus comes to it.
    fn transfer(
        amount: AmountE4,
        key: &BalanceKey,
        counterpart: Uuid,
        moment: Instant,
        now: Instant,
        note: Option<&str>,
        id: Uuid,
    ) -> Transfer {
        let other = BalanceKey::new(counterpart, key.currency.clone());
        let (from, to) = if amount.raw > 0 { (key.clone(), other) } else { (other, key.clone()) };
        Transfer {
            id,
            occurred_at: moment,
            from_account_id: from.account_id,
            from_currency: from.currency,
            from_amount_e4: amount.magnitude(),
            to_account_id: to.account_id,
            to_currency: to.currency,
            to_amount_e4: amount.magnitude(),
            note: note.map(str::to_string),
            created_at: now,
            updated_at: now,
            ..Default::default()
        }
    }

    /// The two legs of a transfer as the balances see them.
    pub fn movements(transfer: &Transfer) -> Vec<AccountMovement> {
        vec![
            AccountMovement::new(
                transfer.from(),
                transfer.occurred_at,
                -transfer.from_amount_e4,
                MovementSource::TransferOut(transfer.id),
            ),
            AccountMovement::new(
                transfer.to(),
                transfer.occurred_at,
                transfer.to_amount_e4,
                MovementSource::TransferIn(transfer.id),
            ),
        ]
    }
}

impl AccountBalances {
    /// What `movement` does to its key's balance from its latest count on: its whole amount when
    /// after that count; zero at or before it, and for a journal line dated only by the count's
    /// day or not dated. `None` when the key was never counted.
    pub fn effect_after_latest_count(&self, movement: &AccountMovement) -> Option<AmountE4> {
        let (_, at) = self.latest_anchor(&movement.key)?;
        match movement.timing {
            MovementTiming::Undated => return Some(AmountE4::ZERO),
            MovementTiming::Day(day) => {
                if day == self.day(at) {
                    return Some(AmountE4::ZERO);
                }
            }
            MovementTiming::Moment => {}
        }
        Some(if movement.at > at { movement.amount_e4 } else { AmountE4::ZERO })
    }
}
