//! Port of CoreSample/SampleLoanAndSavings16.swift.

use core_accounting::debt_rules::DebtRules;
use core_kit::kit::interest_math::InterestMath;
use core_kit::model::{
    AccountSettings, BalanceKey, Category, CategoryKind, CategorySource, Debt, DebtDirection, DebtGrace, DebtOrigin,
    DebtType, DepositTerms, GracePayment, InterestPeriod, PaymentMethod, PaymentMethodKind, Quality, QualitySource,
    ReconciledBalance, Reconciliation, ReconciliationKind, ReconciliationOrigin, Transaction, TransactionEntry,
    TransactionKind, TransactionPart, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Instant, Uuid};

use crate::sample_data_set::SampleDataSet;
use crate::sample_feature_layers::{Purchase, SampleLayer};
use crate::seeded_random::SeededRandom;

/// The rate of the education loan of the state programme, its term after the grace period, and
/// the rate of the savings account, in percent a year.
pub fn education_loan_rate() -> Decimal {
    Decimal::from(3)
}

pub const EDUCATION_LOAN_MONTHS: i64 = 180;

pub fn savings_rate() -> Decimal {
    Decimal::from(16)
}

/// The key of the interest operation `interest` of the loan payment `payment` — the app's
/// `debtinterest:<payment>:<interest>`.
pub fn interest_key(payment: Uuid, interest: Uuid) -> String {
    format!("debtinterest:{}:{}", payment.uuid_string().to_lowercase(), interest.uuid_string().to_lowercase())
}

