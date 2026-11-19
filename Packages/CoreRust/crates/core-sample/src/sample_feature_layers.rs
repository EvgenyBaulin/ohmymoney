//! Port of CoreSample/SampleFeatureLayers.swift.

use std::collections::HashMap;

use core_kit::model::{
    BalanceKey, Category, CategoryKind, PaymentMethod, Quality, QualitySource, Transaction, TransactionEntry,
    TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, DateOnly, Instant, Uuid};

use crate::sample_accounts::fnv1a;
use crate::sample_data_set::SampleDataSet;
use crate::sample_planning::StarterCategories;
use crate::seeded_random::SeededRandom;

impl SampleDataSet {
    /// The history with its accounts (`with_accounts`) and every layer that comes after them: the
    /// cards of the accounts and their cashback, the planning of an event, a goal's plan and an
    /// expected salary, an archived place and a one-day event, a credit card below zero with a
    /// later count whose difference follows the books, an education loan beside a savings account
    /// that earns interest, a car and a brokerage account valued by hand, a credit card of
    /// «Т-Банк» with an instalment plan, an early repayment and a pledge, and the rules of
    /// allocation with self-employment and a currency of the owner's own — what `make sample` and
    /// `make demo` open on.
    ///
    /// Each layer draws from random streams of its own (`seed` mixed with the layer's tag, then
    /// with what the row is and its day), so the history and the accounts under them keep every
    /// draw. `demo` adds a payment due a few days ago and not paid. Applied once: a set that
    /// already has cards comes back as it is.
    pub fn with_every_feature(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
        demo: bool,
    ) -> SampleDataSet {
        let accounts = self.with_accounts(seed, calendar, language, now);
        if !accounts.cards.is_empty() {
            return accounts;
        }
        accounts
            .with_layers_through_the_capital(seed, calendar, language, now, demo)
            .with_credit_layer(seed, calendar, language, now)
            .with_allocation_layer(seed, calendar, language, now)
    }

    /// The layers from the cards through the capital, on a set that has its accounts: what the
    /// layers of credit and allocation are written on.
    pub fn with_layers_through_the_capital(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
        demo: bool,
    ) -> SampleDataSet {
        self.with_layers_through_the_loan_and_savings(seed, calendar, language, now, demo)
            .with_capital_layer(seed, calendar, language, now)
    }

    /// The layers from the cards through the education loan and the savings account, on a set
    /// that has its accounts: what the capital layer is written on.
    pub fn with_layers_through_the_loan_and_savings(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
        demo: bool,
    ) -> SampleDataSet {
        self.with_layers_through_the_counts(seed, calendar, language, now, demo)
            .with_loan_and_savings_layer(seed, calendar, language, now)
    }

    /// The layers from the cards through the later count, on a set that has its accounts: what
    /// every layer after them is written on.
    pub fn with_layers_through_the_counts(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
        demo: bool,
    ) -> SampleDataSet {
        self.with_cards(seed, calendar, language, now)
            .with_planning_layer(seed, calendar, language, now, demo)
            .with_references_layer(seed, calendar, language, now)
            .with_counts_layer(seed, calendar, language, now)
    }

    /// A layer's purchase joins the set: the operation, in time order after what the set already
    /// has at its moment; the spending of its month in the known answers; the money of its account
    /// at the end.
    pub(crate) fn add(&mut self, entry: TransactionEntry, calendar: &CalendarContext, counts_as_spending: bool) {
        let month = calendar.day_of(entry.transaction.occurred_at).month_key();
        if counts_as_spending {
            let by_id = self.categories_by_id();
            for part in &entry.parts {
                let category = part.category_id.and_then(|id| by_id.get(&id));
                self.expectations.spend(
                    part.amount_rub_e4,
                    month,
                    category.map(|c| c.parent_id.unwrap_or(c.id)),
                    part.quality.unwrap_or(Quality::Neutral),
                );
            }
        }
        let moves_money = !entry.parts.iter().all(|p| p.goal_id.is_some());
        if moves_money && let Some(account) = entry.transaction.payment_method_id {
            let key = BalanceKey { account_id: account, currency: entry.transaction.currency.clone() };
            let before = self.account_expectations.get(&key).copied().unwrap_or_default();
            self.account_expectations.insert(key, before - entry.transaction.amount_e4);
        }
        self.insert_in_time(entry);
    }

    /// An operation joins the set in time order after what it already has at its moment.
    pub(crate) fn insert_in_time(&mut self, entry: TransactionEntry) {
        let at = entry.transaction.occurred_at;
        let index = self.entries.iter().position(|e| e.transaction.occurred_at > at).unwrap_or(self.entries.len());
        self.entries.insert(index, entry);
    }

    /// The categories by id, the first of an id winning.
    pub(crate) fn categories_by_id(&self) -> HashMap<Uuid, Category> {
        let mut by_id = HashMap::new();
        for category in &self.categories {
            by_id.entry(category.id).or_insert_with(|| category.clone());
        }
        by_id
    }

    /// A starter category of the set by its English seed name and kind, with its parent.
    pub(crate) fn starter(&self, english: &str, kind: CategoryKind) -> Option<(Category, Option<Category>)> {
        let id = StarterCategories::new(&self.categories).id(english, kind)?;
        let category = self.categories.iter().find(|c| c.id == id)?.clone();
        let parent = category.parent_id.and_then(|parent| self.categories.iter().find(|c| c.id == parent).cloned());
        Some((category, parent))
    }

