//! Port of CoreSample/SampleAllocation19.swift.

use core_kit::kit::interest_math::InterestMath;
use core_kit::model::{
    AllocationAmount, AllocationRule, AllocationSettings, AllocationTarget, BalanceKey, Category, CategoryKind,
    CategorySource, CustomCurrency, Goal, IncomeTax, NPDReference, Quality, QualitySource, Rate, RateSource,
    SelfEmploymentSettings, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Instant, Uuid};

use crate::sample_credit19::transfer;
use crate::sample_data_set::{SampleDataSet, days_between};
use crate::sample_feature_layers::{Purchase, SampleLayer};
use crate::seeded_random::SeededRandom;

/// «ALLOC_19»: the tag of the allocation layer's streams.
pub const ALLOCATION_LAYER_TAG: u64 = 0x414C_4C4F_435F_3139;
/// The shortest history that gets the layer.
pub const ALLOCATION_MINIMUM_DAYS: i64 = 60;
/// The deduction left on the first day of the layer.
pub const DEDUCTION_LEFT: AmountE4 = AmountE4::whole(4_000);
/// The day of the month the tax of the month before is paid on.
pub const TAX_PAID_DAY: i64 = 10;

/// The share of each rule, in percent.
pub fn rule_share() -> Decimal {
    Decimal::from(10)
}

/// The code of the owner's own currency.
pub fn miles_code() -> CurrencyCode {
    CurrencyCode::new("MIL")
}

/// `alloc:<income>:<uuid>` — the key the app writes the rows of an allocation with.
pub fn allocation_key(income: Uuid, uuid: Uuid) -> String {
    format!("alloc:{}:{}", income.uuid_string(), uuid.uuid_string())
}

