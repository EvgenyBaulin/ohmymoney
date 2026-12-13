//! Port of CoreSample/SampleCredit19.swift.

use core_accounting::cards::cards_migration::CardsMigration;
use core_accounting::debt_rules::{DebtRules, NewDebtEntry};
use core_accounting::transfer_rules::TransferRules;
use core_kit::kit::interest_math::InterestMath;
use core_kit::model::{
    BalanceKey, Bank, Category, CategoryKind, CategorySource, CreditCardTerms, CreditGrace, Debt, DebtCost,
    DebtCostEvery, DebtCostKind, DebtDirection, DebtEntryKind, DebtOrigin, DebtSteps, DebtType, PaymentCard,
    PaymentMethod, PaymentMethodKind, PrepayChoice, Quality, QualitySource, ReconciledBalance, Reconciliation,
    ReconciliationKind, ReconciliationOrigin, Transaction, TransactionEntry, TransactionKind, TransactionPart,
    Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Instant, Uuid};

use crate::sample_data_set::{SampleDataSet, days_between};
use crate::sample_feature_layers::{Purchase, SampleLayer};
use crate::seeded_random::SeededRandom;

/// «CREDIT19»: the tag of the credit layer's streams.
pub const CREDIT_LAYER_TAG: u64 = 0x4352_4544_4954_3139;
/// The shortest history that gets the credit card, the plan, the early repayment and the pledge.
pub const CREDIT_MINIMUM_DAYS: i64 = 60;
/// The price of the vacuum cleaner and its parts.
pub const INSTALMENT_PRICE: AmountE4 = AmountE4::whole(12_000);
pub const INSTALMENT_PARTS: i64 = 4;
pub const INSTALMENT_EVERY_DAYS: i64 = 14;
/// The early repayment of the bank loan, and the pledge.
pub const EARLY_REPAYMENT: AmountE4 = AmountE4::whole(50_000);
pub const PLEDGE_AMOUNT: AmountE4 = AmountE4::whole(30_000);
/// The cash taken from the credit card.
pub const CASH_TAKEN: AmountE4 = AmountE4::whole(5_000);

/// The terms of the credit card of «Т-Банк».
pub fn t_bank_terms() -> CreditCardTerms {
    CreditCardTerms {
        limit_e4: AmountE4::whole(150_000),
        grace: CreditGrace::Statement { day: 5, pay_days: 25 },
        purchase_rate: Some(Decimal::new(299, 1)),
        cash_rate: Some(Decimal::new(499, 1)),
        min_percent: Some(Decimal::from(8)),
        min_floor_e4: Some(AmountE4::whole(600)),
        cash_fee_percent: Some(Decimal::new(29, 1)),
        cash_fee_fixed_e4: Some(AmountE4::whole(290)),
        cash_without_grace: true,
    }
}

/// The latest statement day of the credit card before the last day: the 5th of the last day's
/// month when that is over, else of the month before.
pub fn latest_statement(last_day: DateOnly) -> DateOnly {
    let month = if last_day.day > 5 { last_day.month_key() } else { last_day.month_key().previous() };
    DateOnly::new(month.year, month.month, 5)
}

