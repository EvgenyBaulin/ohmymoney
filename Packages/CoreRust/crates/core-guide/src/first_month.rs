//! The checklist of the first month: setting up step by step — accounts, subscriptions, limits,
//! the first count —, a task or two on its day, no more.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use core_archive::json::{self, JsonValue};
use core_kit::DateOnly;

use crate::catalog_macros::*;
use crate::guide_model::{GuideHint, GuideText};
use crate::guide_progress::{Decoded, Undecodable, decode_bool, decode_string, decode_strings, member, strings_json};
use crate::guide_targets;

/// What the first month checks, counted from the data as it is: never from a «Готово» button.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct FirstMonthFacts {
    /// The setup of the accounts was finished (or skipped for good): there is something to count
    /// money on.
    pub accounts_ready: bool,
    /// Operations typed by hand.
    pub operations: i64,
    /// Days with entry (`HabitEntryDays`).
    pub entry_days: i64,
    /// Scheduled payments and subscriptions.
    pub scheduled_payments: i64,
    /// Limits of categories.
    pub limits: i64,
    pub goals: i64,
    /// Counts of the accounts — the setup's starting balances are not a count.
    pub counts: i64,
}

/// What makes a task of the first month done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FirstMonthCondition {
    AccountsReady,
    Operations(i64),
    EntryDays(i64),
    ScheduledPayment,
    Limit,
    Goal,
    Counts(i64),
}

impl FirstMonthCondition {
    pub fn is_met(&self, facts: &FirstMonthFacts) -> bool {
        match *self {
            FirstMonthCondition::AccountsReady => facts.accounts_ready,
            FirstMonthCondition::Operations(count) => facts.operations >= count,
            FirstMonthCondition::EntryDays(count) => facts.entry_days >= count,
            FirstMonthCondition::ScheduledPayment => facts.scheduled_payments > 0,
            FirstMonthCondition::Limit => facts.limits > 0,
            FirstMonthCondition::Goal => facts.goals > 0,
            FirstMonthCondition::Counts(count) => facts.counts >= count,
        }
    }
}

/// One task of the first month: on which day of the month it comes, what to do, where to press
/// («Показать, где» walks the hints as a task of the tutorial does) and what makes it done.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FirstMonthTask {
    pub id: String,
    /// The day of the first month it comes on, counted from 1.
    pub day: i64,
    pub title: GuideText,
    /// Why: one sentence.
    pub why: GuideText,
    pub hints: Vec<GuideHint>,
    pub done: FirstMonthCondition,
}

/// The checklist of the first month. Kept in the guide's memory on the device
/// (`FirstMonthProgress`), never in the database.
pub struct FirstMonth;

impl FirstMonth {
    /// How long the checklist lasts.
    pub const LENGTH: i64 = 30;

