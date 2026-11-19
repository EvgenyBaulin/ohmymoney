//! Port of CoreSample/SamplePlanning.swift.

use std::collections::HashMap;

use core_kit::model::Quality;
use core_kit::model::{
    Budget, BudgetScope, Category, CategoryKind, ExpectedIncome, ExpectedIncomeKind, ExpectedIncomeLink, ForWhom,
    Frequency, PaymentMethodKind, PersonRelation, PlanningBook, ScheduledKind, ScheduledPayment, SubscriptionPrice,
    TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, MonthKey, Uuid};

use crate::sample_catalog::SampleCatalog;
use crate::sample_data_set::SampleDataSet;
use crate::sample_history_writer::{MOBILE, MOBILE_DAY, RENT, RENT_DAY, high_word};
use crate::seeded_random::SeededRandom;

/// The planning of a synthetic history (`SampleDataSet::planning`), so the Planning section of a
/// sample is not empty: scheduled payments and subscriptions — one with a price history and a
/// price change announced ahead, one paid for somebody who gives the money back, one yearly in
/// dollars — two monthly limits, and an expected income with its prepayment.
///
/// It is built on top of the history and never adds to it: not one operation, so the known
/// answers of the history and the golden figures stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct SamplePlanning {
    pub scheduled: Vec<ScheduledPayment>,
    /// The price history of the subscriptions, oldest first for each.
    pub prices: Vec<SubscriptionPrice>,
    pub expected: Vec<ExpectedIncome>,
    /// Income of the history tied to `expected`.
    pub expected_links: Vec<ExpectedIncomeLink>,
    pub budgets: Vec<Budget>,
}

impl SampleDataSet {
    /// The planning of this history, built from it on every call, with the payments due once and
    /// the income expected that the layers over it add after its own.
    pub fn planning(&self) -> SamplePlanning {
        let mut planning = SamplePlanning::for_set(self);
        planning.scheduled.extend(self.one_off_payments.iter().cloned());
        planning.expected.extend(self.added_expected_income.iter().cloned());
        planning
    }

    /// The planning book of a database holding this history: its planning, the journals of its
    /// debts, the counts of its accounts and the default settings.
    pub fn planning_book(&self) -> PlanningBook {
        let planning = self.planning();
        PlanningBook {
            scheduled: planning.scheduled,
            prices: planning.prices,
            expected: planning.expected,
            expected_links: planning.expected_links,
            budgets: planning.budgets,
            reconciliations: self.reconciliations.clone(),
            debt_entries: self.debt_entries.clone(),
            reconciled_balances: self.reconciled_balances.clone(),
            ..Default::default()
        }
    }
}

impl SamplePlanning {
    /// A limit whose history has no complete month to size it by.
    pub const FALLBACK_GROCERIES_LIMIT: AmountE4 = AmountE4::whole(25_000);
    pub const FALLBACK_BAD_LIMIT: AmountE4 = AmountE4::whole(5_000);
    /// The whole of the expected income; a side job of the history pays less than that.
    pub const EXPECTED_TOTAL: AmountE4 = AmountE4::whole(40_000);
    /// How far back from the last operation a side job still counts as its prepayment.
    pub const PREPAYMENT_WINDOW_DAYS: i64 = 62;

