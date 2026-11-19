//! Port of CoreSample/SamplePlanning12.swift.

use core_accounting::cards::cards_migration::CardsMigration;
use core_kit::model::{CategoryKind, EventKind, ExpectedIncome, ExpectedIncomeKind, Frequency, ScheduledPayment};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};

use crate::sample_data_set::SampleDataSet;
use crate::sample_feature_layers::{Purchase, SampleLayer};

/// The day of the month the expected salary comes on, and how much of it.
pub const SALARY_DAY: i64 = 2;
pub const EXPECTED_SALARY: AmountE4 = AmountE4::whole(120_000);

impl SampleDataSet {
    /// The planning a set with accounts and cards adds:
    ///
    /// * a hotel paid once, tied to the coming New Year and its budget, three weeks before it, on
    ///   the main account's own card;
    /// * the plan of the history's ruble goal counted from the month before the last day, and a
    ///   deposit in that month half as big again as the plan;
    /// * the salary expected on the main account on the 2nd of every month from the next one;
    /// * with `demo`, a car inspection due three days before the last day and not paid.
    pub fn with_planning_layer(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
        demo: bool,
    ) -> SampleDataSet {
        let layer = SampleLayer::new(0x0012_914A_0000_0012, seed, self, calendar, language, now);
        let mut set = self.clone();
        let Some(main) = self.main_account() else { return set };
        let own_card = self.cards.iter().find(|c| c.id == CardsMigration::card_id(main.id)).cloned();

        if let Some(new_year) = self
            .events
            .iter()
            .find(|e| e.kind == EventKind::NewYear && e.end_date > self.last_day && e.budget_e4.is_some())
            && let Some((travel, _)) = self.starter("Travel", CategoryKind::Expense)
        {
            let due = new_year
                .end_date
                .min(calendar.adding_days(1, self.last_day).max(calendar.adding_days(-21, new_year.start_date)));
            let mut rng = layer.stream("hotel", Some(new_year.start_date));
            let id = rng.next_uuid();
            let amount = AmountE4::whole(rng.int(16, 28) * 500);
            set.one_off_payments.push(ScheduledPayment {
                id,
                name: layer.word("Hotel for New Year", "Отель на Новый год"),
                amount_e4: amount,
                category_id: Some(travel.id),
                payment_method_id: Some(main.id),
                day: Some(due.day),
                next_date: Some(due),
                end_date: Some(due),
                remind_days_before: Some(7),
                card_id: own_card.map(|c| c.id),
                event_id: Some(new_year.id),
                ..Default::default()
            });
        }

        set.plan_goal_ahead(&layer, main.id);

        if let Some((work, _)) = self.starter("Work", CategoryKind::Income) {
            let last = self.last_day;
            let due = if last.day < SALARY_DAY {
                DateOnly::new(last.year, last.month, SALARY_DAY)
            } else {
                let next = last.month_key().next();
                DateOnly::new(next.year, next.month, SALARY_DAY)
            };
            let mut rng = layer.stream("salary expected", None);
            set.added_expected_income.push(ExpectedIncome {
                id: rng.next_uuid(),
                name: layer.word("Salary", "Зарплата"),
                category_id: Some(work.id),
                kind: ExpectedIncomeKind::Recurring,
                total_e4: EXPECTED_SALARY,
                due_date: Some(due),
                freq: Some(Frequency::Monthly),
                day: Some(SALARY_DAY),
                payment_method_id: Some(main.id),
                ..Default::default()
            });
        }

        if demo && let Some((maintenance, _)) = self.starter("Maintenance", CategoryKind::Expense) {
            let due = calendar.adding_days(-3, self.last_day);
            let mut rng = layer.stream("car inspection", Some(due));
            let id = rng.next_uuid();
            let amount = AmountE4::whole(rng.int(24, 36) * 100);
            set.one_off_payments.push(ScheduledPayment {
                id,
                name: layer.word("Car inspection", "Техосмотр"),
                amount_e4: amount,
                category_id: Some(maintenance.id),
                payment_method_id: Some(main.id),
                day: Some(due.day),
                next_date: Some(due),
                end_date: Some(due),
                remind_days_before: Some(3),
                ..Default::default()
            });
        }
        set
    }

    /// The plan of the first ruble goal with a monthly plan counted from the month before the last
    /// day, and a deposit on the 20th of that month of one and a half plans.
    fn plan_goal_ahead(&mut self, layer: &SampleLayer, account: Uuid) {
        let Some(index) = self.goals.iter().position(|goal| {
            !goal.archived
                && goal.currency == CurrencyCode::rub()
                && goal.monthly_plan_e4.map(|p| p.raw).unwrap_or(0) > 0
        }) else {
            return;
        };
        let Some(plan) = self.goals[index].monthly_plan_e4 else { return };
        let month = self.last_day.month_key().previous();
        let day = DateOnly::new(month.year, month.month, 20);
        if day < self.first_day || day >= self.last_day {
            return;
        }
        let Some(subcategory) =
            self.categories.iter().find(|c| Some(c.id) == self.goals[index].subcategory_id).cloned()
        else {
            return;
        };
        self.goals[index].plan_start_month = Some(month);
        let mut rng = layer.stream("goal paid ahead", Some(day));
        let amount = AmountE4::new(plan.raw * 3 / 2);
        let parent = subcategory.parent_id.and_then(|id| self.categories.iter().find(|c| c.id == id).cloned());
        let moment = layer.moment_on(day, &mut rng);
        let goal = &self.goals[index];
        let details = Purchase { note: Some(goal.name.clone()), goal_id: Some(goal.id), ..Default::default() };
        let entry = layer.purchase(amount, &subcategory, parent.as_ref(), moment, account, details, &mut rng);
        let calendar = layer.calendar.clone();
        self.add(entry, &calendar, true);
    }
}