    pub fn tasks() -> &'static Vec<FirstMonthTask> {
        static VALUE: LazyLock<Vec<FirstMonthTask>> = LazyLock::new(|| {
            vec![
                month_task!(
      id: "month.accounts", day: 1,
      title: t("Заведите счета и их остатки", "Add your accounts and their balances"),
      why: t(
        "От остатков считаются «Всего», «Можно тратить» и прогноз.",
        "«Total», «Free to spend» and the forecast start from the balances."),
      hints: vec![
        hint!(
          target: guide_targets::SETTINGS_ACCOUNTS,
          text: t("Настройки → Счета", "Settings → Accounts"),
          why: t(
            "Банк, счёт, карта и остаток на сегодня.", "Bank, account, card and today's balance."),
          keys: "⌘,")
      ],
      done: FirstMonthCondition::AccountsReady),
                month_task!(
      id: "month.firstOperation", day: 1,
      title: t("Запишите первую трату", "Write down your first expense"),
      why: t(
        "Одна строка — сумма и пара слов, остальное приложение поймёт само.",
        "One line: the amount and a word or two; the app reads the rest."),
      hints: vec![
        hint!(
          target: guide_targets::ENTRY_LINE,
          text: t("Строка ввода внизу окна", "The entry line at the bottom of the window"),
          keys: "⌘N", gesture: t("Коснитесь «+»", "Tap «+»"), advances_on_click: false)
      ],
      done: FirstMonthCondition::Operations(1)),
                month_task!(
      id: "month.subscriptions", day: 2,
      title: t(
        "Добавьте подписки и регулярные платежи", "Add subscriptions and regular payments"),
      why: t(
        "Приложение напомнит о них и учтёт их в свободной сумме.",
        "The app reminds you of them and keeps them in the free sum."),
      hints: vec![
        hint!(
          target: guide_targets::PLANNING_ADD_PAYMENT,
          text: t("«Планирование» → «Добавить платёж»", "Planning → Add payment"),
          keys: "⌘3")
      ],
      done: FirstMonthCondition::ScheduledPayment),
                month_task!(
      id: "month.threeDays", day: 3,
      title: t("Записывайте траты три дня", "Write down your spending for three days"),
      why: t(
        "Привычка складывается из коротких дней: пара строк вечером — уже учёт.",
        "A habit is made of short days: a couple of lines in the evening is already bookkeeping."),
      done: FirstMonthCondition::EntryDays(3)),
                month_task!(
      id: "month.limit", day: 5,
      title: t("Поставьте лимит на одну категорию", "Set a limit on one category"),
      why: t(
        "Начните с той, где траты удивляют чаще всего.",
        "Start with the one that surprises you most."),
      hints: vec![
        hint!(
          target: guide_targets::SIDEBAR_PLANNING,
          text: t("«Планирование» → «Лимиты»", "Planning → Limits"), keys: "⌘3")
      ],
      done: FirstMonthCondition::Limit),
                month_task!(
      id: "month.firstCount", day: 7,
      title: t("Сделайте первую сверку", "Make your first count"),
      why: t(
        "Сверка сравнивает деньги на счетах с тем, что записано, и показывает разницу.",
        "A count lays the money on the accounts against what is written and shows the difference."),
      hints: vec![
        hint!(
          target: guide_targets::TOOLBAR_RECONCILE,
          text: t("«Вид» → «Сверка» (⌥⌘R)", "View → Count (⌥⌘R)"))
      ],
      done: FirstMonthCondition::Counts(1)),
                month_task!(
      id: "month.goal", day: 10,
      title: t("Заведите цель", "Start a goal"),
      why: t(
        "Цель с заметкой «Зачем коплю» помогает не тратить отложенное.",
        "A goal with a note on why you save helps keep what is put aside."),
      hints: vec![
        hint!(
          target: guide_targets::PLANNING_ADD_GOAL,
          text: t("«Планирование» → «Новая цель»", "Planning → New goal"), keys: "⌘3")
      ],
      done: FirstMonthCondition::Goal),
                month_task!(
      id: "month.twoWeeks", day: 14,
      title: t("Две недели записей", "Two weeks of entries"),
      why: t(
        "Десять дней с записями — и «Аналитика» начинает рассказывать о ваших тратах.",
        "Ten days with entries, and Analytics starts telling about your spending."),
      done: FirstMonthCondition::EntryDays(10)),
                month_task!(
      id: "month.secondCount", day: 28,
      title: t("Сверка в конце месяца", "A count at the end of the month"),
      why: t(
        "Вторая сверка покажет, сколько трат прошло мимо записей.",
        "The second count shows how much spending went unwritten."),
      hints: vec![
        hint!(
          target: guide_targets::TOOLBAR_RECONCILE,
          text: t("«Вид» → «Сверка» (⌥⌘R)", "View → Count (⌥⌘R)"))
      ],
      done: FirstMonthCondition::Counts(2)),
            ]
        });
        &VALUE
    }

    /// The day of the first month `today` is, counted from 1 on the day it started; `None` before
    /// the start and after the month.
    pub fn day_index(start: DateOnly, today: DateOnly) -> Option<i64> {
        let days = Self::day_number(today) - Self::day_number(start) + 1;
        (1..=Self::LENGTH).contains(&days).then_some(days)
    }

    /// Days since 1970-01-01 (H. Hinnant's `days_from_civil`) of the fields as they are, with the
    /// integer division of Swift (toward zero).
    pub fn day_number(date: DateOnly) -> i64 {
        let shifted_year = if date.month <= 2 { date.year - 1 } else { date.year };
        let era = (if shifted_year >= 0 { shifted_year } else { shifted_year - 399 }) / 400;
        let year_of_era = shifted_year - era * 400;
        let shifted_month = if date.month > 2 { date.month - 3 } else { date.month + 9 };
        let day_of_year = (153 * shifted_month + 2) / 5 + date.day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    /// The tasks that have come by `today`, not done: the ones the card shows. Nothing outside the
    /// month.
    pub fn open(
        start: DateOnly,
        today: DateOnly,
        facts: &FirstMonthFacts,
        done: &BTreeSet<String>,
    ) -> Vec<FirstMonthTask> {
        let Some(index) = Self::day_index(start, today) else { return Vec::new() };
        Self::tasks()
            .iter()
            .filter(|task| task.day <= index && !done.contains(&task.id) && !task.done.is_met(facts))
            .cloned()
            .collect()
    }

    /// «4 из 9».
    pub fn progress(facts: &FirstMonthFacts, done: &BTreeSet<String>) -> (usize, usize) {
        let tasks = Self::tasks();
        (tasks.iter().filter(|task| done.contains(&task.id) || task.done.is_met(facts)).count(), tasks.len())
    }
}

