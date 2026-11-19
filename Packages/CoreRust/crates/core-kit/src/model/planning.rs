//! Port of CoreKit/Model/Planning.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A bill or a subscription that comes back on a schedule (`scheduled_payments`). `nextDate`
/// is the next due date not yet paid or skipped; `nil` once the schedule is over.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledPayment {
    pub id: Uuid,
    pub name: String,
    pub kind: ScheduledKind,
    /// In `currency`; for a subscription the price as of today when there is no price history.
    pub amount_e4: AmountE4,
    pub currency: CurrencyCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method_id: Option<Uuid>,
    pub for_whom: ForWhom,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_person_id: Option<Uuid>,
    /// Paid for somebody who gives the money back (a subscription for someone else).
    pub reimbursable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debtor_person_id: Option<Uuid>,
    /// How much that person gives back, which may differ from what I pay; `nil` — all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reimbursement_amount_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reimbursement_currency: Option<CurrencyCode>,
    pub freq: Frequency,
    /// Every `interval` weeks, months or years; at least 1.
    pub interval: i64,
    /// Day of the month (monthly, yearly) or weekday 1…7, Monday first (weekly).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<i64>,
    /// Month 1…12 of a yearly payment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_date: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_date: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial_end: Option<DateOnly>,
    #[serde(rename = "cancelURL", default, skip_serializing_if = "Option::is_none")]
    pub cancel_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind_days_before: Option<i64>,
    pub active: bool,
    /// The card it is paid with, a card of `paymentMethodId`; `nil` — the account itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<Uuid>,
    /// The event whose budget its due dates up to the event's end belong to; `nil` — none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<Uuid>,
}

impl Default for ScheduledPayment {
    fn default() -> Self {
        ScheduledPayment {
            id: Uuid::new_v4(),
            name: Default::default(),
            kind: ScheduledKind::Bill,
            amount_e4: Default::default(),
            currency: CurrencyCode::rub(),
            category_id: None,
            payment_method_id: None,
            for_whom: ForWhom::Me,
            for_person_id: None,
            reimbursable: false,
            debtor_person_id: None,
            reimbursement_amount_e4: None,
            reimbursement_currency: None,
            freq: Frequency::Monthly,
            interval: 1,
            day: None,
            month: None,
            next_date: None,
            end_date: None,
            trial_end: None,
            cancel_url: None,
            remind_days_before: None,
            active: true,
            card_id: None,
            event_id: None,
        }
    }
}

/// A price of a subscription from `date` on (`subscription_prices`), in the payment's
/// currency. A date in the future announces a change.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionPrice {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub date: DateOnly,
    pub amount_e4: AmountE4,
}

impl Default for SubscriptionPrice {
    fn default() -> Self {
        SubscriptionPrice {
            id: Uuid::new_v4(),
            payment_id: Default::default(),
            date: Default::default(),
            amount_e4: Default::default(),
        }
    }
}

/// Money I expect (`expected_income`): once, in parts (a prepayment and the rest), or on a
/// schedule (monthly help in parts).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedIncome {
    pub id: Uuid,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<Uuid>,
    pub kind: ExpectedIncomeKind,
    /// The whole amount — of the one-off income, or of one occurrence of a recurring one.
    pub total_e4: AmountE4,
    pub currency: CurrencyCode,
    /// When it is due (one-off), or the first due date (recurring).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freq: Option<Frequency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<i64>,
    pub parts_expected: i64,
    pub closed: bool,
    /// The account the money is to come to; `nil` — the account of the latest income received
    /// for it, else the main account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method_id: Option<Uuid>,
    /// A dividend or a coupon of a holding; `nil` is an ordinary expected income.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payout_kind: Option<PayoutKind>,
    /// The holding (an asset of kind `investment`) the money comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<Uuid>,
}

impl Default for ExpectedIncome {
    fn default() -> Self {
        ExpectedIncome {
            id: Uuid::new_v4(),
            name: Default::default(),
            category_id: None,
            person_id: None,
            kind: ExpectedIncomeKind::OneOff,
            total_e4: Default::default(),
            currency: CurrencyCode::rub(),
            due_date: None,
            freq: None,
            day: None,
            parts_expected: 1,
            closed: false,
            payment_method_id: None,
            payout_kind: None,
            asset_id: None,
        }
    }
}