    /// The live main account.
    pub(crate) fn main_account(&self) -> Option<PaymentMethod> {
        self.payment_methods.iter().find(|m| m.is_default && !m.archived).cloned()
    }

    /// The transfers in time order, of one moment by id.
    pub(crate) fn sort_transfers(&mut self) {
        self.transfers.sort_by(|left, right| left.occurred_at.cmp(&right.occurred_at).then(left.id.cmp(&right.id)));
    }

    /// The money of one account and currency at the end moved by `amount`.
    pub(crate) fn move_expected(&mut self, key: BalanceKey, amount: AmountE4) {
        let before = self.account_expectations.get(&key).copied().unwrap_or_default();
        self.account_expectations.insert(key, before + amount);
    }
}

/// What the layers after the accounts share: their random streams, the days they may write on and
/// the moments on those days.
#[derive(Debug, Clone)]
pub(crate) struct SampleLayer {
    /// The seed of the layer's streams: the set's own, mixed with the layer's tag.
    pub(crate) seed: u64,
    pub(crate) calendar: CalendarContext,
    russian: bool,
    now: Option<Instant>,
    first_day: DateOnly,
    last_day: DateOnly,
}

/// A purchase of the layer beyond its amount, category, moment and account.
#[derive(Debug, Clone, Default)]
pub(crate) struct Purchase {
    pub(crate) note: Option<String>,
    pub(crate) place_id: Option<Uuid>,
    pub(crate) event_id: Option<Uuid>,
    pub(crate) goal_id: Option<Uuid>,
    pub(crate) written_at: Option<Instant>,
}

impl SampleLayer {
    pub(crate) fn new(
        tag: u64,
        seed: u64,
        set: &SampleDataSet,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> Self {
        SampleLayer {
            seed: seed ^ tag,
            calendar: calendar.clone(),
            russian: language.to_lowercase().starts_with("ru"),
            now,
            first_day: set.first_day,
            last_day: set.last_day,
        }
    }

    pub(crate) fn word(&self, english: &str, russian: &str) -> String {
        if self.russian { russian.to_string() } else { english.to_string() }
    }

    /// A random stream for one row, keyed by what the row is — and its day, when it has one — and
    /// not by how many rows were drawn before it.
    pub(crate) fn stream(&self, feature: &str, day: Option<DateOnly>) -> SeededRandom {
        let key = match day {
            Some(day) => format!("{feature}|{}", day.iso()),
            None => feature.to_string(),
        };
        SeededRandom::new(self.seed ^ fnv1a(&key))
    }

    /// The day `days` before the last one, while it is on or after the first day; `None` before.
    pub(crate) fn days_before_end(&self, days: i64) -> Option<DateOnly> {
        let day = self.calendar.adding_days(-days, self.last_day);
        (day >= self.first_day && day < self.last_day).then_some(day)
    }

    /// `hour:minute` of `day` in the owner's calendar, never after `now`.
    pub(crate) fn moment(&self, day: DateOnly, hour: i64, minute: i64) -> Instant {
        self.clamped(self.calendar.moment(day, hour, minute))
    }

    /// A time of day between 09:00 and 21:59, never after `now`.
    pub(crate) fn moment_on(&self, day: DateOnly, rng: &mut SeededRandom) -> Instant {
        let hour = rng.int(9, 21);
        let minute = rng.int(0, 59);
        self.moment(day, hour, minute)
    }

    pub(crate) fn clamped(&self, instant: Instant) -> Instant {
        match self.now {
            Some(now) => instant.min(now),
            None => instant,
        }
    }

    /// A purchase of one part in rubles on `account`, the way the entry line writes one: the
    /// category's own quality stored, the moment it was written the moment it happened unless
    /// `written_at` says it was entered later.
    pub(crate) fn purchase(
        &self,
        amount: AmountE4,
        category: &Category,
        parent: Option<&Category>,
        moment: Instant,
        account: Uuid,
        details: Purchase,
        rng: &mut SeededRandom,
    ) -> TransactionEntry {
        let id = rng.next_uuid();
        let (quality, source) = if details.goal_id.is_some() {
            (Quality::Good, QualitySource::System)
        } else {
            (category.quality.or(parent.and_then(|p| p.quality)).unwrap_or(Quality::Neutral), QualitySource::Category)
        };
        let part = TransactionPart {
            id: rng.next_uuid(),
            transaction_id: id,
            category_id: Some(category.id),
            quality: Some(quality),
            quality_source: Some(source),
            amount_e4: amount,
            amount_rub_e4: amount,
            event_id: details.event_id,
            goal_id: details.goal_id,
            ..Default::default()
        };
        let written = details.written_at.unwrap_or(moment);
        TransactionEntry {
            transaction: Transaction {
                id,
                kind: TransactionKind::Expense,
                occurred_at: moment,
                amount_e4: amount,
                amount_rub_e4: amount,
                note: details.note,
                place_id: details.place_id,
                payment_method_id: Some(account),
                created_at: written,
                updated_at: written,
                ..Default::default()
            },
            parts: vec![part],
        }
    }
}