    /// The planning of a generated history, as a pure function of it: the same set — so the same
    /// seed, language and density — always gives the same rows. Ids come from a random stream of
    /// the planning's own, seeded from the first id the history drew; categories, people and
    /// cards are the set's own, found by what they are rather than by position.
    pub fn for_set(set: &SampleDataSet) -> SamplePlanning {
        let starter = StarterCategories::new(&set.categories);
        let mut rng = SeededRandom::new(Self::seed(starter.id("Groceries", CategoryKind::Expense)));
        let word = |english: &str, russian: &str| -> String {
            if starter.russian { russian.to_string() } else { english.to_string() }
        };
        let expense = |english: &str| starter.id(english, CategoryKind::Expense);
        let card = set.payment_methods.iter().find(|m| m.is_default);
        let foreign_card =
            set.payment_methods.iter().find(|m| m.kind == PaymentMethodKind::Card && !m.is_default).or(card);
        let card_id = card.map(|c| c.id);
        let last_day = set.last_day;

        let mut scheduled = Vec::new();
        let mut prices = Vec::new();
        scheduled.push(ScheduledPayment {
            id: rng.next_uuid(),
            name: word("Apartment rent", "Аренда квартиры"),
            kind: ScheduledKind::Bill,
            amount_e4: RENT,
            category_id: expense("Rent"),
            payment_method_id: card_id,
            day: Some(RENT_DAY),
            next_date: Some(Self::monthly(RENT_DAY, last_day, false)),
            remind_days_before: Some(3),
            ..Default::default()
        });
        scheduled.push(ScheduledPayment {
            id: rng.next_uuid(),
            name: word("Mobile plan", "Мобильная связь"),
            kind: ScheduledKind::Bill,
            amount_e4: MOBILE,
            category_id: expense("Mobile"),
            payment_method_id: card_id,
            day: Some(MOBILE_DAY),
            next_date: Some(Self::monthly(MOBILE_DAY, last_day, false)),
            ..Default::default()
        });

        let days = Self::days();
        let cloud_due = days.adding_days(rng.int(2, 6), last_day);
        let cloud = ScheduledPayment {
            id: rng.next_uuid(),
            name: word("Cloud storage", "Облачное хранилище"),
            kind: ScheduledKind::Subscription,
            amount_e4: AmountE4::whole(149),
            category_id: expense("Cloud"),
            payment_method_id: card_id,
            day: Some(cloud_due.day),
            next_date: Some(cloud_due),
            ..Default::default()
        };
        scheduled.push(cloud.clone());
        let raised = cloud_due.month_key().previous().previous().previous();
        prices.push(SubscriptionPrice {
            id: rng.next_uuid(),
            payment_id: cloud.id,
            date: Self::clipped(cloud_due.day, raised),
            amount_e4: AmountE4::whole(199),
        });
        prices.push(SubscriptionPrice {
            id: rng.next_uuid(),
            payment_id: cloud.id,
            date: cloud_due,
            amount_e4: AmountE4::whole(249),
        });

        let relative = set.people.iter().rev().find(|p| p.relation == PersonRelation::Family);
        let music_day = rng.int(1, 28);
        scheduled.push(ScheduledPayment {
            id: rng.next_uuid(),
            name: word("Music subscription", "Подписка на музыку"),
            kind: ScheduledKind::Subscription,
            amount_e4: AmountE4::whole(299),
            category_id: expense("Subscriptions & services"),
            payment_method_id: card_id,
            for_whom: if relative.is_none() { ForWhom::Me } else { ForWhom::Family },
            for_person_id: relative.map(|p| p.id),
            reimbursable: relative.is_some(),
            debtor_person_id: relative.map(|p| p.id),
            reimbursement_amount_e4: relative.map(|_| AmountE4::whole(250)),
            reimbursement_currency: relative.map(|_| CurrencyCode::rub()),
            day: Some(music_day),
            next_date: Some(Self::monthly(music_day, last_day, true)),
            ..Default::default()
        });

        let hosting_month = rng.int(1, 12);
        let hosting_day = rng.int(1, 28);
        scheduled.push(ScheduledPayment {
            id: rng.next_uuid(),
            name: word("Domain and hosting", "Домен и хостинг"),
            kind: ScheduledKind::Subscription,
            amount_e4: AmountE4::whole(48),
            currency: CurrencyCode::usd(),
            category_id: expense("Hosting"),
            payment_method_id: foreign_card.map(|c| c.id),
            freq: Frequency::Yearly,
            day: Some(hosting_day),
            month: Some(hosting_month),
            next_date: Some(Self::yearly(hosting_month, hosting_day, last_day)),
            cancel_url: Some("https://example.com/cancel".into()),
            ..Default::default()
        });

        // Limits, sized by the complete months of the history.
        let first_month = set.first_day.month_key();
        let mut complete = Vec::new();
        let mut month = first_month;
        while month < last_day.month_key() {
            complete.push(month);
            month = month.next();
        }
        let mut budgets = Vec::new();
        if let Some(groceries) = expense("Groceries") {
            let mean = Self::mean(
                &complete
                    .iter()
                    .map(|m| {
                        set.expectations.month(*m).by_root_category.get(&Some(groceries)).copied().unwrap_or_default()
                    })
                    .collect::<Vec<_>>(),
            );
            budgets.push(Budget {
                id: rng.next_uuid(),
                scope: BudgetScope::Category,
                category_id: Some(groceries),
                amount_e4: mean.map(|m| Self::thousands(m, true)).unwrap_or(Self::FALLBACK_GROCERIES_LIMIT),
                rollover: true,
                start_month: Some(first_month),
                ..Default::default()
            });
        }
        let bad = Self::mean(
            &complete
                .iter()
                .map(|m| set.expectations.month(*m).by_quality.get(&Quality::Bad).copied().unwrap_or_default())
                .collect::<Vec<_>>(),
        );
        budgets.push(Budget {
            id: rng.next_uuid(),
            scope: BudgetScope::BadTotal,
            amount_e4: bad.map(|b| Self::thousands(b, false)).unwrap_or(Self::FALLBACK_BAD_LIMIT),
            rollover: false,
            start_month: Some(first_month),
            ..Default::default()
        });

        let side_jobs = starter.id("Side jobs", CategoryKind::Income);
        let website = ExpectedIncome {
            id: rng.next_uuid(),
            name: word("Website for a client", "Сайт для клиента"),
            category_id: side_jobs,
            kind: ExpectedIncomeKind::OneOff,
            total_e4: Self::EXPECTED_TOTAL,
            due_date: Some(days.adding_days(21, last_day)),
            parts_expected: 2,
            ..Default::default()
        };
        let mut links = Vec::new();
        if let Some(side_jobs) = side_jobs
            && let Some(prepayment) = Self::prepayment(&set.entries, side_jobs)
        {
            links.push(ExpectedIncomeLink {
                id: rng.next_uuid(),
                expected_income_id: website.id,
                transaction_id: prepayment,
            });
        }
        SamplePlanning { scheduled, prices, expected: vec![website], expected_links: links, budgets }
    }