/// A received income tied to what was expected (`expected_income_links`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedIncomeLink {
    pub id: Uuid,
    pub expected_income_id: Uuid,
    pub transaction_id: Uuid,
}

impl Default for ExpectedIncomeLink {
    fn default() -> Self {
        ExpectedIncomeLink {
            id: Uuid::new_v4(),
            expected_income_id: Default::default(),
            transaction_id: Default::default(),
        }
    }
}

/// The answer to «не пришёл?» for one due date of a recurring expected income
/// (`expected_income_dues`): that due alone is skipped, or expected on another day; the
/// recurrence itself and every other due stay as they are.
///
/// `due` is the day the recurrence puts the due on, not the day it was moved to: it names the
/// due whatever answer it holds, so a second answer rewrites the same row. The id is made from
/// the income and that day (`id(incomeId:due:)`), so two devices answering for the same due
/// write one row of the exchange, not two that the pair's uniqueness would refuse.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedIncomeDue {
    pub id: Uuid,
    pub expected_income_id: Uuid,
    /// The due as the recurrence puts it.
    pub due: DateOnly,
    /// The day the money is expected instead; `nil` — the due is skipped, nothing is expected
    /// for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<DateOnly>,
}

impl Default for ExpectedIncomeDue {
    fn default() -> Self {
        ExpectedIncomeDue {
            id: Default::default(),
            expected_income_id: Default::default(),
            due: Default::default(),
            moved_to: None,
        }
    }
}

/// A monthly limit (`budgets`), in rubles: on a category or subcategory, on bad spending,
/// or on a «for whom» value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    pub id: Uuid,
    pub scope: BudgetScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_whom: Option<ForWhom>,
    pub amount_e4: AmountE4,
    pub rollover: bool,
    /// The month the limit started; the rollover counts from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_month: Option<MonthKey>,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            id: Uuid::new_v4(),
            scope: Default::default(),
            category_id: None,
            for_whom: None,
            amount_e4: Default::default(),
            rollover: false,
            start_month: None,
        }
    }
}

/// One currency of a reconciliation typed by currency, with the rate it was counted at.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationAmount {
    pub currency: CurrencyCode,
    pub amount_e4: AmountE4,
    /// Rubles per one unit; `nil` for rubles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rub_per_unit: Option<Decimal>,
    pub rub_e4: AmountE4,
}

impl Default for ReconciliationAmount {
    fn default() -> Self {
        ReconciliationAmount {
            currency: Default::default(),
            amount_e4: Default::default(),
            rub_per_unit: Default::default(),
            rub_e4: Default::default(),
        }
    }
}

string_enum! {
    /// What a reconciliation counted.
    pub enum ReconciliationKind {
        /// One total in rubles, as reconciliations were made before accounts: kept as history, it
        /// anchors no balance.
        Total = "total",
        /// The sheet of every account and currency; its counts are in `ReconciledBalance`.
        Accounts = "accounts",
        /// Starting balances given outside the sheet: the setup of the accounts, a new account, a
        /// merge.
        Opening = "opening",
    }
}

string_enum! {
    /// Where the starting balances of an `.opening` came from — for the words of the history only;
    /// nothing is computed from it. Openings written before it was kept have none.
    pub enum ReconciliationOrigin {
        /// The setup of the accounts.
        Setup = "setup",
        /// The balance given with a new account.
        Account = "account",
        /// A merge of two accounts.
        Merge = "merge",
    }
}

