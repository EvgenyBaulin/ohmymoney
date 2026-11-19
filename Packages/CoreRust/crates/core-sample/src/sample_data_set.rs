//! Port of CoreSample/SampleDataGenerator.swift.

use std::collections::BTreeMap;

use core_kit::model::{
    AccountGroup, AllocationRule, Asset, AssetValuation, BalanceKey, Bank, CashbackRule, Category, CustomCurrency,
    Debt, DebtCost, DebtEntry, DebtInstalmentStep, Event, ExpectedIncome, Goal, PaymentCard, PaymentMethod, Person,
    Place, Rate, ReconciledBalance, Reconciliation, ReimbursementLink, ScheduledPayment, Template, TransactionEntry,
    Transfer,
};
use core_kit::{AmountE4, CalendarContext, DateOnly, Instant, Uuid};

use crate::sample_expectations::SampleExpectations;
use crate::sample_history_writer::SampleHistoryWriter;

/// Everything the sample generator produces in one run: the starter category tree, the
/// dictionaries, a plausible history built on top of them, and the answers that history is known
/// to have. The Debug menu, the analytics tests, the performance suite and screenshots all consume
/// this same shape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SampleDataSet {
    pub categories: Vec<Category>,
    pub people: Vec<Person>,
    pub places: Vec<Place>,
    pub payment_methods: Vec<PaymentMethod>,
    pub events: Vec<Event>,
    pub templates: Vec<Template>,
    pub goals: Vec<Goal>,
    pub debts: Vec<Debt>,
    /// The journals of the debts: the opening lines and one line per payment.
    pub debt_entries: Vec<DebtEntry>,
    /// Oldest first. A few are soft-deleted, the way the app deletes.
    pub entries: Vec<TransactionEntry>,
    /// The links of the reimbursements to the parts they closed, in rubles.
    pub links: Vec<ReimbursementLink>,
    /// The income category whose money is cashback — what `analytics.cashbackCategoryId` points
    /// at.
    pub cashback_category_id: Uuid,
    /// The first and the last day of the history.
    pub first_day: DateOnly,
    pub last_day: DateOnly,
    pub expectations: SampleExpectations,

    // What the accounts add (`with_accounts`); the history alone leaves all of it empty.
    /// The groups the accounts are filed under.
    pub account_groups: Vec<AccountGroup>,
    /// Money moved between the accounts, oldest first.
    pub transfers: Vec<Transfer>,
    /// The counts of the accounts, oldest first, and the balances each counted, in that order.
    pub reconciliations: Vec<Reconciliation>,
    pub reconciled_balances: Vec<ReconciledBalance>,
    /// Settings the rows point at or depend on, by their keys in the `settings` table.
    pub settings: BTreeMap<String, String>,
    /// Scheduled payments due once, added to the planning (`planning`).
    pub one_off_payments: Vec<ScheduledPayment>,
    /// The money on every account and currency once the whole history has happened, as the
    /// accounts layer kept it while it wrote — never read back through a rule of the app.
    pub account_expectations: BTreeMap<BalanceKey, AmountE4>,
    /// The cards of the accounts, and the cashback rules on them; none unless a layer adds them.
    pub cards: Vec<PaymentCard>,
    pub cashback_rules: Vec<CashbackRule>,
    /// The banks the accounts are filed under (`assigning_banks`); none until they are.
    pub banks: Vec<Bank>,
    /// Income expected on top of what the planning of the history expects; none unless a layer
    /// adds it.
    pub added_expected_income: Vec<ExpectedIncome>,
    /// The things valued by hand and their valuations, oldest first for each.
    pub assets: Vec<Asset>,
    pub asset_valuations: Vec<AssetValuation>,
    /// What else the loans cost, and the sums of dues typed from a bank's app.
    pub debt_costs: Vec<DebtCost>,
    pub debt_instalments: Vec<DebtInstalmentStep>,
    /// How the owner allocates an income.
    pub allocation_rules: Vec<AllocationRule>,
    /// Currencies outside the Bank of Russia list and their rates typed by hand, oldest first.
    pub custom_currencies: Vec<CustomCurrency>,
    pub rates: Vec<Rate>,
}

/// Builds a plausible, entirely fictional history from a fixed seed, so the same seed always
/// reproduces the same dataset byte for byte — the same one the Swift core draws: no real names,
/// no real places and nothing from the owner's own data ever needs to touch a test, the Debug menu
/// or a screenshot. Next to the data it returns `SampleExpectations`, the known answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleDataGenerator {
    seed: u64,
}

impl SampleDataGenerator {
    /// The large set of the performance suite and of `make sample-large`: at this density 24
    /// months come to about 20 000 operations.
    pub const LARGE_SET_MONTHS: i64 = 24;
    pub const LARGE_SET_DENSITY: i64 = 15;

    pub fn new(seed: u64) -> Self {
        SampleDataGenerator { seed }
    }

    /// Generates `months` calendar months of history, from the 1st of the starting month through
    /// `ending_on` inclusive, in the given interface language ("en" or "ru").
    ///
    /// `density` is how many times a day the everyday life of the history is lived: 1 gives about
    /// 70 operations a month, `LARGE_SET_DENSITY` about 870. `now` is the moment a set ending
    /// today is made: the last day's operations then all fall before it.
    pub fn generate(
        &self,
        months: i64,
        ending_on: DateOnly,
        now: Option<Instant>,
        calendar: &CalendarContext,
        language: &str,
        density: i64,
    ) -> SampleDataSet {
        assert!(months > 0, "sample history needs at least one month");
        assert!(density > 0, "sample history needs a positive density");
        let mut start_month = ending_on.month_key();
        for _ in 1..months {
            start_month = start_month.previous();
        }
        SampleHistoryWriter::new(self.seed, start_month.first_day(), ending_on, now, calendar, language, density)
            .write()
    }
}

/// Whole days between two calendar days, rounded to the nearest whole day.
pub fn days_between(start: DateOnly, end: DateOnly, calendar: &CalendarContext) -> i64 {
    let millis = calendar.start_of_day(end).millis_since(calendar.start_of_day(start));
    let day = 86_400_000;
    if millis >= 0 { (millis + day / 2) / day } else { -((-millis + day / 2) / day) }
}