impl SampleDataSet {
    /// The credit of the sample, after the capital:
    ///
    /// * every debt of the set marked reviewed: the sample is written by this version;
    /// * the main account's own card made its main card — the account has two —;
    /// * «Кредитка Т-Банка», an account of the bank «Т-Банк» with its terms: opened with a first
    ///   count at zero twenty days before its latest statement, three purchases in the period of
    ///   that statement, which the main account pays in full before it is due, one purchase after
    ///   it, and cash taken to the cash account with the bank's fee — the card paid off whole from
    ///   the main account that evening, so it ends at zero;
    /// * «Пылесос», 12,000 in four parts every two weeks, the first paid on the day of the purchase;
    /// * an early repayment of 50,000 «a shorter term» of the bank loan, and the insurance of that
    ///   loan paid once on the day it began, long before the history;
    /// * «Залог за квартиру», 30,000 owed back to me in four months.
    ///
    /// A history shorter than two months gets only the marks.
    pub fn with_credit_layer(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> SampleDataSet {
        let layer = SampleLayer::new(CREDIT_LAYER_TAG, seed, self, calendar, language, now);
        let mut set = self.clone();
        for debt in &mut set.debts {
            debt.terms_reviewed = true;
        }
        if days_between(self.first_day, self.last_day, calendar) < CREDIT_MINIMUM_DAYS {
            return set;
        }
        let Some(main) = self.main_account() else { return set };
        if let Some(index) = set.payment_methods.iter().position(|m| m.id == main.id) {
            let own = CardsMigration::card_id(main.id);
            let live: Vec<&PaymentCard> =
                self.cards.iter().filter(|c| c.account_id == main.id && !c.archived).collect();
            if live.len() >= 2 && live.iter().any(|c| c.id == own) {
                set.payment_methods[index].main_card_id = Some(own);
            }
        }
        set.add_t_bank_credit_card(&layer, &main);
        set.add_instalment_plan(&layer, &main);
        set.add_early_repayment(&layer, &main);
        set.add_pledge(&layer);
        set
    }

    /// The bank «Т-Банк» of the sample: the one already there, else a new one.
    pub(crate) fn t_bank(&mut self, layer: &SampleLayer) -> Bank {
        let name = layer.word("T-Bank", "Т-Банк");
        if let Some(bank) = self.banks.iter().find(|b| b.name == name) {
            return bank.clone();
        }
        let mut rng = layer.stream("t-bank", None);
        let bank = Bank { id: rng.next_uuid(), name, ..Default::default() };
        self.banks.push(bank.clone());
        bank
    }

    /// A new account of «Т-Банк» with a card named like it and a first count at zero at 09:00 of
    /// `opened_on`.
    pub(crate) fn open_t_bank_account(
        &mut self,
        name: String,
        credit: Option<CreditCardTerms>,
        opened_on: DateOnly,
        main: &PaymentMethod,
        layer: &SampleLayer,
        feature: &str,
    ) -> PaymentMethod {
        let bank = self.t_bank(layer);
        let mut rng = layer.stream(feature, None);
        let account = PaymentMethod {
            id: rng.next_uuid(),
            name,
            kind: PaymentMethodKind::Card,
            currency: Some(CurrencyCode::rub()),
            group_id: main.group_id,
            sort: self.payment_methods.iter().map(|m| m.sort).max().unwrap_or(0) + 1,
            bank_id: Some(bank.id),
            credit,
            ..Default::default()
        };
        self.payment_methods.push(account.clone());
        self.cards.push(PaymentCard {
            id: CardsMigration::card_id(account.id),
            account_id: account.id,
            name: account.name.clone(),
            ..Default::default()
        });
        let opening = Reconciliation {
            id: rng.next_uuid(),
            date: opened_on,
            reconciled_at: Some(layer.moment(opened_on, 9, 0)),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Opening,
            origin: Some(ReconciliationOrigin::Account),
            ..Default::default()
        };
        self.reconciliations.push(opening.clone());
        self.reconciled_balances.push(ReconciledBalance {
            id: rng.next_uuid(),
            reconciliation_id: opening.id,
            account_id: account.id,
            currency: CurrencyCode::rub(),
            actual_e4: AmountE4::ZERO,
            ..Default::default()
        });
        self.account_expectations
            .insert(BalanceKey { account_id: account.id, currency: CurrencyCode::rub() }, AmountE4::ZERO);
        account
    }

    /// A transfer joins the set in time order, and the money of both accounts moves with it.
    pub(crate) fn add_transfer(&mut self, transfer: Transfer) {
        let from = transfer.from();
        let to = transfer.to();
        let (sent, received) = (transfer.from_amount_e4, transfer.to_amount_e4);
        self.transfers.push(transfer);
        self.sort_transfers();
        self.move_expected(from, -sent);
        self.move_expected(to, received);
    }

    fn add_t_bank_credit_card(&mut self, layer: &SampleLayer, main: &PaymentMethod) {
        let calendar = layer.calendar.clone();
        let statement = latest_statement(self.last_day);
        let opened_on = calendar.adding_days(-20, statement);
        if opened_on <= self.first_day {
            return;
        }
        let Some(cash) = self
            .payment_methods
            .iter()
            .find(|m| m.kind == PaymentMethodKind::Cash && !m.is_default && !m.archived)
            .cloned()
        else {
            return;
        };
        let Some((fees, fees_parent)) = self.starter("Fees", CategoryKind::Expense) else { return };
        let card = self.open_t_bank_account(
            layer.word("T-Bank credit card", "Кредитка Т-Банка"),
            Some(t_bank_terms()),
            opened_on,
            main,
            layer,
            "t-bank credit card",
        );

        // The purchases of the period of the latest statement, and one after it.
        let buys: [(DateOnly, &str, (&str, &str), (i64, i64)); 4] = [
            (calendar.adding_days(3, opened_on), "Groceries", ("Groceries", "Продукты"), (25, 45)),
            (calendar.adding_days(9, opened_on), "Electronics", ("Headphones", "Наушники"), (40, 90)),
            (calendar.adding_days(-2, statement), "Restaurants", ("Dinner out", "Ужин"), (15, 35)),
            (calendar.adding_days(3, statement).min(self.last_day), "Coffee shops", ("Coffee", "Кофе"), (3, 6)),
        ];
        let mut owed = AmountE4::ZERO;
        for (day, english, note, (low, high)) in buys {
            let Some((category, parent)) = self.starter(english, CategoryKind::Expense) else { continue };
            let mut rng = layer.stream("t-bank purchase", Some(day));
            let amount = AmountE4::whole(rng.int(low, high) * 100);
            let moment = layer.moment_on(day, &mut rng);
            let details = Purchase { note: Some(layer.word(note.0, note.1)), ..Default::default() };
            let entry = layer.purchase(amount, &category, parent.as_ref(), moment, card.id, details, &mut rng);
            self.add(entry, &calendar, true);
            if day <= statement {
                owed += amount;
            }
        }

        // The statement paid in full from the main account, after its count and before it is due.
        let paid_on = calendar
            .adding_days(2, statement)
            .max(layer.days_before_end(13).unwrap_or(self.last_day))
            .min(self.last_day);
        let mut paid_stream = layer.stream("t-bank statement paid", Some(paid_on));
        let paid_at = layer.moment(paid_on, 9, 15);
        self.add_transfer(transfer(
            paid_stream.next_uuid(),
            paid_at,
            main.id,
            card.id,
            owed,
            Some(layer.word("Credit card statement", "Погашение выписки")),
            None,
        ));

        // Cash from the credit card, after the cash's later count, with the bank's fee.
        let taken_on = calendar.adding_days(1, statement).max(layer.days_before_end(2).unwrap_or(self.last_day));
        let mut cash_stream = layer.stream("t-bank cash", Some(taken_on));
        // The evening payoff below is clamped to `now` as well; on a set made in the first hours of
        // the day the two would share one instant. The cash goes a second before the payoff.
        let paid_off_at = layer.moment(taken_on, 19, 0);
        let taken_at = layer.moment(taken_on, 12, 30).min(paid_off_at.adding_seconds(-1));
        let taken = transfer(
            cash_stream.next_uuid(),
            taken_at,
            card.id,
            cash.id,
            CASH_TAKEN,
            Some(layer.word("Cash", "Снятие наличных")),
            None,
        );
        let taken_id = taken.id;
        self.add_transfer(taken);
        let terms = t_bank_terms();
        let fee =
            InterestMath::cents(CASH_TAKEN.decimal() * terms.cash_fee_percent.unwrap_or_default() / Decimal::from(100))
                + terms.cash_fee_fixed_e4.unwrap_or_default();
        let mut charge =
            layer.purchase(fee, &fees, fees_parent.as_ref(), taken_at, card.id, Purchase::default(), &mut cash_stream);
        charge.parts[0].category_source = CategorySource::System;
        charge.transaction.external_id = Some(TransferRules::fee_key(taken_id));
        self.add(charge, &calendar, true);

        // That evening the whole card is paid off from the main account, ahead of the next
        // statement: it ends at zero. The interest on the cash, charged from its first day, stays
        // an estimate.
        let key = BalanceKey { account_id: card.id, currency: CurrencyCode::rub() };
        let left = AmountE4::ZERO - self.account_expectations.get(&key).copied().unwrap_or_default();
        if left.raw <= 0 {
            return;
        }
        let mut pay_off_stream = layer.stream("t-bank paid off", Some(taken_on));
        self.add_transfer(transfer(
            pay_off_stream.next_uuid(),
            paid_off_at,
            main.id,
            card.id,
            left,
            Some(layer.word("Credit card paid off", "Погашение кредитки")),
            None,
        ));
    }

    fn add_instalment_plan(&mut self, layer: &SampleLayer, main: &PaymentMethod) {
        let calendar = layer.calendar.clone();
        let Some(day) = layer.days_before_end(8) else { return };
        let Some((household, household_parent)) = self.starter("Household", CategoryKind::Expense) else { return };
        let Some((loans, _)) = self.starter("Loans", CategoryKind::Expense) else { return };
        let mut rng = layer.stream("instalment plan", Some(day));
        let name = layer.word("Vacuum cleaner", "Пылесос");
        let minute = rng.int(0, 59);
        let moment = layer.moment(day, 13, minute);
        let details = Purchase { note: Some(name.clone()), ..Default::default() };
        let mut purchase =
            layer.purchase(INSTALMENT_PRICE, &household, household_parent.as_ref(), moment, main.id, details, &mut rng);
        let debt = Debt {
            id: rng.next_uuid(),
            direction: DebtDirection::IOwe,
            type_: DebtType::Installment,
            name: name.clone(),
            currency: CurrencyCode::rub(),
            payments_are_expenses: false,
            origin: DebtOrigin::Purchase,
            steps: Some(DebtSteps { every_days: INSTALMENT_EVERY_DAYS, first_due: day }),
            parts: Some(INSTALMENT_PARTS),
            terms_reviewed: true,
            ..Default::default()
        };
        purchase.transaction.credit_debt_id = Some(debt.id);
        self.debts.push(debt.clone());
        let mut line = NewDebtEntry::new(debt.id, DebtEntryKind::Borrowed, INSTALMENT_PRICE);
        line.id = rng.next_uuid();
        line.date = Some(day);
        line.transaction_id = Some(purchase.transaction.id);
        self.debt_entries.push(DebtRules::make_entry(line));
        self.add_on_credit(purchase, &calendar);

        // The first part, paid the same day: money gone from the main account, no spending.
        let part = AmountE4::new(INSTALMENT_PRICE.raw / INSTALMENT_PARTS);
        let minute = rng.int(0, 59);
        let paid_at = layer.moment(day, 18, minute);
        let note = layer.word("Vacuum cleaner instalment", "Платёж за пылесос");
        let payment = self.debt_payment(part, &debt, &loans, paid_at, main.id, note, &mut rng);
        let mut line = NewDebtEntry::new(debt.id, DebtEntryKind::Payment, part);
        line.id = rng.next_uuid();
        line.date = Some(day);
        line.transaction_id = Some(payment.transaction.id);
        self.debt_entries.push(DebtRules::make_entry(line));
        self.add_moving(payment);
    }

    fn add_early_repayment(&mut self, layer: &SampleLayer, main: &PaymentMethod) {
        let calendar = layer.calendar.clone();
        let Some(loan) = self
            .debts
            .iter()
            .find(|d| {
                d.direction == DebtDirection::IOwe
                    && d.type_ == DebtType::Loan
                    && d.payments_are_expenses
                    && !d.accrues_interest
                    && d.loans_subcategory_id.is_some()
            })
            .cloned()
        else {
            return;
        };
        let Some(subcategory) = self.categories.iter().find(|c| Some(c.id) == loan.loans_subcategory_id).cloned()
        else {
            return;
        };
        let Some(began) = self.debt_entries.iter().filter(|e| e.debt_id == loan.id).filter_map(|e| e.date).min() else {
            return;
        };

        // The insurance of the loan, paid once on the day it began — long before the history.
        let mut cost_stream = layer.stream("loan insurance", None);
        let id = cost_stream.next_uuid();
        let amount = AmountE4::whole(cost_stream.int(8, 14) * 1_000);
        self.debt_costs.push(DebtCost {
            id,
            debt_id: loan.id,
            kind: DebtCostKind::Insurance,
            amount_e4: amount,
            every: DebtCostEvery::Once,
            day: began,
            ..Default::default()
        });

        let Some(day) = layer.days_before_end(10) else { return };
        if DebtRules::balance_of(loan.id, &self.debt_entries) <= EARLY_REPAYMENT {
            return;
        }
        let mut rng = layer.stream("early repayment", Some(day));
        let minute = rng.int(0, 59);
        let at = layer.moment(day, 12, minute);
        let note = layer.word("Early repayment", "Досрочное погашение");
        let payment = self.debt_payment(EARLY_REPAYMENT, &loan, &subcategory, at, main.id, note, &mut rng);
        let mut fields = NewDebtEntry::new(loan.id, DebtEntryKind::Payment, EARLY_REPAYMENT);
        fields.id = rng.next_uuid();
        fields.date = Some(day);
        fields.description = payment.transaction.note.clone();
        fields.transaction_id = Some(payment.transaction.id);
        let mut line = DebtRules::make_entry(fields);
        line.prepay = Some(PrepayChoice::Term);
        self.debt_entries.push(line);
        // A loan I had before the app: its payments are my spending in its subcategory.
        self.add(payment, &calendar, true);
    }

    fn add_pledge(&mut self, layer: &SampleLayer) {
        let calendar = layer.calendar.clone();
        let Some(given) = layer.days_before_end(40) else { return };
        let mut rng = layer.stream("pledge", Some(given));
        let back = given.month_key().next().next().next().next();
        let return_by = DateOnly::new(back.year, back.month, given.day.min(calendar.days_in_month(back)));
        let pledge = Debt {
            id: rng.next_uuid(),
            direction: DebtDirection::OwedToMe,
            type_: DebtType::Personal,
            name: layer.word("Rental deposit", "Залог за квартиру"),
            payments_are_expenses: false,
            origin: DebtOrigin::Existing,
            pledge: true,
            return_by: Some(return_by),
            terms_reviewed: true,
            ..Default::default()
        };
        self.debts.push(pledge.clone());
        // Given when the flat was rented: the debt is set, no money moves inside the history.
        let mut fields = NewDebtEntry::new(pledge.id, DebtEntryKind::Adjustment, PLEDGE_AMOUNT);
        fields.id = rng.next_uuid();
        fields.date = Some(given);
        fields.description = Some(pledge.name.clone());
        self.debt_entries.push(DebtRules::make_entry(fields));
    }

    /// An expense paying `debt` from `account` in `category` — the category the app files the
    /// payment in (`system`).
    pub(crate) fn debt_payment(
        &self,
        amount: AmountE4,
        debt: &Debt,
        category: &Category,
        moment: Instant,
        account: Uuid,
        note: String,
        rng: &mut SeededRandom,
    ) -> TransactionEntry {
        let id = rng.next_uuid();
        let parent = category.parent_id.and_then(|p| self.categories.iter().find(|c| c.id == p));
        let part = TransactionPart {
            id: rng.next_uuid(),
            transaction_id: id,
            category_id: Some(category.id),
            category_source: CategorySource::System,
            quality: Some(category.quality.or(parent.and_then(|p| p.quality)).unwrap_or(Quality::Neutral)),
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
                debt_id: Some(debt.id),
                created_at: moment,
                updated_at: moment,
                ..Default::default()
            },
            parts: vec![part],
        }
    }
}

/// A transfer in rubles from one account to another at `at`.
pub(crate) fn transfer(
    id: Uuid,
    at: Instant,
    from: Uuid,
    to: Uuid,
    amount: AmountE4,
    note: Option<String>,
    external_id: Option<String>,
) -> Transfer {
    Transfer {
        id,
        occurred_at: at,
        from_account_id: from,
        from_currency: CurrencyCode::rub(),
        from_amount_e4: amount,
        to_account_id: to,
        to_currency: CurrencyCode::rub(),
        to_amount_e4: amount,
        note,
        created_at: at,
        updated_at: at,
        external_id,
        arrived_at: None,
        time_zone_id: None,
    }
}