/// «How much money do I have in total» at a moment (`reconciliations`). The first one is the
/// starting point; each next one compares the actual total with the expected.
///
/// One of `kind` `.accounts` or `.opening` counts accounts one by one
/// (`ReconciledBalance`), and its moment is required; its ruble columns are for display only.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reconciliation {
    pub id: Uuid,
    pub date: DateOnly,
    /// The instant it was made; the window of the next reconciliation starts here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconciled_at: Option<Instant>,
    pub actual_total_rub_e4: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_total_rub_e4: Option<AmountE4>,
    /// actual − expected; `nil` for the starting point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difference_e4: Option<AmountE4>,
    /// The operation that recorded the difference, if one was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_id: Option<Uuid>,
    pub breakdown: Vec<ReconciliationAmount>,
    pub kind: ReconciliationKind,
    /// Where the balances of an `.opening` came from; `nil` for every other kind, and for an
    /// opening written before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<ReconciliationOrigin>,
    /// The zone the count was made in (`reconciliations.time_zone`): the day of `reconciledAt`
    /// there is the day it anchors the balances on. `nil` — Moscow, as every count made before
    /// the zone was kept (`CalendarContext.day(ofCount:)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_zone_id: Option<String>,
}

impl Default for Reconciliation {
    fn default() -> Self {
        Reconciliation {
            id: Uuid::new_v4(),
            date: Default::default(),
            reconciled_at: None,
            actual_total_rub_e4: Default::default(),
            expected_total_rub_e4: None,
            difference_e4: None,
            transaction_id: None,
            breakdown: Vec::new(),
            kind: ReconciliationKind::Total,
            origin: None,
            time_zone_id: None,
        }
    }
}

/// One counted balance of one account in one currency, at the moment of its reconciliation
/// (`reconciliation_balances`), in that currency. The first count of a pair is its starting
/// point: nothing is compared, so it has no expected balance and no difference.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciledBalance {
    pub id: Uuid,
    pub reconciliation_id: Uuid,
    pub account_id: Uuid,
    pub currency: CurrencyCode,
    pub actual_e4: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_e4: Option<AmountE4>,
    /// actual − expected; `nil` exactly when `expectedE4` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difference_e4: Option<AmountE4>,
    /// The operation that recorded the difference, if one was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_id: Option<Uuid>,
    /// How a later count keeps its difference: `true` — one operation equal to the difference,
    /// none at zero, following the books; `false` — only the numbers follow, no operation.
    /// `nil` on a starting point, which has no difference to keep, and on a count of an opening.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records_difference: Option<bool>,
}

impl Default for ReconciledBalance {
    fn default() -> Self {
        ReconciledBalance {
            id: Uuid::new_v4(),
            reconciliation_id: Default::default(),
            account_id: Default::default(),
            currency: Default::default(),
            actual_e4: Default::default(),
            expected_e4: None,
            difference_e4: None,
            transaction_id: None,
            records_difference: None,
        }
    }
}

string_enum! {
    /// The period whose commitments the free sum holds back. Future income is never added.
    pub enum FreeMoneyHorizon {
        ThirtyDays = "thirtyDays",
        NearestIncome = "nearestIncome",
    }
}

/// Settings the planning reads, kept in `settings` under these keys and passed in by the app.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningSettings {
    /// Remind to reconcile when the last one is older than this (default 14).
    pub reconcile_every_days: i64,
    /// The target share of savings in basis points (default 1 000 = 10 %).
    pub savings_target_bp: i64,
    /// «Free to spend» keeps back what is left of this month's goal plans (default on).
    pub reserve_goal_plan: bool,
    /// «Free to spend» keeps back what is left of the budgets of the events under way and soon to
    /// come (default on); off, no budget is held back and a payment tied to an event is held back
    /// as an ordinary one.
    pub reserve_event_budgets: bool,
    /// Contributions to goals stay in the total I reconcile (default on).
    pub reconcile_includes_goal_savings: bool,
    /// Ids of reminders put off until they change (`Reminder.id`).
    pub dismissed_reminders: BTreeSet<String>,
    /// How many limits the lists of limits running out show (default 5); `nil` — all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits_top_n: Option<i64>,
    /// Ordinary operations rejected as matches and saved answers about closing a part-paid due
    /// date, kept as `<operation>:<payment>:<YYYY-MM-DD>` and
    /// `part-answer:<payment>:<YYYY-MM-DD>:<answer>` lines.
    pub scheduled_match_rejections: BTreeSet<String>,
    /// How the money put into a goal in another currency is valued (default today's rate).
    pub goal_savings_valuation: GoalSavingsValuation,
    /// Counts of a sheet the owner said record a real difference, though every count of their
    /// account and currency before them was a starting balance of zero written before such
    /// balances were told apart from counts.
    pub first_count_kept: BTreeSet<Uuid>,
    /// Per reconciliation, the answer given with «Больше не спрашивать для этой сверки»: `true`
    /// — what is entered happened before that count, `false` — after it.
    pub before_count_answers: BTreeMap<Uuid, bool>,
    /// The categories the difference of a reconciliation is written to — «Сверка» and its
    /// income twin —, as the reconciliation remembers them (`reconcileExpenseCategoryKey`,
    /// `reconcileIncomeCategoryKey`). Read with the settings, never written by them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconcile_expense_category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconcile_income_category_id: Option<Uuid>,
    /// The horizon of free money the owner chose; `None` — the standard thirty days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    free_money_horizon_choice: Option<FreeMoneyHorizon>,
}