    /// The latest live income of the history filed wholly under `category`, in rubles, less than
    /// the expected total and paid within `PREPAYMENT_WINDOW_DAYS` of the last operation. The last
    /// operation may be a deleted one: it still marks the moment the history ends.
    fn prepayment(entries: &[TransactionEntry], category: Uuid) -> Option<Uuid> {
        let latest = entries.last()?.transaction.occurred_at;
        let since = latest.adding_seconds(-Self::PREPAYMENT_WINDOW_DAYS * 86_400);
        entries
            .iter()
            .rev()
            .find(|entry| {
                let transaction = &entry.transaction;
                transaction.kind == TransactionKind::Income
                    && transaction.deleted_at.is_none()
                    && transaction.currency == CurrencyCode::rub()
                    && transaction.occurred_at >= since
                    && transaction.amount_rub_e4 < Self::EXPECTED_TOTAL
                    && !entry.parts.is_empty()
                    && entry.parts.iter().all(|p| p.category_id == Some(category))
            })
            .map(|entry| entry.transaction.id)
    }

    /// Plain day arithmetic: a calendar day moves the same in any zone, so UTC does.
    fn days() -> CalendarContext {
        CalendarContext::utc()
    }

    /// `day` (1…28, so every month has it) of the month of `last` when it falls after `last` — or
    /// on it, `including` — otherwise of the month after.
    pub fn monthly(day: i64, last: DateOnly, including: bool) -> DateOnly {
        let candidate = DateOnly::new(last.year, last.month, day);
        if candidate > last || (including && candidate == last) {
            return candidate;
        }
        let next = last.month_key().next();
        DateOnly::new(next.year, next.month, day)
    }

