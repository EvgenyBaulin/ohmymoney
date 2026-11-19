//! Port of CoreAnalytics/Dataset.swift — the part the ledger is made of. The settings and books
//! the other analytics read (planning, anomalies, tags, rules, assets…) join it with them.

use std::collections::HashMap;

use core_kit::Uuid;
use core_kit::model::{
    AccountGroup, AnomalySensitivity, Category, Debt, Event, Goal, PaymentCard, PaymentMethod, Person, Place,
    ReimbursementLink, TransactionEntry, Transfer,
};

/// Settings the calculations read. They live in the `settings` table; the app passes them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyticsSettings {
    /// The income category whose money is cashback (`analytics.cashbackCategoryId`).
    pub cashback_category_id: Option<Uuid>,
    pub anomaly_sensitivity: AnomalySensitivity,
}

impl Default for AnalyticsSettings {
    fn default() -> Self {
        AnalyticsSettings { cashback_category_id: None, anomaly_sensitivity: AnomalySensitivity::Normal }
    }
}

impl AnalyticsSettings {
    pub const CASHBACK_CATEGORY_KEY: &'static str = "analytics.cashbackCategoryId";
    pub const ANOMALY_SENSITIVITY_KEY: &'static str = "analytics.anomalySensitivity";
}

/// One consistent snapshot of everything the numbers are made of. Reference books come with
/// their archived rows and debts with the closed ones; deleted operations may be present — the
/// calculations skip them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dataset {
    pub entries: Vec<TransactionEntry>,
    pub links: Vec<ReimbursementLink>,
    pub categories: Vec<Category>,
    pub people: Vec<Person>,
    pub places: Vec<Place>,
    pub events: Vec<Event>,
    pub payment_methods: Vec<PaymentMethod>,
    /// The debts the owner has, closed ones included; deleted ones are in `deleted_debts`.
    pub debts: Vec<Debt>,
    pub goals: Vec<Goal>,
    pub settings: AnalyticsSettings,
    /// Money moved between accounts, oldest first: never income, never spending.
    pub transfers: Vec<Transfer>,
    /// The groups of the accounts, archived ones included, in the owner's order.
    pub account_groups: Vec<AccountGroup>,
    /// Grows with every change, so a result cached for one version is never shown for another.
    pub version: i64,
    /// The cards of the accounts, archived ones included, in the owner's order.
    pub cards: Vec<PaymentCard>,
    /// The debts the owner deleted: still there for the operations that point at them.
    pub deleted_debts: Vec<Debt>,
}

impl Dataset {
    /// The snapshot with these operations written over it. The version moves on.
    pub fn upserting(&self, written: &[TransactionEntry]) -> Dataset {
        if written.is_empty() {
            return self.clone();
        }
        let mut copy = self.clone();
        let mut index: HashMap<Uuid, usize> = HashMap::new();
        for (position, entry) in copy.entries.iter().enumerate() {
            index.insert(entry.id(), position);
        }
        for entry in written {
            if let Some(position) = index.get(&entry.id()) {
                copy.entries[*position] = entry.clone();
            } else {
                index.insert(entry.id(), copy.entries.len());
                copy.entries.push(entry.clone());
            }
        }
        copy.version = copy.version.wrapping_add(1);
        copy
    }

    /// The snapshot without these operations. Their reimbursement links stay.
    pub fn removing(&self, ids: &[Uuid]) -> Dataset {
        if ids.is_empty() {
            return self.clone();
        }
        let mut copy = self.clone();
        copy.entries.retain(|e| !ids.contains(&e.id()));
        copy.version = copy.version.wrapping_add(1);
        copy
    }

    /// Every debt an operation or a journal line may name, deleted ones included.
    pub fn debts_by_id(&self) -> HashMap<Uuid, Debt> {
        let mut map = HashMap::new();
        for debt in self.debts.iter().chain(&self.deleted_debts) {
            map.entry(debt.id).or_insert_with(|| debt.clone());
        }
        map
    }
}