impl Default for PlanningSettings {
    fn default() -> Self {
        PlanningSettings {
            reconcile_every_days: 14,
            savings_target_bp: 1_000,
            reserve_goal_plan: true,
            reserve_event_budgets: true,
            reconcile_includes_goal_savings: true,
            dismissed_reminders: Default::default(),
            limits_top_n: Some(5),
            scheduled_match_rejections: Default::default(),
            goal_savings_valuation: GoalSavingsValuation::Today,
            first_count_kept: Default::default(),
            before_count_answers: BTreeMap::new(),
            reconcile_expense_category_id: None,
            reconcile_income_category_id: None,
            free_money_horizon_choice: None,
        }
    }
}

string_enum! {
    /// How the money already put into a goal in another currency is counted in rubles.
    pub enum GoalSavingsValuation {
        /// At today's rate: what the money would fetch now.
        Today = "today",
        /// At the rate of each contribution's own day: the rubles it cost.
        Deposits = "deposits",
    }
}

/// Everything of planning, reconciliation and debts the snapshot carries besides the
/// operations and the dictionaries: read in the same transaction as the rest of the dataset.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanningBook {
    pub scheduled: Vec<ScheduledPayment>,
    pub prices: Vec<SubscriptionPrice>,
    pub expected: Vec<ExpectedIncome>,
    pub expected_links: Vec<ExpectedIncomeLink>,
    /// The answers given for single due dates of recurring expected incomes.
    pub expected_dues: Vec<ExpectedIncomeDue>,
    pub budgets: Vec<Budget>,
    /// Oldest first.
    pub reconciliations: Vec<Reconciliation>,
    pub debt_entries: Vec<DebtEntry>,
    pub settings: PlanningSettings,
    /// The counts of accounts, in the order of their reconciliations — by day, moment and the
    /// order they were made — and within one reconciliation in the order they were written.
    pub reconciled_balances: Vec<ReconciledBalance>,
}

impl Default for PlanningBook {
    fn default() -> Self {
        PlanningBook {
            scheduled: Vec::new(),
            prices: Vec::new(),
            expected: Vec::new(),
            expected_links: Vec::new(),
            expected_dues: Vec::new(),
            budgets: Vec::new(),
            reconciliations: Vec::new(),
            debt_entries: Vec::new(),
            settings: Default::default(),
            reconciled_balances: Vec::new(),
        }
    }
}

impl ExpectedIncomeDue {
    pub fn new(expected_income_id: Uuid, due: DateOnly, moved_to: Option<DateOnly>) -> Self {
        ExpectedIncomeDue { id: Self::id_of(expected_income_id, due), expected_income_id, due, moved_to }
    }

    /// A skipped due has nowhere it moved to.
    pub fn is_skipped(&self) -> bool {
        self.moved_to.is_none()
    }

    /// The identifier of a due, made of its income and its day, so every device writes the same.
    pub fn id_of(income_id: Uuid, due: DateOnly) -> Uuid {
        let mut bytes = *income_id.as_bytes();
        bytes[10] ^= 0xD5;
        bytes[11] ^= (due.year >> 8) as u8;
        bytes[12] ^= due.year as u8;
        bytes[13] ^= due.month as u8;
        bytes[14] ^= due.day as u8;
        bytes[15] ^= 0x5D;
        Uuid::from_bytes(bytes)
    }
}

