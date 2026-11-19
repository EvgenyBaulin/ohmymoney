//! Port of CoreKit/Model/Accounts.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// One balance of one account: money is kept per account and currency, never converted.
/// Ordered by account, then by currency code — by the text of the id, so the order is the same
/// on every platform.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceKey {
    pub account_id: Uuid,
    pub currency: CurrencyCode,
}

/// A group of accounts («Россия», «Казахстан»). An account is in one group at most.
///
/// A group out of the summary (`inSummary == false`) keeps the money of its accounts out of the
/// total, the free sum and the figures of the planning, and shows it apart with its own total;
/// the income and the spending of those accounts still count everywhere.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountGroup {
    pub id: Uuid,
    pub name: String,
    pub in_summary: bool,
    /// The place the owner dragged it to; equal values fall back to the name.
    pub sort: i64,
    pub archived: bool,
}

impl Default for AccountGroup {
    fn default() -> Self {
        AccountGroup { id: Uuid::new_v4(), name: Default::default(), in_summary: true, sort: 0, archived: false }
    }
}

/// Money moved from one account and currency to another (`transfers`): never income, never
/// spending. An exchange inside one account is a transfer between two of its currencies. In
/// one currency the amount sent is the amount received; a cut the bank takes is a fee, an
/// ordinary expense that points back here by `external_id` `transfer:<id>:fee`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub id: Uuid,
    pub occurred_at: Instant,
    pub from_account_id: Uuid,
    pub from_currency: CurrencyCode,
    pub from_amount_e4: AmountE4,
    pub to_account_id: Uuid,
    pub to_currency: CurrencyCode,
    pub to_amount_e4: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub created_at: Instant,
    pub updated_at: Instant,
    /// What wrote the transfer, when the app did: `alloc:<income>:<uuid>` — the allocation of an
    /// income. Unique among transfers; `nil` — the owner wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    /// When the money arrived, if later than it was sent: until then it is on its way. `nil` —
    /// it arrived when it was sent, as every transfer did before this field. Nothing moves a
    /// balance by it yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrived_at: Option<Instant>,
    /// The zone the transfer was recorded in (`transfers.time_zone`), as an operation keeps its
    /// own: its day is the day of `occurredAt` there. `nil` — Moscow, as every transfer written
    /// before the zone was kept (`CalendarContext.day(of:)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_zone_id: Option<String>,
}

impl Default for Transfer {
    fn default() -> Self {
        Transfer {
            id: Uuid::new_v4(),
            occurred_at: Default::default(),
            from_account_id: Default::default(),
            from_currency: Default::default(),
            from_amount_e4: Default::default(),
            to_account_id: Default::default(),
            to_currency: Default::default(),
            to_amount_e4: Default::default(),
            note: None,
            created_at: Instant::now(),
            updated_at: Instant::now(),
            external_id: None,
            arrived_at: None,
            time_zone_id: None,
        }
    }
}

/// The setup of the accounts, whole: the accounts and groups, which one is main, and the
/// balances the owner counted — the first reconciliation of each of them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSetupPlan {
    pub accounts: Vec<PaymentMethod>,
    pub groups: Vec<AccountGroup>,
    pub main_account_id: Uuid,
    pub opening_balances: BTreeMap<BalanceKey, AmountE4>,
    /// What the balances were expected to be, for the keys a reconciliation has already
    /// anchored: those counts are not starting points, and their difference is shown.
    pub expected: BTreeMap<BalanceKey, AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_currency: Option<CurrencyCode>,
    pub at: Instant,
    /// The cards the accounts start with, written after the accounts.
    pub cards: Vec<PaymentCard>,
    /// The banks the accounts are filed under, written before the accounts.
    pub banks: Vec<Bank>,
}

impl Default for AccountSetupPlan {
    fn default() -> Self {
        AccountSetupPlan {
            accounts: Default::default(),
            groups: Vec::new(),
            main_account_id: Default::default(),
            opening_balances: BTreeMap::new(),
            expected: BTreeMap::new(),
            default_currency: None,
            at: Default::default(),
            cards: Vec::new(),
            banks: Vec::new(),
        }
    }
}