    /// `day` (1…28) of `month` of the year of `last` when it falls on or after `last`, otherwise
    /// of the year after.
    pub fn yearly(month: i64, day: i64, last: DateOnly) -> DateOnly {
        let candidate = DateOnly::new(last.year, month, day);
        if candidate >= last { candidate } else { DateOnly::new(last.year + 1, month, day) }
    }

    /// The day of the month, clipped to the length of `month`.
    pub fn clipped(day: i64, month: MonthKey) -> DateOnly {
        DateOnly::new(month.year, month.month, day.min(Self::days().days_in_month(month)))
    }

    /// The mean of the amounts, rounded down to stored units; `None` for none.
    pub fn mean(amounts: &[AmountE4]) -> Option<AmountE4> {
        if amounts.is_empty() {
            return None;
        }
        Some(AmountE4::new(AmountE4::sum(amounts.iter().copied()).raw / amounts.len() as i64))
    }

    /// Whole thousands of rubles, rounded up or down, and at least one.
    pub fn thousands(amount: AmountE4, up: bool) -> AmountE4 {
        let step = AmountE4::whole(1_000).raw;
        let count = if up { (amount.raw + step - 1) / step } else { amount.raw / step };
        AmountE4::new(1.max(count) * step)
    }

    /// The id of the rent payment, worked out the way the planning works it out: the history has
    /// to write its rent with a link to the payment that explains it, so both sides derive the id
    /// from the same seed rather than passing it around.
    pub fn rent_payment_id(categories: &[Category]) -> Uuid {
        Self::bill_ids(categories).0
    }

    /// The id of the mobile plan, the other bill the history pays, worked out the same way.
    pub fn mobile_payment_id(categories: &[Category]) -> Uuid {
        Self::bill_ids(categories).1
    }

    /// The first two draws of the planning's stream: the rent and the mobile plan, the order
    /// `for_set` draws them in.
    fn bill_ids(categories: &[Category]) -> (Uuid, Uuid) {
        let mut rng =
            SeededRandom::new(Self::seed(StarterCategories::new(categories).id("Groceries", CategoryKind::Expense)));
        let rent = rng.next_uuid();
        (rent, rng.next_uuid())
    }

    /// A seed of the planning's own: the first eight bytes of `anchor` mixed with a tag, so the
    /// stream is not the history's own continued.
    pub fn seed(anchor: Option<Uuid>) -> u64 {
        let tag: u64 = 0x504C_414E_4E49_4E47; // "PLANNING"
        match anchor {
            Some(anchor) => high_word(anchor) ^ tag,
            None => tag,
        }
    }
}

/// The sample's own starter categories by their English seed name and kind. Each is found by its
/// name in either language under the parent found before it, so the lookup does not depend on
/// where a category sits in the list, and a subcategory whose parent is gone is not found at all.
pub(crate) struct StarterCategories {
    found: HashMap<(CategoryKind, &'static str), Category>,
    /// The names are the Russian ones.
    pub(crate) russian: bool,
}

impl StarterCategories {
    pub(crate) fn new(categories: &[Category]) -> Self {
        let mut found: HashMap<(CategoryKind, &'static str), Category> = HashMap::new();
        let mut russian = false;
        for seed in SampleCatalog::category_seeds() {
            let parent_id = match seed.parent_english {
                Some(parent_english) => match found.get(&(seed.kind, parent_english)) {
                    Some(parent) => Some(parent.id),
                    None => continue,
                },
                None => None,
            };
            let matched = categories.iter().find(|category| {
                category.kind == seed.kind
                    && category.parent_id == parent_id
                    && (category.name == seed.english || category.name == seed.russian)
            });
            let Some(matched) = matched else { continue };
            if matched.name != seed.english {
                russian = true;
            }
            found.insert((seed.kind, seed.english), matched.clone());
        }
        StarterCategories { found, russian }
    }

    pub(crate) fn id(&self, english: &str, kind: CategoryKind) -> Option<Uuid> {
        self.found.iter().find(|((k, e), _)| *k == kind && *e == english).map(|(_, c)| c.id)
    }
}