impl ReconciledBalance {
    pub fn key(&self) -> BalanceKey {
        BalanceKey::new(self.account_id, self.currency.clone())
    }

    /// A count with nothing expected is where the balance starts.
    pub fn is_starting_point(&self) -> bool {
        self.expected_e4.is_none()
    }
}

impl PlanningSettings {
    pub const FREE_MONEY_HORIZON_KEY: &'static str = "planning.freeMoneyHorizon";
    pub const RECONCILE_EVERY_DAYS_KEY: &'static str = "planning.reconcileEveryDays";
    pub const SAVINGS_TARGET_KEY: &'static str = "planning.savingsTargetBp";
    pub const RESERVE_GOAL_PLAN_KEY: &'static str = "planning.reserveGoalPlan";
    pub const RESERVE_EVENT_BUDGETS_KEY: &'static str = "planning.reserveEventBudgets";
    pub const RECONCILE_INCLUDES_GOAL_SAVINGS_KEY: &'static str = "planning.reconcileIncludesGoalSavings";
    pub const DISMISSED_REMINDERS_KEY: &'static str = "reminders.dismissed";
    pub const RECONCILE_EXPENSE_CATEGORY_KEY: &'static str = "planning.reconcileExpenseCategory";
    pub const RECONCILE_INCOME_CATEGORY_KEY: &'static str = "planning.reconcileIncomeCategory";
    pub const LIMITS_TOP_N_KEY: &'static str = "planning.limitsTopN";
    pub const SCHEDULED_MATCH_REJECTIONS_KEY: &'static str = "planning.scheduledMatchRejections";
    pub const GOAL_SAVINGS_VALUATION_KEY: &'static str = "planning.goalSavingsValuation";
    pub const FIRST_COUNT_KEPT_KEY: &'static str = "reconcile.firstCountKept";
    pub const BEFORE_COUNT_ANSWERS_KEY: &'static str = "reconcile.beforeCountAnswers";

    pub fn free_money_horizon(&self) -> FreeMoneyHorizon {
        self.free_money_horizon_choice.unwrap_or(FreeMoneyHorizon::ThirtyDays)
    }

    pub fn set_free_money_horizon(&mut self, horizon: FreeMoneyHorizon) {
        self.free_money_horizon_choice = (horizon != FreeMoneyHorizon::ThirtyDays).then_some(horizon);
    }

    /// The categories of the counts' differences: no limit is ever set on them.
    pub fn limitless_category_ids(&self) -> BTreeSet<Uuid> {
        [self.reconcile_expense_category_id, self.reconcile_income_category_id].into_iter().flatten().collect()
    }

    /// The owner's answers «before the count» / «after the count», one `<UUID> before|after`
    /// per line.
    pub fn count_answers(stored: Option<&str>) -> BTreeMap<Uuid, bool> {
        let Some(stored) = stored else { return BTreeMap::new() };
        let is_line_break =
            |c: char| matches!(c, '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
        let mut answers = BTreeMap::new();
        for line in stored.split(is_line_break).filter(|l| !l.is_empty()) {
            let words: Vec<&str> = line.split(char::is_whitespace).filter(|w| !w.is_empty()).collect();
            if words.len() != 2 {
                continue;
            }
            let Some(id) = Uuid::parse(words[0]) else { continue };
            match words[1] {
                "before" => {
                    answers.insert(id, true);
                }
                "after" => {
                    answers.insert(id, false);
                }
                _ => {}
            }
        }
        answers
    }

    pub fn count_answers_text(answers: &BTreeMap<Uuid, bool>) -> Option<String> {
        if answers.is_empty() {
            return None;
        }
        // Sorted by the text of the identifier, which is the order of its bytes.
        Some(
            answers
                .iter()
                .map(|(id, before)| format!("{} {}", id.uuid_string(), if *before { "before" } else { "after" }))
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
}

impl PlanningBook {
    pub fn empty() -> Self {
        Self::default()
    }
}