/// One account merged into another, worked out before anything is written: the target with
/// the currencies of both and the main flag passed on, the transfers between the two that
/// cannot survive the merge, and the balances the merged account starts from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountMergePlan {
    pub source_id: Uuid,
    pub target: PaymentMethod,
    /// Transfers between the two accounts in one currency: after the merge they would be a
    /// transfer from an account to itself.
    pub deleted_transfer_ids: Vec<Uuid>,
    /// The balances the target starts from after the merge, each at its moment (`moments`):
    /// what it held at a real count, never a count of the merge's own.
    pub opening: BTreeMap<BalanceKey, AmountE4>,
    /// The moment of the merge: a balance the owner typed in the merge dialog is counted then.
    pub at: Instant,
    /// The keys of the source that were counted, set to zero right after its latest count: its
    /// money now lives in the target, and bringing the source back from the archive must not
    /// count it twice.
    pub source_zero: Vec<BalanceKey>,
    /// The moment each key of `opening` and `sourceZero` is counted at: the latest real count
    /// it rests on, so the merge is no count of its own. A key not here is counted at `at`.
    pub moments: BTreeMap<BalanceKey, Instant>,
}

impl Default for AccountMergePlan {
    fn default() -> Self {
        AccountMergePlan {
            source_id: Default::default(),
            target: Default::default(),
            deleted_transfer_ids: Vec::new(),
            opening: BTreeMap::new(),
            at: Default::default(),
            source_zero: Vec::new(),
            moments: BTreeMap::new(),
        }
    }
}

/// The balances written at one moment: one opening count each.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MomentCounts {
    pub at: Instant,
    /// The target's balances first, then the source's zeros, each in key order.
    pub counts: Vec<(BalanceKey, AmountE4)>,
}

impl BalanceKey {
    pub fn new(account_id: Uuid, currency: CurrencyCode) -> Self {
        BalanceKey { account_id, currency }
    }
}

// The order of keys is the order of their `uuidString`, then of the currency code: the bytes of
// a UUID sort as its hexadecimal capitals do, so the derived order is that order.

impl Transfer {
    pub fn from(&self) -> BalanceKey {
        BalanceKey::new(self.from_account_id, self.from_currency.clone())
    }

    pub fn to(&self) -> BalanceKey {
        BalanceKey::new(self.to_account_id, self.to_currency.clone())
    }

    pub fn is_exchange(&self) -> bool {
        self.from_currency != self.to_currency
    }

    /// What one unit of the source came to on the target; `None` for a transfer of nothing.
    pub fn implied_rate(&self) -> Option<Decimal> {
        if self.from_amount_e4.is_zero() {
            return None;
        }
        self.to_amount_e4.decimal().checked_div(self.from_amount_e4.decimal())
    }
}

impl AccountMergePlan {
    /// The counts the merge writes, one group per moment, in the order of the moments.
    pub fn counts_by_moment(&self) -> Vec<MomentCounts> {
        let mut rows: Vec<(Instant, BalanceKey, AmountE4)> = Vec::new();
        for (key, amount) in &self.opening {
            rows.push((self.moments.get(key).copied().unwrap_or(self.at), key.clone(), *amount));
        }
        let mut zeros = self.source_zero.clone();
        zeros.sort();
        for key in zeros {
            if !self.opening.contains_key(&key) {
                rows.push((self.moments.get(&key).copied().unwrap_or(self.at), key, AmountE4::ZERO));
            }
        }
        let instants: BTreeSet<Instant> = rows.iter().map(|row| row.0).collect();
        instants
            .into_iter()
            .map(|instant| MomentCounts {
                at: instant,
                counts: rows.iter().filter(|row| row.0 == instant).map(|row| (row.1.clone(), row.2)).collect(),
            })
            .collect()
    }

    pub fn count(&mut self, key: BalanceKey, amount: AmountE4) {
        self.opening.insert(key.clone(), amount);
        self.moments.remove(&key);
    }
}