/// The memory of the first month on the device: the day it started, the tasks found done (done
/// stays done) and whether the owner put the card away. Kept as one value in the settings of the
/// device; a field added later must decode as absent.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FirstMonthProgress {
    pub start: DateOnly,
    pub done: BTreeSet<String>,
    pub hidden: bool,
}

impl FirstMonthProgress {
    pub fn new(start: DateOnly) -> FirstMonthProgress {
        FirstMonthProgress { start, done: BTreeSet::new(), hidden: false }
    }

    /// Marks the tasks the facts show done; returns the ids found just now.
    pub fn record(&mut self, facts: &FirstMonthFacts) -> Vec<String> {
        let mut fresh = Vec::new();
        for task in FirstMonth::tasks() {
            if !self.done.contains(&task.id) && task.done.is_met(facts) {
                self.done.insert(task.id.clone());
                fresh.push(task.id.clone());
            }
        }
        fresh
    }

    /// The card shows: within the month, not put away, and something left to do by today.
    pub fn shows(&self, today: DateOnly, facts: &FirstMonthFacts) -> bool {
        !self.hidden && !FirstMonth::open(self.start, today, facts, &self.done).is_empty()
    }

    /// The memory as JSON, keys sorted and the done tasks in order.
    pub fn encoded(&self) -> String {
        json::compact(&JsonValue::object(vec![
            ("start", JsonValue::string(&self.start.iso())),
            ("done", strings_json(&self.done)),
            ("hidden", JsonValue::Bool(self.hidden)),
        ]))
        .replace('/', "\\/")
    }

    /// The memory of a stored text, as the Swift core reads it; `None` for a text it would refuse.
    pub fn decoded(bytes: &[u8]) -> Option<FirstMonthProgress> {
        let document = json::parse(bytes)?;
        let read = || -> Decoded<FirstMonthProgress> {
            Ok(FirstMonthProgress {
                start: DateOnly::from_iso(&decode_string(member(&document, "start")?)?).ok_or(Undecodable)?,
                done: decode_strings(member(&document, "done")?)?,
                hidden: decode_bool(member(&document, "hidden")?)?,
            })
        };
        read().ok()
    }
}