impl SampleDataSet {
    /// An education loan and a savings account, after the later count:
    ///
    /// * «Образовательный кредит» under the state programme: 3 %, interest day by day, the grace
    ///   payments of the programme, the main schedule from the first day of the month two years
    ///   ahead, repaid over 180 months. Two tranches, each an expense in «Образование» on the loan
    ///   the way a purchase on credit is, with the line of the journal that grows the debt naming
    ///   it. Every grace due up to the last day is paid, exactly what it asks for: the first from
    ///   the savings account, the second from the main one, each with the app's interest operation
    ///   beside it.
    /// * «Накопительный счёт», 16 % paid monthly on the day it was opened and kept on it: its first
    ///   count when it was opened, the first month's interest recorded as income, and a top-up
    ///   from the main account a few days before the last day.
    pub fn with_loan_and_savings_layer(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> SampleDataSet {
        let layer = SampleLayer::new(0x0016_10A2_5A7E_0016, seed, self, calendar, language, now);
        let Some(main) = self.main_account() else { return self.clone() };
        let Some((education, education_parent)) = self.starter("Education", CategoryKind::Expense) else {
            return self.clone();
        };
        let Some((loans, _)) = self.starter("Loans", CategoryKind::Expense) else { return self.clone() };
        let Some((interest, _)) = self.starter("Interest", CategoryKind::Income) else { return self.clone() };
        let Some(dates) = LoanAndSavingsDates::new(self.last_day, calendar) else { return self.clone() };
        if dates.first_tranche <= self.first_day {
            return self.clone();
        }
        let Some(topped_up_on) = layer.days_before_end(3) else { return self.clone() };
        let mut set = self.clone();

        // The savings account, opened with what the bank said was on it.
        let mut account_stream = layer.stream("savings account", None);
        let savings = PaymentMethod {
            id: account_stream.next_uuid(),
            name: layer.word("Savings account", "Накопительный счёт"),
            kind: PaymentMethodKind::Account,
            currency: Some(CurrencyCode::rub()),
            group_id: main.group_id,
            sort: self.payment_methods.iter().map(|m| m.sort).max().unwrap_or(0) + 1,
            bank_id: main.bank_id,
            interest: Some(DepositTerms {
                rate: savings_rate(),
                period: InterestPeriod::Monthly,
                opened_on: Some(dates.savings_opened),
                ..Default::default()
            }),
            ..Default::default()
        };
        set.payment_methods.push(savings.clone());
        let savings_key = BalanceKey { account_id: savings.id, currency: CurrencyCode::rub() };
        let mut opening_stream = layer.stream("savings opened", Some(dates.savings_opened));
        let deposited = AmountE4::whole(opening_stream.int(15, 25) * 10_000);
        let opening = Reconciliation {
            id: opening_stream.next_uuid(),
            date: dates.savings_opened,
            reconciled_at: Some(layer.moment(dates.savings_opened, 10, 0)),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Opening,
            origin: Some(ReconciliationOrigin::Account),
            ..Default::default()
        };
        set.reconciliations.push(opening.clone());
        set.reconciled_balances.push(ReconciledBalance {
            id: opening_stream.next_uuid(),
            reconciliation_id: opening.id,
            account_id: savings.id,
            currency: CurrencyCode::rub(),
            actual_e4: deposited,
            ..Default::default()
        });
        set.account_expectations.insert(savings_key.clone(), deposited);
        set.settings
            .entry(AccountSettings::INTEREST_CATEGORY_KEY.to_string())
            .or_insert_with(|| interest.id.uuid_string());

        // The loan, filed under «Кредиты» the way the app files a loan.
        let mut loan_stream = layer.stream("education loan", None);
        let name = layer.word("Education loan", "Образовательный кредит");
        let subcategory = Category {
            id: loan_stream.next_uuid(),
            parent_id: Some(loans.id),
            kind: CategoryKind::Expense,
            name: name.clone(),
            sort: self.categories.iter().filter(|c| c.parent_id == Some(loans.id)).count() as i64,
            ..Default::default()
        };
        set.categories.push(subcategory.clone());
        let loan = Debt {
            id: loan_stream.next_uuid(),
            direction: DebtDirection::IOwe,
            type_: DebtType::Loan,
            name: name.clone(),
            interest_rate: Some(education_loan_rate()),
            payment_day: Some(dates.payday),
            payments_are_expenses: false,
            origin: DebtOrigin::Existing,
            loans_subcategory_id: Some(subcategory.id),
            accrues_interest: true,
            grace: Some(DebtGrace { main_from: dates.main_from, payment: GracePayment::Programme }),
            repay_months: Some(EDUCATION_LOAN_MONTHS),
            ..Default::default()
        };
        set.debts.push(loan.clone());

        // The tranches: a term of tuition each, the expense of the day it was drawn.
        let mut drawn: Vec<(DateOnly, AmountE4)> = Vec::new();
        let mut total = AmountE4::ZERO;
        for day in [dates.first_tranche, dates.second_tranche] {
            let mut rng = layer.stream("tranche", Some(day));
            let amount = AmountE4::whole(rng.int(30, 44) * 5_000);
            let at = layer.clamped(calendar.start_of_day(day).adding_seconds(12 * 3_600));
            let details = Purchase { note: Some(name.clone()), ..Default::default() };
            let mut entry =
                layer.purchase(amount, &education, education_parent.as_ref(), at, main.id, details, &mut rng);
            entry.transaction.credit_debt_id = Some(loan.id);
            entry.parts[0].category_source = CategorySource::System;
            let entry_id = rng.next_uuid();
            let Ok(line) = DebtRules::tranche(&loan, amount, Some(day), Some(entry.transaction.id), entry_id) else {
                continue;
            };
            set.debt_entries.push(line);
            set.add_on_credit(entry, calendar);
            total += amount;
            drawn.push((day, total));
        }

        // The grace dues up to the last day, each paid exactly, with its interest beside it.
        let share = GracePayment::Programme.interest_share(1).unwrap_or(Decimal::ONE);
        let mut paid_from_savings = AmountE4::ZERO;
        for (due, previous, account) in
            [(dates.first_due, dates.due_before, savings.id), (dates.second_due, dates.first_due, main.id)]
        {
            let accrued = InterestMath::accrue(&drawn, education_loan_rate(), previous, due);
            let amount = InterestMath::cents(accrued * share);
            if amount.raw <= 0 {
                continue;
            }
            let mut rng = layer.stream("grace payment", Some(due));
            let minute = rng.int(0, 59);
            let at = layer.moment(due, 11, minute);
            let note = layer.word("Education loan payment", "Платёж по образовательному кредиту");
            let payment = set.loan_payment(amount, &loan, &subcategory, &loans, at, account, note, None, &mut rng);
            let entry_id = rng.next_uuid();
            let Ok(outcome) =
                DebtRules::payment(&loan, amount, Some(due), Some(payment.transaction.id), None, None, false, entry_id)
            else {
                continue;
            };
            set.debt_entries.push(outcome.entry);
            set.add_moving(payment.clone());
            let interest_id = rng.next_uuid();
            let note = layer.word(&format!("Interest on «{name}»"), &format!("Проценты по «{name}»"));
            let mut charged =
                set.loan_payment(amount, &loan, &subcategory, &loans, at, account, note, Some(interest_id), &mut rng);
            charged.transaction.debt_id = None;
            charged.transaction.credit_debt_id = Some(loan.id);
            charged.transaction.external_id = Some(interest_key(payment.transaction.id, interest_id));
            set.add_on_credit(charged, calendar);
            if account == savings.id {
                paid_from_savings += amount;
            }
        }

        // The first month's interest of the savings account, recorded on its pay date and kept on it.
        let mut balance: Vec<(DateOnly, AmountE4)> = vec![(dates.savings_opened, deposited)];
        if !paid_from_savings.is_zero() {
            balance.push((dates.first_due, deposited - paid_from_savings));
        }
        let earned = InterestMath::cents(InterestMath::accrue(
            &balance,
            savings_rate(),
            dates.savings_opened,
            dates.savings_paid,
        ));
        if earned.raw > 0 {
            let mut rng = layer.stream("savings interest", Some(dates.savings_paid));
            let minute = rng.int(0, 59);
            let at = layer.moment(dates.savings_paid, 7, minute);
            let id = rng.next_uuid();
            let part_id = rng.next_uuid();
            set.add_income(
                TransactionEntry {
                    transaction: Transaction {
                        id,
                        kind: TransactionKind::Income,
                        occurred_at: at,
                        amount_e4: earned,
                        amount_rub_e4: earned,
                        note: Some(layer.word("Savings interest", "Проценты по накопительному счёту")),
                        payment_method_id: Some(savings.id),
                        created_at: at,
                        updated_at: at,
                        ..Default::default()
                    },
                    parts: vec![TransactionPart {
                        id: part_id,
                        transaction_id: id,
                        category_id: Some(interest.id),
                        amount_e4: earned,
                        amount_rub_e4: earned,
                        ..Default::default()
                    }],
                },
                calendar,
            );
        }

        // A top-up from the main account, after its count.
        let mut transfer_stream = layer.stream("savings topped up", Some(topped_up_on));
        let topped_up_at = layer.moment(topped_up_on, 12, 0);
        let top_up = AmountE4::whole(transfer_stream.int(2, 4) * 10_000);
        set.transfers.push(Transfer {
            id: transfer_stream.next_uuid(),
            occurred_at: topped_up_at,
            from_account_id: main.id,
            from_currency: CurrencyCode::rub(),
            from_amount_e4: top_up,
            to_account_id: savings.id,
            to_currency: CurrencyCode::rub(),
            to_amount_e4: top_up,
            note: Some(layer.word("To savings", "На накопительный счёт")),
            created_at: topped_up_at,
            updated_at: topped_up_at,
            external_id: None,
            arrived_at: None,
            time_zone_id: None,
        });
        set.sort_transfers();
        set.move_expected(BalanceKey { account_id: main.id, currency: CurrencyCode::rub() }, -top_up);
        set.move_expected(savings_key, top_up);
        set
    }

    /// An expense of `amount` in the loan's subcategory of «Кредиты», the category the app files
    /// both a loan payment and its interest in (`system`).
    fn loan_payment(
        &self,
        amount: AmountE4,
        loan: &Debt,
        category: &Category,
        root: &Category,
        moment: Instant,
        account: Uuid,
        note: String,
        id: Option<Uuid>,
        rng: &mut SeededRandom,
    ) -> TransactionEntry {
        let id = match id {
            Some(id) => id,
            None => rng.next_uuid(),
        };
        let part = TransactionPart {
            id: rng.next_uuid(),
            transaction_id: id,
            category_id: Some(category.id),
            category_source: CategorySource::System,
            quality: Some(category.quality.or(root.quality).unwrap_or(Quality::Neutral)),
            quality_source: Some(QualitySource::Category),
            amount_e4: amount,
            amount_rub_e4: amount,
            ..Default::default()
        };
        TransactionEntry {
            transaction: Transaction {
                id,
                kind: TransactionKind::Expense,
                occurred_at: moment,
                amount_e4: amount,
                amount_rub_e4: amount,
                note: Some(note),
                payment_method_id: Some(account),
                debt_id: Some(loan.id),
                created_at: moment,
                updated_at: moment,
                ..Default::default()
            },
            parts: vec![part],
        }
    }

    /// An expense on a loan, the way a purchase on credit is: my spending of its month, and no
    /// money moved on its account.
    pub(crate) fn add_on_credit(&mut self, entry: TransactionEntry, calendar: &CalendarContext) {
        let month = calendar.day_of(entry.transaction.occurred_at).month_key();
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
        self.insert_in_time(entry);
    }

    /// A payment of a loan whose payments are not expenses: money gone from its account, and no
    /// spending.
    pub(crate) fn add_moving(&mut self, entry: TransactionEntry) {
        if let Some(account) = entry.transaction.payment_method_id {
            let key = BalanceKey { account_id: account, currency: entry.transaction.currency.clone() };
            self.move_expected(key, -entry.transaction.amount_e4);
        }
        self.insert_in_time(entry);
    }

    /// Income: of the month of its day, and money come to its account.
    fn add_income(&mut self, entry: TransactionEntry, calendar: &CalendarContext) {
        let month = calendar.day_of(entry.transaction.occurred_at).month_key();
        self.expectations.receive(entry.transaction.amount_rub_e4, month, None, false);
        if let Some(account) = entry.transaction.payment_method_id {
            let key = BalanceKey { account_id: account, currency: entry.transaction.currency.clone() };
            self.move_expected(key, entry.transaction.amount_e4);
        }
        self.insert_in_time(entry);
    }
}

/// The days of the education loan and the savings account, counted back from the last day so that
/// every grace due up to it is paid and nothing that moves money on the main account comes before
/// its count two weeks before the last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LoanAndSavingsDates {
    /// The day of the month the loan is paid on — never after the 28th.
    pub payday: i64,
    /// The payday before the first due, the first due and the second; the second is five to eight
    /// days before the last day.
    pub due_before: DateOnly,
    pub first_due: DateOnly,
    pub second_due: DateOnly,
    /// Twenty days before the first due, and ten after it.
    pub first_tranche: DateOnly,
    pub second_tranche: DateOnly,
    /// The first day of the main schedule: the 1st of the month two years after the last day's.
    pub main_from: DateOnly,
    /// A week to ten days before the first due — on a day every month has —, and a month later.
    pub savings_opened: DateOnly,
    pub savings_paid: DateOnly,
}