impl SampleDataSet {
    /// The allocation of income, self-employment and a currency of the owner's own, after the
    /// credit:
    ///
    /// * a goal «Отпуск» and two rules of allocation — 10 % to it and 10 % to the safety cushion;
    /// * self-employment turned on, with the categories of the app, the deduction left 4,000 on
    ///   the first day of the month before the last day's;
    /// * «Дебетовая Т-Банка», opened at zero on that day, where the self-employed income comes: an
    ///   income from individuals in the middle of that month, its tax paid in the last day's month
    ///   under `npd:<month>`, and an income from organisations two days before the last day;
    /// * that last income allocated by the rules — a contribution to the goal and a transfer to the
    ///   cushion account, a second after it, keyed `alloc:<income>:<uuid>`;
    /// * «Мили» (`MIL`), a currency of the owner's own with three rates typed by hand.
    ///
    /// A history shorter than two months gets none of it.
    pub fn with_allocation_layer(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> SampleDataSet {
        let layer = SampleLayer::new(ALLOCATION_LAYER_TAG, seed, self, calendar, language, now);
        if days_between(self.first_day, self.last_day, calendar) < ALLOCATION_MINIMUM_DAYS {
            return self.clone();
        }
        let Some(main) = self.main_account() else { return self.clone() };
        let Some((work, _)) = self.starter("Work", CategoryKind::Income) else { return self.clone() };
        let Some((goals_root, _)) = self.starter("Goals", CategoryKind::Expense) else { return self.clone() };
        let Some(income_day) = layer.days_before_end(2) else { return self.clone() };
        let month = self.last_day.month_key().previous();
        let opened = month.first_day();
        if opened <= self.first_day {
            return self.clone();
        }
        let mut set = self.clone();

        // The goal and the rules.
        let mut goal_stream = layer.stream("vacation goal", None);
        let vacation_name = layer.word("Vacation", "Отпуск");
        let vacation_category = Category {
            id: goal_stream.next_uuid(),
            parent_id: Some(goals_root.id),
            kind: CategoryKind::Expense,
            name: vacation_name.clone(),
            sort: set.categories.iter().filter(|c| c.parent_id == Some(goals_root.id)).count() as i64,
            ..Default::default()
        };
        let vacation = Goal {
            id: goal_stream.next_uuid(),
            name: vacation_name,
            target_e4: AmountE4::whole(150_000),
            subcategory_id: Some(vacation_category.id),
            // «Зачем коплю»: the note the hard moments of the goal show.
            why_note: Some(layer.word("The sea in July, with the whole family", "Море в июле, всей семьёй")),
            ..Default::default()
        };
        set.categories.push(vacation_category.clone());
        set.goals.push(vacation.clone());
        let cushion = set.payment_methods.iter().find(|m| m.cushion && !m.archived).cloned();
        set.allocation_rules.push(AllocationRule {
            id: goal_stream.next_uuid(),
            target: AllocationTarget::Goal(vacation.id),
            amount: AllocationAmount::Percent(rule_share()),
            sort: 0,
            ..Default::default()
        });
        set.allocation_rules.push(AllocationRule {
            id: goal_stream.next_uuid(),
            target: AllocationTarget::Cushion(cushion.as_ref().map(|c| c.id)),
            amount: AllocationAmount::Percent(rule_share()),
            sort: 1,
            ..Default::default()
        });
        set.settings.insert(AllocationSettings::EARNINGS_CATEGORY_KEY.to_string(), work.id.uuid_string());

        // Self-employment: the categories the app makes, and the settings.
        let mut category_stream = layer.stream("self-employment categories", None);
        let mut category = |set: &mut SampleDataSet,
                            english: &str,
                            russian: &str,
                            kind: CategoryKind,
                            parent: Option<Uuid>,
                            tax: Option<IncomeTax>|
         -> Category {
            let sort = set.categories.iter().filter(|c| c.parent_id == parent && c.kind == kind).count() as i64;
            let made = Category {
                id: category_stream.next_uuid(),
                parent_id: parent,
                kind,
                name: layer.word(english, russian),
                sort,
                tax,
                ..Default::default()
            };
            set.categories.push(made.clone());
            made
        };
        let law = NPDReference::law();
        let self_employed =
            category(&mut set, "Self-employment", "Самозанятость", CategoryKind::Income, Some(work.id), None);
        let individuals = category(
            &mut set,
            "from individuals",
            "от физлиц",
            CategoryKind::Income,
            Some(self_employed.id),
            Some(IncomeTax { rate: law.individuals_rate, npd: true }),
        );
        let organizations = category(
            &mut set,
            "from organisations",
            "от организаций",
            CategoryKind::Income,
            Some(self_employed.id),
            Some(IncomeTax { rate: law.organizations_rate, npd: true }),
        );
        let taxes = category(&mut set, "Taxes and fees", "Налоги и сборы", CategoryKind::Expense, None, None);
        let tax_category = category(
            &mut set,
            "Tax of self-employment",
            "Налог самозанятого",
            CategoryKind::Expense,
            Some(taxes.id),
            None,
        );
        let settings = SelfEmploymentSettings {
            enabled: true,
            offered: true,
            deduction_left_e4: Some(DEDUCTION_LEFT),
            deduction_left_on: Some(opened),
            tax_category_id: Some(tax_category.id),
            ..Default::default()
        };
        for (key, value) in settings.stored_values() {
            if let Some(value) = value {
                set.settings.insert(key, value);
            }
        }

        // The account the self-employed income comes to.
        let account = set.open_t_bank_account(
            layer.word("T-Bank debit card", "Дебетовая Т-Банка"),
            None,
            opened,
            &main,
            &layer,
            "t-bank debit card",
        );

        // The incomes: from individuals in the middle of the month before, from organisations two
        // days before the last day.
        let first_on = DateOnly::new(month.year, month.month, 15);
        let mut first_stream = layer.stream("self-employed income", Some(first_on));
        let amount = AmountE4::whole(first_stream.int(30, 50) * 500);
        let minute = first_stream.int(0, 59);
        let first = set.self_employed_income(
            amount,
            &individuals,
            layer.moment(first_on, 13, minute),
            account.id,
            layer.word("Consulting", "Консультация"),
            &mut first_stream,
            calendar,
        );
        let mut last_stream = layer.stream("self-employed income", Some(income_day));
        let amount = AmountE4::whole(last_stream.int(40, 60) * 1_000);
        let minute = last_stream.int(0, 59);
        let last = set.self_employed_income(
            amount,
            &organizations,
            layer.moment(income_day, 11, minute),
            account.id,
            layer.word("Project for a company", "Проект для компании"),
            &mut last_stream,
            calendar,
        );

        // The tax of the month before, at the rates the deduction leaves, paid in the last day's
        // month — on the 10th, or on the last day when that comes first.
        let hundred = Decimal::from(100);
        let incomes = [(&first, law.individuals_rate), (&last, law.organizations_rate)];
        let mut deduction = DEDUCTION_LEFT.decimal();
        let mut month_tax = Decimal::ZERO;
        let mut month_cut = Decimal::ZERO;
        let mut last_tax = AmountE4::ZERO;
        for (income, rate) in incomes {
            let amount = income.transaction.amount_e4.decimal();
            let cut = if rate == law.individuals_rate { law.individuals_cut } else { law.organizations_cut };
            let used = (amount * cut / hundred).min(Decimal::ZERO.max(deduction));
            deduction -= used;
            if calendar.day_of(income.transaction.occurred_at).month_key() == month {
                month_tax += amount * rate / hundred;
                month_cut += used;
            }
            if income.transaction.id == last.transaction.id {
                last_tax = InterestMath::cents(amount * rate / hundred - used);
            }
        }
        let tax = InterestMath::cents(Decimal::ZERO.max(month_tax - month_cut));
        let paid_on = DateOnly::new(self.last_day.year, self.last_day.month, self.last_day.day.min(TAX_PAID_DAY));
        if tax >= law.minimum_tax_e4 {
            let mut rng = layer.stream("self-employed tax", Some(paid_on));
            let minute = rng.int(0, 59);
            let moment = layer.moment(paid_on, 10, minute);
            let details = Purchase {
                note: Some(layer.word("Tax of self-employment", "Налог самозанятого")),
                ..Default::default()
            };
            let mut payment = layer.purchase(tax, &tax_category, Some(&taxes), moment, account.id, details, &mut rng);
            payment.transaction.external_id = Some(format!("npd:{}", month.iso()));
            set.add(payment, calendar, true);
        }

        // The last income allocated by the rules: the base is the income less its tax.
        let base = last.transaction.amount_e4 - last_tax;
        let share = InterestMath::cents(base.decimal() * rule_share() / hundred);
        let at = last.transaction.occurred_at.adding_seconds(1);
        let mut allocation_stream = layer.stream("allocation", Some(income_day));
        let contribution_id = allocation_stream.next_uuid();
        let external = allocation_key(last.transaction.id, allocation_stream.next_uuid());
        let contribution = TransactionEntry {
            transaction: Transaction {
                id: contribution_id,
                kind: TransactionKind::Expense,
                occurred_at: at,
                amount_e4: share,
                amount_rub_e4: share,
                payment_method_id: Some(account.id),
                external_id: Some(external),
                created_at: at,
                updated_at: at,
                ..Default::default()
            },
            parts: vec![TransactionPart {
                id: allocation_stream.next_uuid(),
                transaction_id: contribution_id,
                category_id: Some(vacation_category.id),
                category_source: CategorySource::System,
                quality: Some(Quality::Good),
                quality_source: Some(QualitySource::System),
                amount_e4: share,
                amount_rub_e4: share,
                goal_id: Some(vacation.id),
                ..Default::default()
            }],
        };
        set.add(contribution, calendar, true);
        if let Some(cushion) = &cushion {
            let id = allocation_stream.next_uuid();
            let external = allocation_key(last.transaction.id, allocation_stream.next_uuid());
            set.add_transfer(transfer(id, at, account.id, cushion.id, share, None, Some(external)));
        }

        // Miles: a currency of the owner's own, with its rates typed by hand.
        set.custom_currencies.push(CustomCurrency {
            code: miles_code(),
            name: layer.word("Miles", "Мили"),
            symbol: Some("✈".into()),
            fraction_digits: 0,
            ..Default::default()
        });
        for (days, rate) in [(45, Decimal::new(11, 1)), (20, Decimal::new(115, 2)), (3, Decimal::new(12, 1))] {
            let Some(day) = layer.days_before_end(days) else { continue };
            set.rates.push(Rate {
                date: day,
                currency: miles_code(),
                rub_per_unit: rate,
                source: RateSource::Manual,
                ..Default::default()
            });
        }
        set
    }

    /// An income of one part in rubles on `account`: of the month of its day, and money come to
    /// the account.
    fn self_employed_income(
        &mut self,
        amount: AmountE4,
        category: &Category,
        moment: Instant,
        account: Uuid,
        note: String,
        rng: &mut SeededRandom,
        calendar: &CalendarContext,
    ) -> TransactionEntry {
        let id = rng.next_uuid();
        let entry = TransactionEntry {
            transaction: Transaction {
                id,
                kind: TransactionKind::Income,
                occurred_at: moment,
                amount_e4: amount,
                amount_rub_e4: amount,
                note: Some(note),
                payment_method_id: Some(account),
                created_at: moment,
                updated_at: moment,
                ..Default::default()
            },
            parts: vec![TransactionPart {
                id: rng.next_uuid(),
                transaction_id: id,
                category_id: Some(category.id),
                amount_e4: amount,
                amount_rub_e4: amount,
                ..Default::default()
            }],
        };
        self.insert_in_time(entry.clone());
        self.expectations.receive(amount, calendar.day_of(moment).month_key(), None, false);
        self.move_expected(BalanceKey { account_id: account, currency: CurrencyCode::rub() }, amount);
        entry
    }
}