impl LoanAndSavingsDates {
    pub fn new(last_day: DateOnly, calendar: &CalendarContext) -> Option<Self> {
        let five_before = calendar.adding_days(-5, last_day);
        let payday = five_before.day.min(28);
        let this_month = DateOnly::new(last_day.year, last_day.month, payday);
        let second = if this_month <= five_before { last_day.month_key() } else { last_day.month_key().previous() };
        let first = second.previous();
        let before = first.previous();
        let second_due = DateOnly::new(second.year, second.month, payday);
        let first_due = DateOnly::new(first.year, first.month, payday);
        let due_before = DateOnly::new(before.year, before.month, payday);
        let first_tranche = calendar.adding_days(-20, first_due);
        let second_tranche = calendar.adding_days(10, first_due);
        let main_from = DateOnly::new(last_day.year + 2, last_day.month, 1);
        let mut opened = calendar.adding_days(-7, first_due);
        while opened.day > 28 {
            opened = calendar.adding_days(-1, opened);
        }
        let paid = opened.month_key().next();
        let savings_paid = DateOnly::new(paid.year, paid.month, opened.day);
        let dates = LoanAndSavingsDates {
            payday,
            due_before,
            first_due,
            second_due,
            first_tranche,
            second_tranche,
            main_from,
            savings_opened: opened,
            savings_paid,
        };
        (savings_paid > first_due && second_tranche < second_due).then_some(dates)
    }
}
