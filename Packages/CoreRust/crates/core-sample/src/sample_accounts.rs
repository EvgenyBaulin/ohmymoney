//! Port of CoreSample/SampleAccounts.swift.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use core_accounting::OperationLink;
use core_kit::kit::decimal_math;
use core_kit::model::account_settings::Setup;
use core_kit::model::{
    AccountGroup, AccountSettings, BalanceKey, Category, CategoryKind, CategorySource, Debt, DebtDirection, DebtEntry,
    DebtEntryKind, DebtOrigin, DebtType, Event, EventKind, ForWhom, Goal, PaymentMethod, PaymentMethodKind, Person,
    PersonRelation, Place, PlanningSettings, Quality, QualitySource, RateSource, ReconciledBalance, Reconciliation,
    ReconciliationKind, ReconciliationOrigin, ReimbursementLink, ReimbursementStatus, ScheduledKind, ScheduledPayment,
    SystemRole, Transaction, TransactionEntry, TransactionKind, TransactionPart, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Instant, Uuid};

use crate::sample_data_set::{SampleDataSet, days_between};
use crate::sample_expectations::SampleExpectations;
use crate::sample_planning::StarterCategories;
use crate::seeded_random::SeededRandom;

impl SampleDataSet {
    /// The history the way accounts keep it, with no random draw: every account says which
    /// currencies it holds, every operation names its account, and one in a currency its account
    /// does not hold says what the account was charged.
    ///
    /// * An account that states no currency holds rubles; the cash and the card for foreign money
    ///   hold dollars too.
    /// * An operation without an account — money given back, its surplus and shortfalls — is on
    ///   the main account.
    /// * An operation in a currency its ruble account does not hold was charged its rubles.
    ///
    /// None of this changes what was drawn, so the history's own digest and known answers stay as
    /// they are. Doing it twice changes nothing more.
    pub fn assigning_accounts(&self) -> SampleDataSet {
        let mut set = self.clone();
        set.payment_methods = self
            .payment_methods
            .iter()
            .map(|account| {
                if account.currency.is_some() {
                    return account.clone();
                }
                let mut account = account.clone();
                account.currency = Some(CurrencyCode::rub());
                if !account.is_default
                    && (account.kind == PaymentMethodKind::Cash || account.kind == PaymentMethodKind::Card)
                    && !account.other_currencies.contains(&CurrencyCode::usd())
                {
                    account.other_currencies.push(CurrencyCode::usd());
                }
                account
            })
            .collect();
        let mut accounts: HashMap<Uuid, PaymentMethod> = HashMap::new();
        for account in &set.payment_methods {
            accounts.entry(account.id).or_insert_with(|| account.clone());
        }
        let main = set.payment_methods.iter().find(|m| m.is_default && !m.archived).cloned();
        set.entries = self
            .entries
            .iter()
            .map(|entry| {
                let mut entry = entry.clone();
                if entry.transaction.payment_method_id.is_none()
                    && let Some(main) = &main
                {
                    entry.transaction.payment_method_id = Some(main.id);
                }
                let transaction = &entry.transaction;
                let Some(account) = transaction.payment_method_id.and_then(|id| accounts.get(&id)) else {
                    return entry;
                };
                if transaction.account_currency.is_some()
                    || account.holds(&transaction.currency)
                    || account.main_currency() != CurrencyCode::rub()
                    || transaction.amount_rub_e4.raw <= 0
                {
                    return entry;
                }
                let rubles = transaction.amount_rub_e4;
                entry.transaction.account_currency = Some(CurrencyCode::rub());
                entry.transaction.account_amount_e4 = Some(rubles);
                entry
            })
            .collect();
        set
    }

    /// The history with accounts, as the owner of an app with accounts would have it: groups,
    /// accounts in several currencies, transfers, counts, refunds tied to their purchases, money
    /// back that covers only part of a debt, a payment due once, a goal in dollars, budgets of the
    /// coming events and money borrowed through a debt journal.
    ///
    /// It draws from random streams of its own (`seed` mixed with a tag), so the history under it
    /// is exactly what `SampleDataGenerator::generate` gave. Each row draws from a stream keyed by
    /// its feature and its day, so a history that ends on another day, or is of another length,
    /// has the same row wherever the two share a day. Applied once: a set that already has groups
    /// of accounts comes back as it is.
    pub fn with_accounts(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> SampleDataSet {
        if !self.account_groups.is_empty() {
            return self.clone();
        }
        let assigned = self.assigning_accounts();
        match SampleAccountsWriter::new(&assigned, seed, calendar, language, now) {
            Some(writer) => writer.write(),
            None => assigned,
        }
    }
}

/// One part as the layer means it. The category's quality is stored, as the ↓ panel stores it; a
/// goal's part is good by the app's rule; a refund's copies the part it takes back.
#[derive(Debug, Clone)]
struct LayerPart {
    category: Option<Category>,
    amount: AmountE4,
    /// The rubles, when they are not the amount at the operation's rate.
    rubles: Option<AmountE4>,
    note: Option<String>,
    for_whom: ForWhom,
    for_person_id: Option<Uuid>,
    owed_by: Option<Uuid>,
    status: Option<ReimbursementStatus>,
    goal_id: Option<Uuid>,
    refund_of: Option<TransactionPart>,
    /// The app chose the category by a rule of its own (a fee), not the owner.
    by_system: bool,
}

impl LayerPart {
    fn new(category: Option<&Category>, amount: AmountE4) -> Self {
        LayerPart {
            category: category.cloned(),
            amount,
            rubles: None,
            note: None,
            for_whom: ForWhom::Me,
            for_person_id: None,
            owed_by: None,
            status: None,
            goal_id: None,
            refund_of: None,
            by_system: false,
        }
    }
}

/// What one call of `emit` says beyond its kind and parts.
#[derive(Default)]
struct LayerEmit {
    day: Option<DateOnly>,
    at: Option<Instant>,
    currency: Option<CurrencyCode>,
    rate: Option<Decimal>,
    note: Option<String>,
    place_id: Option<Uuid>,
    leg: Option<(CurrencyCode, AmountE4)>,
    external_id: Option<String>,
}

struct Named {
    groceries: Category,
    coffee: Category,
    taxi: Category,
    electronics: Category,
    clothing: Category,
    household: Category,
    restaurants: Category,
    hosting: Category,
    fees: Category,
}

/// A movement of money on one key.
type Move = (Instant, AmountE4);

/// Writes the accounts layer over one history.
pub(crate) struct SampleAccountsWriter {
    /// The seed of the layer's streams: the set's own, mixed with a tag.
    layer_seed: u64,
    calendar: CalendarContext,
    russian: bool,
    now: Option<Instant>,
    base: SampleDataSet,
    /// Days from the first day of the history to the last one.
    span: i64,
    categories_by_id: HashMap<Uuid, Category>,

    russia: AccountGroup,
    kazakhstan: AccountGroup,
    everyday: PaymentMethod,
    cash: PaymentMethod,
    travel: PaymentMethod,
    multi: PaymentMethod,
    tenge: PaymentMethod,
    reconcile_expense: Category,
    reconcile_income: Category,
    trip_category: Category,
    taylor: Person,
    market: Place,
    cafe: Place,
    trip_goal: Goal,
    family_loan: Debt,
    named: Named,
    events: Vec<Event>,
    one_off: ScheduledPayment,
    opening_id: Uuid,
    opening_balance_ids: Vec<Uuid>,
    sheet_id: Uuid,
    sheet_balance_ids: Vec<Uuid>,
    difference_id: Uuid,
    difference_part_id: Uuid,
    loan_line_id: Uuid,

    added: Vec<TransactionEntry>,
    transfers: Vec<Transfer>,
    links: Vec<ReimbursementLink>,
    debt_entries: Vec<DebtEntry>,
    expectations: SampleExpectations,
}

/// The tenge of the layer.
pub fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

/// Fixed, approximate rates, never fetched and never real market data: the history's own for
/// dollars and euros, a round one for tenge, and another one for dollars given back.
pub fn usd_rate() -> Decimal {
    Decimal::from(95)
}

fn eur_rate() -> Decimal {
    Decimal::from(103)
}

fn kzt_rate() -> Decimal {
    Decimal::from(2) / Decimal::from(10)
}

fn money_back_usd_rate() -> Decimal {
    Decimal::from(97)
}

/// What the sheet finds missing from the cash.
const CASH_SHORT: AmountE4 = AmountE4::whole(-350);

impl SampleAccountsWriter {
    fn new(
        set: &SampleDataSet,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> Option<Self> {
        let starter = StarterCategories::new(&set.categories);
        let mut by_id: HashMap<Uuid, Category> = HashMap::new();
        for category in &set.categories {
            by_id.entry(category.id).or_insert_with(|| category.clone());
        }
        let category = |english: &str| -> Option<Category> {
            starter.id(english, CategoryKind::Expense).and_then(|id| by_id.get(&id).cloned())
        };
        let main = set.payment_methods.iter().find(|m| m.is_default && !m.archived)?.clone();
        let cash = set.payment_methods.iter().find(|m| m.kind == PaymentMethodKind::Cash && !m.is_default)?.clone();
        let travel = set.payment_methods.iter().find(|m| m.kind == PaymentMethodKind::Card && !m.is_default)?.clone();
        let goals = set
            .categories
            .iter()
            .find(|c| c.system_role == Some(SystemRole::Goals) && c.kind == CategoryKind::Expense)?
            .clone();
        let lender = set.people.iter().find(|p| p.relation == PersonRelation::Family)?.clone();
        let groceries = category("Groceries")?;
        let coffee = category("Coffee shops")?;
        let taxi = category("Taxi")?;
        let electronics = category("Electronics")?;
        let clothing = category("Clothing")?;
        let household = category("Household")?;
        let restaurants = category("Restaurants")?;
        let hosting = category("Hosting")?;
        let fees = category("Fees")?;
        let repairs = category("Repairs")?;

        let layer_seed = seed ^ 0x0011_ACC0_0000_0011;
        let mut rng = SeededRandom::new(layer_seed);
        let russian = language.to_lowercase().starts_with("ru");
        let word = |english: &str, russian_text: &str| -> String {
            if russian { russian_text.to_string() } else { english.to_string() }
        };
        let named = Named { groceries, coffee, taxi, electronics, clothing, household, restaurants, hosting, fees };

        // Everything drawn here is drawn whatever the length of the history, so the accounts, the
        // categories and the people keep their ids from one length to another.
        let russia =
            AccountGroup { id: rng.next_uuid(), name: word("Russia", "Россия"), sort: 1, ..Default::default() };
        let kazakhstan = AccountGroup {
            id: rng.next_uuid(),
            name: word("Kazakhstan", "Казахстан"),
            in_summary: false,
            sort: 2,
            ..Default::default()
        };
        let mut everyday = main.clone();
        everyday.name = word("Everyday card", "Повседневная карта");
        everyday.group_id = Some(russia.id);
        let mut cash_account = cash.clone();
        cash_account.name = word("Cash", "Наличные");
        cash_account.group_id = Some(russia.id);
        let mut travel_account = travel.clone();
        travel_account.name = word("Travel card", "Карта для поездок");
        travel_account.group_id = Some(russia.id);
        // Like «Freedom»: euros first, then dollars, rubles and tenge.
        let multi = PaymentMethod {
            id: rng.next_uuid(),
            name: word("Multi-currency account", "Мультивалютный счёт"),
            kind: PaymentMethodKind::Account,
            currency: Some(CurrencyCode::eur()),
            group_id: Some(kazakhstan.id),
            other_currencies: vec![CurrencyCode::usd(), CurrencyCode::rub(), kzt()],
            ..Default::default()
        };
        let tenge = PaymentMethod {
            id: rng.next_uuid(),
            name: word("Tenge card", "Карта в тенге"),
            kind: PaymentMethodKind::Card,
            currency: Some(kzt()),
            group_id: Some(kazakhstan.id),
            ..Default::default()
        };

        // The categories the app makes the first time a difference is recorded, top level and
        // neutral, and the one a new goal gets under Goals.
        let top_sort = set.categories.iter().filter(|c| c.parent_id.is_none()).map(|c| c.sort).max().unwrap_or(0) + 1;
        let reconcile_expense = Category {
            id: rng.next_uuid(),
            parent_id: None,
            kind: CategoryKind::Expense,
            name: word("Reconciliation", "Сверка"),
            sort: top_sort,
            quality: Some(Quality::Neutral),
            ..Default::default()
        };
        let reconcile_income = Category {
            id: rng.next_uuid(),
            parent_id: None,
            kind: CategoryKind::Income,
            name: word("Reconciliation", "Сверка"),
            sort: top_sort,
            ..Default::default()
        };
        let under_goals =
            set.categories.iter().filter(|c| c.parent_id == Some(goals.id)).map(|c| c.sort).max().unwrap_or(-1);
        let trip_category = Category {
            id: rng.next_uuid(),
            parent_id: Some(goals.id),
            kind: CategoryKind::Expense,
            name: word("Trip fund", "Поездка"),
            sort: under_goals + 1,
            ..Default::default()
        };
        let mut categories_by_id = by_id.clone();
        for added in [&reconcile_expense, &reconcile_income, &trip_category] {
            categories_by_id.entry(added.id).or_insert_with(|| added.clone());
        }
        let taylor = Person {
            id: rng.next_uuid(),
            name: "Taylor".into(),
            relation: PersonRelation::Friend,
            ..Default::default()
        };
        let market = Place { id: rng.next_uuid(), name: "Steppe Market".into(), ..Default::default() };
        let cafe = Place { id: rng.next_uuid(), name: "Silk Road Cafe".into(), ..Default::default() };
        let trip_goal = Goal {
            id: rng.next_uuid(),
            name: trip_category.name.clone(),
            target_e4: AmountE4::whole(1_500),
            monthly_plan_e4: Some(AmountE4::whole(150)),
            subcategory_id: Some(trip_category.id),
            currency: CurrencyCode::usd(),
            ..Default::default()
        };
        let family_loan = Debt {
            id: rng.next_uuid(),
            direction: DebtDirection::IOwe,
            type_: DebtType::Personal,
            name: word("Family loan", "Заём у родных"),
            person_id: Some(lender.id),
            payments_are_expenses: false,
            origin: DebtOrigin::Existing,
            ..Default::default()
        };

        // The coming birthday and the New Year under way or coming, with their budgets, in the
        // series of the history.
        let birthday_id = rng.next_uuid();
        let new_year_id = rng.next_uuid();
        let birthday_series = rng.next_uuid();
        let new_year_series = rng.next_uuid();
        let events = Self::coming_events(
            set.last_day,
            &set.events,
            (birthday_id, new_year_id),
            (birthday_series, new_year_series),
            (word("Sam's birthday", "День рождения Сэма"), word("New Year", "Новый год")),
        );

        let due_once = calendar.adding_days(12, set.last_day);
        let one_off_id = rng.next_uuid();
        let one_off_amount = AmountE4::whole(rng.int(60, 120) * 100);
        let one_off = ScheduledPayment {
            id: one_off_id,
            name: word("Washing machine repair", "Ремонт стиральной машины"),
            kind: ScheduledKind::Bill,
            amount_e4: one_off_amount,
            category_id: Some(repairs.id),
            payment_method_id: Some(everyday.id),
            day: Some(due_once.day),
            next_date: Some(due_once),
            end_date: Some(due_once),
            remind_days_before: Some(3),
            ..Default::default()
        };

        // Every key has a count at the opening and at the sheet: ten of them.
        let key_count: usize =
            [&everyday, &cash_account, &travel_account, &multi, &tenge].iter().map(|a| a.currencies().len()).sum();
        let opening_id = rng.next_uuid();
        let opening_balance_ids = (0..key_count).map(|_| rng.next_uuid()).collect();
        let sheet_id = rng.next_uuid();
        let sheet_balance_ids = (0..key_count).map(|_| rng.next_uuid()).collect();
        let difference_id = rng.next_uuid();
        let difference_part_id = rng.next_uuid();
        let loan_line_id = rng.next_uuid();

        Some(SampleAccountsWriter {
            layer_seed,
            calendar: calendar.clone(),
            russian,
            now,
            base: set.clone(),
            span: days_between(set.first_day, set.last_day, calendar),
            categories_by_id,
            russia,
            kazakhstan,
            everyday,
            cash: cash_account,
            travel: travel_account,
            multi,
            tenge,
            reconcile_expense,
            reconcile_income,
            trip_category,
            taylor,
            market,
            cafe,
            trip_goal,
            family_loan,
            named,
            events,
            one_off,
            opening_id,
            opening_balance_ids,
            sheet_id,
            sheet_balance_ids,
            difference_id,
            difference_part_id,
            loan_line_id,
            added: Vec::new(),
            transfers: Vec::new(),
            links: Vec::new(),
            debt_entries: Vec::new(),
            expectations: set.expectations.clone(),
        })
    }

    fn write(mut self) -> SampleDataSet {
        self.life_in_kazakhstan();
        self.dollars_on_the_tenge_card();
        // After the spending they cover.
        self.top_ups();
        self.withdrawals();
        self.exchange();
        self.euro_purchase();
        self.charge_typed_by_hand();
        self.refunds();
        self.money_back();
        self.goal();
        self.borrow();

        let mut set = self.base.clone();
        set.account_groups = vec![self.russia.clone(), self.kazakhstan.clone()];
        let mut accounts: Vec<PaymentMethod> = self
            .base
            .payment_methods
            .iter()
            .map(|account| {
                if account.id == self.everyday.id {
                    self.everyday.clone()
                } else if account.id == self.cash.id {
                    self.cash.clone()
                } else if account.id == self.travel.id {
                    self.travel.clone()
                } else {
                    account.clone()
                }
            })
            .collect();
        accounts.push(self.multi.clone());
        accounts.push(self.tenge.clone());
        set.payment_methods = accounts;
        set.categories.extend([
            self.reconcile_expense.clone(),
            self.reconcile_income.clone(),
            self.trip_category.clone(),
        ]);
        set.people.push(self.taylor.clone());
        set.places.extend([self.market.clone(), self.cafe.clone()]);
        set.goals.push(self.trip_goal.clone());
        set.debts.push(self.family_loan.clone());
        set.debt_entries.extend(self.debt_entries.iter().cloned());
        let mut events: Vec<Event> = self.base.events.iter().chain(self.events.iter()).cloned().collect();
        events.sort_by(|left, right| left.start_date.cmp(&right.start_date).then(left.id.cmp(&right.id)));
        set.events = events;
        set.links.extend(self.links.iter().cloned());
        set.one_off_payments = vec![self.one_off.clone()];
        set.settings = BTreeMap::from([
            (AccountSettings::SETUP_KEY.to_string(), Setup::Done.raw_value().to_string()),
            (AccountSettings::DEFAULT_CURRENCY_KEY.to_string(), CurrencyCode::rub().code),
            (AccountSettings::TRANSFER_FEE_CATEGORY_KEY.to_string(), self.named.fees.id.uuid_string()),
            (PlanningSettings::RECONCILE_EXPENSE_CATEGORY_KEY.to_string(), self.reconcile_expense.id.uuid_string()),
            (PlanningSettings::RECONCILE_INCOME_CATEGORY_KEY.to_string(), self.reconcile_income.id.uuid_string()),
        ]);
        let mut transfers = self.transfers.clone();
        transfers.sort_by(|left, right| left.occurred_at.cmp(&right.occurred_at).then(left.id.cmp(&right.id)));
        set.transfers = transfers;
        self.count(&mut set);
        set.entries = Self::merged(&self.base.entries, &self.added);
        set.expectations = self.expectations.clone();
        set
    }

    /// The history's operations and the added ones in time order: of one moment, the history's
    /// first, each list in its own order.
    fn merged(history: &[TransactionEntry], layer: &[TransactionEntry]) -> Vec<TransactionEntry> {
        let mut all: Vec<&TransactionEntry> = history.iter().chain(layer.iter()).collect();
        // A stable sort by moment keeps the history first and each list in its own order.
        all.sort_by_key(|entry| entry.transaction.occurred_at);
        all.into_iter().cloned().collect()
    }

    // MARK: - Transfers

    /// Rubles sent from the everyday card to the tenge card every month, on the 3rd, for what the
    /// card spent since the last top-up, in round thousands: the bank converts at its own rate, up
    /// to 3 % under the fixed one, and the rubles cover that too.
    fn top_ups(&mut self) {
        let key = BalanceKey { account_id: self.tenge.id, currency: kzt() };
        let mut since = self.base.first_day;
        for day in self.monthly(3) {
            let mut rng = self.stream("top-up", day);
            let spent = self.spending(&key, since, day);
            since = day;
            let needed = Self::money(spent.decimal() * kzt_rate() * Decimal::from(103) / Decimal::from(100), 4);
            let sent = Self::rounded_up(needed, 1_000);
            let spread = -rng.int(100, 300);
            let received = Self::tenge_for(sent, spread, 10_000);
            let note = self.word("Top-up of the tenge card", "Пополнение карты в тенге");
            let (everyday, tenge) = (self.everyday.id, self.tenge.id);
            self.transfer(day, everyday, CurrencyCode::rub(), sent, tenge, kzt(), received, note, &mut rng);
        }
    }

    /// Cash from an ATM on the 5th of every month, for what cash paid since the last time in round
    /// thousands, with the bank's 1 % fee as an expense of its own in «Комиссии».
    fn withdrawals(&mut self) {
        let key = BalanceKey { account_id: self.cash.id, currency: CurrencyCode::rub() };
        let mut since = self.base.first_day;
        for day in self.monthly(5) {
            let mut rng = self.stream("withdrawal", day);
            let spent = self.spending(&key, since, day);
            since = day;
            let amount = AmountE4::whole(2_000).max(Self::rounded_up(spent, 1_000));
            let note = self.word("Cash withdrawal", "Снятие наличных");
            let (everyday, cash) = (self.everyday.id, self.cash.id);
            let made = self.transfer(
                day,
                everyday,
                CurrencyCode::rub(),
                amount,
                cash,
                CurrencyCode::rub(),
                amount,
                note,
                &mut rng,
            );
            let fee = AmountE4::new(amount.raw / 100);
            let mut part = LayerPart::new(Some(&self.named.fees.clone()), fee);
            part.by_system = true;
            let note = self.word("Withdrawal fee", "Комиссия за снятие");
            let account = self.everyday.clone();
            let entry = self.emit(
                TransactionKind::Expense,
                vec![part],
                &account,
                LayerEmit {
                    at: Some(made.occurred_at),
                    note: Some(note),
                    external_id: Some(OperationLink::TransferFee(made.id).external_id()),
                    ..Default::default()
                },
                &mut rng,
            );
            self.spend(&entry);
        }
    }

    /// The money paid from `key` from the start of `from` to the start of `to`, as the layer knows
    /// the history: what left it, whatever came in.
    fn spending(&self, key: &BalanceKey, from: DateOnly, to: DateOnly) -> AmountE4 {
        let start = self.calendar.start_of_day(from);
        let end = self.calendar.start_of_day(to);
        let mut spent = AmountE4::ZERO;
        for entry in self.base.entries.iter().chain(self.added.iter()) {
            let Some((move_key, at, amount)) = Self::movement(entry) else { continue };
            if move_key != *key || at < start || at >= end || amount.raw >= 0 {
                continue;
            }
            spent -= amount;
        }
        spent
    }

    /// Rubles changed into tenge inside the multi-currency account.
    fn exchange(&mut self) {
        let Some(day) = self.offset(4) else { return };
        let mut rng = self.stream("exchange", day);
        let sent = AmountE4::whole(rng.int(8, 12) * 1_000);
        let spread = -rng.int(50, 150);
        let received = Self::tenge_for(sent, spread, 10_000);
        let note = self.word("Currency exchange", "Обмен валюты");
        let multi = self.multi.id;
        self.transfer(day, multi, CurrencyCode::rub(), sent, multi, kzt(), received, note, &mut rng);
    }

    fn transfer(
        &mut self,
        day: DateOnly,
        source: Uuid,
        from_currency: CurrencyCode,
        sent: AmountE4,
        target: Uuid,
        to_currency: CurrencyCode,
        received: AmountE4,
        note: String,
        rng: &mut SeededRandom,
    ) -> Transfer {
        let id = rng.next_uuid();
        let moment = self.moment(day, rng);
        let made = Transfer {
            id,
            occurred_at: moment,
            from_account_id: source,
            from_currency,
            from_amount_e4: sent,
            to_account_id: target,
            to_currency,
            to_amount_e4: received,
            note: Some(note),
            created_at: moment,
            updated_at: moment,
            external_id: None,
            arrived_at: None,
            time_zone_id: None,
        };
        self.transfers.push(made.clone());
        made
    }

    // MARK: - Spending in Kazakhstan

    /// Groceries and coffee on the tenge card and a taxi from the tenge of the multi-currency
    /// account, every month: the money of a group out of the summary, spending like any other.
    fn life_in_kazakhstan(&mut self) {
        let tenge = self.tenge.clone();
        let multi = self.multi.clone();
        let (market, cafe) = (self.market.id, self.cafe.id);
        let specs: [(&str, i64, (i64, i64), Category, Option<Uuid>, &PaymentMethod); 3] = [
            ("groceries in tenge", 8, (400, 1_200), self.named.groceries.clone(), Some(market), &tenge),
            ("coffee in tenge", 18, (120, 250), self.named.coffee.clone(), Some(cafe), &tenge),
            ("taxi in tenge", 26, (150, 350), self.named.taxi.clone(), None, &multi),
        ];
        for (feature, day_of_month, (low, high), category, place, account) in specs {
            for day in self.monthly(day_of_month) {
                let mut rng = self.stream(feature, day);
                let amount = AmountE4::whole(rng.int(low, high) * 10);
                let entry = self.emit(
                    TransactionKind::Expense,
                    vec![LayerPart::new(Some(&category), amount)],
                    account,
                    LayerEmit {
                        day: Some(day),
                        currency: Some(kzt()),
                        rate: Some(kzt_rate()),
                        place_id: place,
                        ..Default::default()
                    },
                    &mut rng,
                );
                self.spend(&entry);
            }
        }
    }

    /// A purchase in euros from the account that holds euros.
    fn euro_purchase(&mut self) {
        let Some(day) = self.offset(8) else { return };
        let mut rng = self.stream("euros", day);
        let amount = AmountE4::new(rng.int(3_000, 9_000) * 100);
        let note = self.word("Online store", "Интернет-магазин");
        let multi = self.multi.clone();
        let parts = vec![LayerPart::new(Some(&self.named.clothing.clone()), amount)];
        let entry = self.emit(
            TransactionKind::Expense,
            parts,
            &multi,
            LayerEmit {
                day: Some(day),
                currency: Some(CurrencyCode::eur()),
                rate: Some(eur_rate()),
                note: Some(note),
                ..Default::default()
            },
            &mut rng,
        );
        self.spend(&entry);
    }

    /// Dollars paid with the tenge card, which does not hold them: the card was charged tenge, at
    /// the fixed rates through rubles and the bank's markup of up to 2 %.
    fn dollars_on_the_tenge_card(&mut self) {
        let Some(day) = self.offset(10) else { return };
        let mut rng = self.stream("dollars on the tenge card", day);
        let amount = AmountE4::new(rng.int(500, 2_000) * 100);
        let rubles = Self::money(amount.decimal() * usd_rate(), 4);
        let spread = rng.int(0, 200);
        let charged = Self::tenge_for(rubles, spread, 100);
        let note = self.word("VPS hosting", "Хостинг сервера");
        let tenge = self.tenge.clone();
        let parts = vec![LayerPart::new(Some(&self.named.hosting.clone()), amount)];
        let entry = self.emit(
            TransactionKind::Expense,
            parts,
            &tenge,
            LayerEmit {
                day: Some(day),
                currency: Some(CurrencyCode::usd()),
                rate: Some(usd_rate()),
                note: Some(note),
                leg: Some((kzt(), charged)),
                ..Default::default()
            },
            &mut rng,
        );
        self.spend(&entry);
    }

    /// Dollars paid with the everyday card, and the rubles the bank charged typed by hand from the
    /// statement, 3 % above the fixed rate: the charge is the operation's rubles, and its rate is
    /// the one the charge implies.
    fn charge_typed_by_hand(&mut self) {
        let Some(day) = self.offset(12) else { return };
        let mut rng = self.stream("charge typed by hand", day);
        let amount = AmountE4::new(rng.int(1_500, 4_000) * 100);
        let charged = Self::money(amount.decimal() * usd_rate() * Decimal::from(103) / Decimal::from(100), 2);
        let rate = decimal_math::round(charged.decimal() / amount.decimal(), 6).normalize();
        let mut part = LayerPart::new(Some(&self.named.electronics.clone()), amount);
        part.rubles = Some(charged);
        let note = self.word("Phone case", "Чехол для телефона");
        let everyday = self.everyday.clone();
        let entry = self.emit(
            TransactionKind::Expense,
            vec![part],
            &everyday,
            LayerEmit {
                day: Some(day),
                currency: Some(CurrencyCode::usd()),
                rate: Some(rate),
                note: Some(note),
                leg: Some((CurrencyCode::rub(), charged)),
                ..Default::default()
            },
            &mut rng,
        );
        self.spend(&entry);
    }

    // MARK: - Refunds of a purchase

    /// A purchase refunded whole; one of two parts of another refunded in part; and one refunded in
    /// the next month, which still makes the month of the purchase cheaper.
    fn refunds(&mut self) {
        let everyday = self.everyday.clone();
        if let (Some(bought), Some(returned)) = (self.offset(14), self.offset(19)) {
            let mut rng = self.stream("headphones", bought);
            let amount = AmountE4::whole(rng.int(50, 90) * 100);
            let note = self.word("Headphones", "Наушники");
            let parts = vec![LayerPart::new(Some(&self.named.electronics.clone()), amount)];
            let purchase = self.emit(
                TransactionKind::Expense,
                parts,
                &everyday,
                LayerEmit { day: Some(bought), note: Some(note), ..Default::default() },
                &mut rng,
            );
            self.spend(&purchase);
            let note = self.word("Headphones returned", "Возврат наушников");
            self.refund(&purchase.parts[0], &purchase, amount, returned, note, "headphones");
        }
        if let (Some(bought), Some(returned)) = (self.offset(15), self.offset(21)) {
            let mut rng = self.stream("clothes", bought);
            let clothing = self.named.clothing.clone();
            let mut jacket = LayerPart::new(Some(&clothing), AmountE4::whole(rng.int(40, 80) * 100));
            jacket.note = Some(self.word("Jacket", "Куртка"));
            let mut shoes = LayerPart::new(Some(&clothing), AmountE4::whole(rng.int(30, 60) * 100));
            shoes.note = Some(self.word("Shoes", "Ботинки"));
            let shoes_amount = shoes.amount;
            let note = self.word("Clothes", "Одежда");
            let purchase = self.emit(
                TransactionKind::Expense,
                vec![jacket, shoes],
                &everyday,
                LayerEmit { day: Some(bought), note: Some(note), ..Default::default() },
                &mut rng,
            );
            self.spend(&purchase);
            let back = AmountE4::whole(shoes_amount.raw / AmountE4::UNITS_PER_WHOLE * 3 / 10 / 10 * 10);
            let note = self.word("Part of the shoes back", "Часть денег за ботинки");
            self.refund(&purchase.parts[1], &purchase, back, returned, note, "clothes");
        }
        let first_month = self.calendar.days_in_month(self.base.first_day.month_key());
        if let (Some(bought), Some(returned)) = (self.offset(first_month - 2), self.offset(first_month + 3)) {
            let mut rng = self.stream("kettle", bought);
            let amount = AmountE4::whole(rng.int(15, 40) * 100);
            let note = self.word("Kettle", "Чайник");
            let parts = vec![LayerPart::new(Some(&self.named.household.clone()), amount)];
            let purchase = self.emit(
                TransactionKind::Expense,
                parts,
                &everyday,
                LayerEmit { day: Some(bought), note: Some(note), ..Default::default() },
                &mut rng,
            );
            self.spend(&purchase);
            let note = self.word("Kettle returned", "Возврат чайника");
            self.refund(&purchase.parts[0], &purchase, amount, returned, note, "kettle");
        }
    }

    /// A refund of `amount` of `part`, the way the refund sheet writes one: in the purchase's
    /// currency at its rate, onto its account, with the part's category, quality and people. It
    /// makes the purchase's month cheaper by its share of the part's rubles.
    fn refund(
        &mut self,
        part: &TransactionPart,
        purchase: &TransactionEntry,
        amount: AmountE4,
        day: DateOnly,
        note: String,
        key: &str,
    ) {
        let mut rng = self.stream(&format!("{key} returned"), day);
        let whole = amount == part.amount_e4;
        let rubles = if whole {
            part.amount_rub_e4
        } else {
            Self::money(amount.decimal() * part.amount_rub_e4.decimal() / part.amount_e4.decimal(), 4)
        };
        let category = part.category_id.and_then(|id| self.categories_by_id.get(&id).cloned());
        let mut taken = LayerPart::new(category.as_ref(), amount);
        taken.rubles = Some(rubles);
        taken.refund_of = Some(part.clone());
        let transaction = &purchase.transaction;
        let Some(account) =
            self.accounts_by_id().get(&transaction.payment_method_id.unwrap_or(self.everyday.id)).cloned()
        else {
            return;
        };
        self.emit(
            TransactionKind::Refund,
            vec![taken],
            &account,
            LayerEmit {
                day: Some(day),
                currency: Some(transaction.currency.clone()),
                rate: transaction.rate,
                note: Some(note),
                place_id: transaction.place_id,
                ..Default::default()
            },
            &mut rng,
        );
        let month = self.calendar.day_of(transaction.occurred_at).month_key();
        self.expectations.spend(
            -rubles,
            month,
            category.map(|c| c.parent_id.unwrap_or(c.id)),
            part.quality.unwrap_or(Quality::Neutral),
        );
    }

    // MARK: - Money back

    /// Taylor owes half of a dinner abroad in dollars and gives back exactly those dollars at
    /// another rate: the part closes whole, and the rubles of the rates' drift are neither income
    /// nor spending. Then half of a dinner in rubles, of which Taylor gives back 40 %: the part
    /// stays owed with the rest, and nothing is a shortfall.
    fn money_back(&mut self) {
        let restaurants = self.named.restaurants.clone();
        let taylor = self.taylor.id;
        if let (Some(dined), Some(paid)) = (self.offset(22), self.offset(27)) {
            let mut rng = self.stream("dinner abroad", dined);
            let total = AmountE4::new(rng.int(3_000, 6_000) * 2 * 100);
            let halves = total.split(2);
            let mine = LayerPart::new(Some(&restaurants), halves[0]);
            let mut theirs = LayerPart::new(Some(&restaurants), halves[1]);
            theirs.for_whom = ForWhom::Friends;
            theirs.owed_by = Some(taylor);
            theirs.status = Some(ReimbursementStatus::Returned);
            let note = self.word("Dinner abroad", "Ужин в поездке");
            let travel = self.travel.clone();
            let dinner = self.emit(
                TransactionKind::Expense,
                vec![mine, theirs],
                &travel,
                LayerEmit {
                    day: Some(dined),
                    currency: Some(CurrencyCode::usd()),
                    rate: Some(usd_rate()),
                    note: Some(note),
                    ..Default::default()
                },
                &mut rng,
            );
            self.spend(&dinner);
            let part = dinner.parts[1].clone();
            let mut back = LayerPart::new(None, part.amount_e4);
            back.for_person_id = Some(taylor);
            back.rubles = Some(Self::money(part.amount_e4.decimal() * money_back_usd_rate(), 4));
            let mut back_rng = self.stream("dinner abroad paid back", paid);
            let money = self.emit(
                TransactionKind::Reimbursement,
                vec![back],
                &travel,
                LayerEmit {
                    day: Some(paid),
                    currency: Some(CurrencyCode::usd()),
                    rate: Some(money_back_usd_rate()),
                    ..Default::default()
                },
                &mut back_rng,
            );
            self.links.push(ReimbursementLink {
                id: back_rng.next_uuid(),
                reimbursement_tx_id: money.transaction.id,
                part_id: part.id,
                amount_e4: part.amount_rub_e4,
            });
            let month = self.calendar.day_of(dinner.transaction.occurred_at).month_key();
            self.expectations.settle(part.amount_rub_e4, AmountE4::ZERO, month);
        }
        if let (Some(dined), Some(paid)) = (self.offset(30), self.offset(35)) {
            let mut rng = self.stream("dinner", dined);
            let total = AmountE4::whole(rng.int(240, 480) * 10);
            let halves = total.split(2);
            let mine = LayerPart::new(Some(&restaurants), halves[0]);
            let mut theirs = LayerPart::new(Some(&restaurants), halves[1]);
            theirs.for_whom = ForWhom::Friends;
            theirs.owed_by = Some(taylor);
            theirs.status = Some(ReimbursementStatus::Expected);
            let note = self.word("Dinner with Taylor", "Ужин с Taylor");
            let everyday = self.everyday.clone();
            let dinner = self.emit(
                TransactionKind::Expense,
                vec![mine, theirs],
                &everyday,
                LayerEmit { day: Some(dined), note: Some(note), ..Default::default() },
                &mut rng,
            );
            self.spend(&dinner);
            let part = dinner.parts[1].clone();
            let returned = AmountE4::new(part.amount_rub_e4.raw * 4 / 10);
            let mut back = LayerPart::new(None, returned);
            back.for_person_id = Some(taylor);
            let mut back_rng = self.stream("dinner paid back", paid);
            let money = self.emit(
                TransactionKind::Reimbursement,
                vec![back],
                &everyday,
                LayerEmit { day: Some(paid), ..Default::default() },
                &mut back_rng,
            );
            self.links.push(ReimbursementLink {
                id: back_rng.next_uuid(),
                reimbursement_tx_id: money.transaction.id,
                part_id: part.id,
                amount_e4: returned,
            });
            let month = self.calendar.day_of(dinner.transaction.occurred_at).month_key();
            self.expectations.settle_partly(returned, month);
        }
    }

    // MARK: - A goal in dollars

    /// Dollars put into the trip every month from the multi-currency account, and rubles once from
    /// the everyday card. Money put into a goal stays on the account: it moves no balance.
    ///
    /// The trip costs more than the history can put aside, so on the last day of any history the
    /// goal is on its way, never filled over.
    fn goal(&mut self) {
        let days = self.monthly(12);
        let most = AmountE4::whole(days.len() as i64 * 200 + 100);
        self.trip_goal.target_e4 = self.trip_goal.target_e4.max(Self::rounded_up(most, 500));
        let multi = self.multi.clone();
        for day in days {
            let mut rng = self.stream("trip fund", day);
            let amount = AmountE4::whole(rng.int(100, 200));
            let part = self.goal_part(amount);
            let note = self.trip_goal.name.clone();
            let entry = self.emit(
                TransactionKind::Expense,
                vec![part],
                &multi,
                LayerEmit {
                    day: Some(day),
                    currency: Some(CurrencyCode::usd()),
                    rate: Some(usd_rate()),
                    note: Some(note),
                    ..Default::default()
                },
                &mut rng,
            );
            self.spend(&entry);
        }
        let Some(day) = self.offset(16) else { return };
        let mut rng = self.stream("trip fund in rubles", day);
        let part = self.goal_part(AmountE4::whole(5_000));
        let note = self.trip_goal.name.clone();
        let everyday = self.everyday.clone();
        let entry = self.emit(
            TransactionKind::Expense,
            vec![part],
            &everyday,
            LayerEmit { day: Some(day), note: Some(note), ..Default::default() },
            &mut rng,
        );
        self.spend(&entry);
    }

    fn goal_part(&self, amount: AmountE4) -> LayerPart {
        let mut part = LayerPart::new(Some(&self.trip_category), amount);
        part.goal_id = Some(self.trip_goal.id);
        part
    }

    // MARK: - Money borrowed through the journal

    /// Money borrowed from the family, put into cash: a line of the debt's journal with its account
    /// and its moment, and no operation.
    fn borrow(&mut self) {
        let Some(day) = self.offset(24) else { return };
        let mut rng = self.stream("family loan", day);
        let occurred_at = self.moment(day, &mut rng);
        self.debt_entries.push(DebtEntry {
            id: self.loan_line_id,
            debt_id: self.family_loan.id,
            date: Some(day),
            description: Some(self.family_loan.name.clone()),
            amount_e4: AmountE4::whole(30_000),
            kind: DebtEntryKind::Borrowed,
            payment_method_id: Some(self.cash.id),
            occurred_at: Some(occurred_at),
            ..Default::default()
        });
    }

    // MARK: - Counts

    /// The opening count of every account and currency on the first day, and the sheet two weeks
    /// before the last day that finds 350 ₽ less cash than expected and writes the difference —
    /// with the money of each key at the end kept in `account_expectations`.
    ///
    /// An opening balance is whatever keeps the key above zero all along: its lowest point after
    /// the opening, plus a margin, and never below a round amount of its currency.
    fn count(&mut self, set: &mut SampleDataSet) {
        let keys = Self::keys(&set.payment_methods);
        let opening_at = self.calendar.start_of_day(self.base.first_day).adding_seconds(1);
        let sheet_day = self.calendar.adding_days(-14, self.base.last_day);
        let sheet_at =
            (self.span >= 30).then(|| self.calendar.start_of_day(sheet_day).adding_seconds(23 * 3_600 + 30 * 60));
        let cash_rubles = BalanceKey { account_id: self.cash.id, currency: CurrencyCode::rub() };

        let real = self.movements(opening_at);
        // The cash found short at the sheet is gone from then on: the balances after it start
        // from what was counted.
        let mut moves = real.clone();
        if let Some(sheet_at) = sheet_at {
            moves.entry(cash_rubles.clone()).or_default().push((sheet_at, CASH_SHORT));
        }

        let mut opening: BTreeMap<BalanceKey, AmountE4> = BTreeMap::new();
        for key in &keys {
            let mut lowest = AmountE4::ZERO;
            let mut running = AmountE4::ZERO;
            for (_, amount) in Self::by_moment(moves.get(key).map(Vec::as_slice).unwrap_or(&[])) {
                running += amount;
                lowest = lowest.min(running);
            }
            let (nominal, margin, step) = Self::opening_rule(&key.currency);
            opening.insert(key.clone(), Self::rounded_up(nominal.max(margin - lowest), step));
        }

        // The starting balances are the setup of the accounts, and the sheet records its
        // difference: neither draws from the random stream, so the history stays the same.
        let opening_count = Reconciliation {
            id: self.opening_id,
            date: self.base.first_day,
            reconciled_at: Some(opening_at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Opening,
            origin: Some(ReconciliationOrigin::Setup),
            ..Default::default()
        };
        set.reconciliations = vec![opening_count];
        set.reconciled_balances = keys
            .iter()
            .zip(&self.opening_balance_ids)
            .map(|(key, id)| ReconciledBalance {
                id: *id,
                reconciliation_id: self.opening_id,
                account_id: key.account_id,
                currency: key.currency.clone(),
                actual_e4: opening.get(key).copied().unwrap_or_default(),
                ..Default::default()
            })
            .collect();

        let mut closing: BTreeMap<BalanceKey, AmountE4> = BTreeMap::new();
        let all_keys: BTreeSet<BalanceKey> = keys.iter().cloned().chain(moves.keys().cloned()).collect();
        for key in all_keys {
            let total = AmountE4::sum(
                moves.get(&key).map(|m| m.iter().map(|(_, a)| *a).collect::<Vec<_>>()).unwrap_or_default(),
            );
            closing.insert(key.clone(), opening.get(&key).copied().unwrap_or_default() + total);
        }
        set.account_expectations = closing;

        let Some(sheet_at) = sheet_at else { return };
        let sheet = Reconciliation {
            id: self.sheet_id,
            date: sheet_day,
            reconciled_at: Some(sheet_at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Accounts,
            ..Default::default()
        };
        set.reconciliations.push(sheet);
        for (key, id) in keys.iter().zip(self.sheet_balance_ids.clone()) {
            let before = AmountE4::sum(
                real.get(key)
                    .map(|m| m.iter().filter(|(at, _)| *at <= sheet_at).map(|(_, a)| *a).collect::<Vec<_>>())
                    .unwrap_or_default(),
            );
            let expected = opening.get(key).copied().unwrap_or_default() + before;
            let short = *key == cash_rubles;
            set.reconciled_balances.push(ReconciledBalance {
                id,
                reconciliation_id: self.sheet_id,
                account_id: key.account_id,
                currency: key.currency.clone(),
                actual_e4: if short { expected + CASH_SHORT } else { expected },
                expected_e4: Some(expected),
                difference_e4: Some(if short { CASH_SHORT } else { AmountE4::ZERO }),
                transaction_id: short.then_some(self.difference_id),
                records_difference: Some(true),
            });
            if !short {
                continue;
            }
            // The difference, the way the reconciliation sheet records it: an expense in «Сверка»
            // on the account that was short, a line of the books that moves no money.
            let transaction = Transaction {
                id: self.difference_id,
                kind: TransactionKind::Expense,
                occurred_at: sheet_at,
                amount_e4: -CASH_SHORT,
                amount_rub_e4: -CASH_SHORT,
                payment_method_id: Some(self.cash.id),
                external_id: Some(
                    OperationLink::ReconciledBalance { reconciliation: self.sheet_id, balance: id }.external_id(),
                ),
                created_at: sheet_at,
                updated_at: sheet_at,
                ..Default::default()
            };
            let part = TransactionPart {
                id: self.difference_part_id,
                transaction_id: self.difference_id,
                category_id: Some(self.reconcile_expense.id),
                category_source: CategorySource::System,
                quality: Some(Quality::Neutral),
                quality_source: Some(QualitySource::Category),
                amount_e4: -CASH_SHORT,
                amount_rub_e4: -CASH_SHORT,
                ..Default::default()
            };
            self.added.push(TransactionEntry { transaction, parts: vec![part] });
            // A counted shortfall adjusts the balance, not the month's spending.
        }
    }

    /// Every movement of money on every key after `start`, as the layer knows the history: an
    /// operation moves its account — by what the account was charged when it does not hold the
    /// currency — down for a purchase and up for anything else; not when it was deleted, not a
    /// line of the books, not a purchase on credit, not money put into a goal. A transfer moves
    /// both of its ends. Of the journals, only the money borrowed here moves an account.
    fn movements(&self, start: Instant) -> BTreeMap<BalanceKey, Vec<Move>> {
        let mut moves: BTreeMap<BalanceKey, Vec<Move>> = BTreeMap::new();
        let mut add = |key: BalanceKey, at: Instant, amount: AmountE4| {
            if at > start {
                moves.entry(key).or_default().push((at, amount));
            }
        };
        for entry in self.base.entries.iter().chain(self.added.iter()) {
            if let Some((key, at, amount)) = Self::movement(entry) {
                add(key, at, amount);
            }
        }
        for made in &self.transfers {
            add(
                BalanceKey { account_id: made.from_account_id, currency: made.from_currency.clone() },
                made.occurred_at,
                -made.from_amount_e4,
            );
            add(
                BalanceKey { account_id: made.to_account_id, currency: made.to_currency.clone() },
                made.occurred_at,
                made.to_amount_e4,
            );
        }
        for line in &self.debt_entries {
            let (Some(account_id), Some(at)) = (line.payment_method_id, line.occurred_at) else { continue };
            add(BalanceKey { account_id, currency: self.family_loan.currency.clone() }, at, line.amount_e4);
        }
        moves
    }

    /// How one operation moves the money of its account, by the rules of `movements`; `None` when
    /// it moves none.
    fn movement(entry: &TransactionEntry) -> Option<(BalanceKey, Instant, AmountE4)> {
        let transaction = &entry.transaction;
        if transaction.deleted_at.is_some() {
            return None;
        }
        let account_id = transaction.payment_method_id?;
        if let Some(key) = &transaction.external_id
            && (key.starts_with("reimb:") || key.starts_with("reconcile:"))
        {
            return None;
        }
        if transaction.kind == TransactionKind::Expense && transaction.credit_debt_id.is_some() {
            return None;
        }
        if !entry.parts.is_empty() && entry.parts.iter().all(|p| p.goal_id.is_some()) {
            return None;
        }
        let currency = transaction.account_currency.clone().unwrap_or_else(|| transaction.currency.clone());
        let amount = transaction.account_amount_e4.unwrap_or(transaction.amount_e4);
        Some((
            BalanceKey { account_id, currency },
            transaction.occurred_at,
            if transaction.kind == TransactionKind::Expense { -amount } else { amount },
        ))
    }

    // MARK: - Writing one operation

    fn emit(
        &mut self,
        kind: TransactionKind,
        specs: Vec<LayerPart>,
        account: &PaymentMethod,
        options: LayerEmit,
        rng: &mut SeededRandom,
    ) -> TransactionEntry {
        let id = rng.next_uuid();
        let occurred_at = match options.at {
            Some(at) => at,
            None => self.moment(options.day.unwrap_or(self.base.first_day), rng),
        };
        let rate = options.rate;
        let mut parts = Vec::with_capacity(specs.len());
        for spec in &specs {
            let rubles = match (spec.rubles, rate) {
                (Some(rubles), _) => rubles,
                (None, Some(rate)) => Self::money(spec.amount.decimal() * rate, 4),
                (None, None) => spec.amount,
            };
            let mut quality = None;
            let mut quality_source = None;
            if kind == TransactionKind::Expense || kind == TransactionKind::Refund {
                if let Some(taken) = &spec.refund_of {
                    quality = taken.quality;
                    quality_source = taken.quality_source;
                } else if spec.goal_id.is_some() {
                    quality = Some(Quality::Good);
                    quality_source = Some(QualitySource::System);
                } else {
                    quality = Some(spec.category.as_ref().map(|c| self.rule_quality(c)).unwrap_or(Quality::Neutral));
                    quality_source = Some(QualitySource::Category);
                }
            }
            let taken = spec.refund_of.as_ref();
            parts.push(TransactionPart {
                id: rng.next_uuid(),
                transaction_id: id,
                category_id: spec.category.as_ref().map(|c| c.id),
                category_source: if spec.by_system { CategorySource::System } else { CategorySource::Manual },
                quality,
                quality_source,
                amount_e4: spec.amount,
                amount_rub_e4: rubles,
                for_whom: taken.map(|t| t.for_whom).unwrap_or(spec.for_whom),
                for_person_id: taken.and_then(|t| t.for_person_id).or(spec.for_person_id),
                reimbursable: spec.owed_by.is_some(),
                debtor_person_id: spec.owed_by,
                reimbursement_status: spec.owed_by.map(|_| spec.status.unwrap_or(ReimbursementStatus::Expected)),
                event_id: taken.and_then(|t| t.event_id),
                goal_id: spec.goal_id,
                note: spec.note.clone(),
                refund_of_part_id: taken.map(|t| t.id),
                ..Default::default()
            });
        }
        let day = self.calendar.day_of(occurred_at);
        let entry = TransactionEntry {
            transaction: Transaction {
                id,
                kind,
                occurred_at,
                currency: options.currency.unwrap_or_else(CurrencyCode::rub),
                amount_e4: AmountE4::sum(parts.iter().map(|p: &TransactionPart| p.amount_e4)),
                rate,
                rate_date: rate.map(|_| day),
                rate_source: rate.map(|_| RateSource::Manual),
                amount_rub_e4: AmountE4::sum(parts.iter().map(|p: &TransactionPart| p.amount_rub_e4)),
                note: options.note,
                place_id: options.place_id,
                payment_method_id: Some(account.id),
                account_currency: options.leg.as_ref().map(|(currency, _)| currency.clone()),
                account_amount_e4: options.leg.as_ref().map(|(_, amount)| *amount),
                external_id: options.external_id,
                created_at: occurred_at,
                updated_at: occurred_at,
                ..Default::default()
            },
            parts,
        };
        self.added.push(entry.clone());
        entry
    }

    /// Adds a purchase to the known answers: my spending, but a part paid for somebody else is
    /// theirs until it comes back.
    fn spend(&mut self, entry: &TransactionEntry) {
        let month = self.calendar.day_of(entry.transaction.occurred_at).month_key();
        for part in &entry.parts {
            let category = part.category_id.and_then(|id| self.categories_by_id.get(&id));
            if part.reimbursable
                && let Some(status) = part.reimbursement_status
            {
                self.expectations.pay_for_others(part.amount_rub_e4, month, status);
                continue;
            }
            let root = category.map(|c| c.parent_id.unwrap_or(c.id));
            self.expectations.spend(part.amount_rub_e4, month, root, part.quality.unwrap_or(Quality::Neutral));
        }
    }

    /// The quality the rules give a part of this category: its own, else its parent's, else
    /// neutral.
    fn rule_quality(&self, category: &Category) -> Quality {
        if let Some(quality) = category.quality {
            return quality;
        }
        category
            .parent_id
            .and_then(|parent| self.categories_by_id.get(&parent))
            .and_then(|parent| parent.quality)
            .unwrap_or(Quality::Neutral)
    }

    // MARK: - Days and moments

    /// The day `offset` days after the first day, while it is before the last day.
    fn offset(&self, offset: i64) -> Option<DateOnly> {
        (offset >= 0 && offset < self.span).then(|| self.calendar.adding_days(offset, self.base.first_day))
    }

    /// `day` of every month of the history, before its last day.
    fn monthly(&self, day: i64) -> Vec<DateOnly> {
        let mut days = Vec::new();
        let mut month = self.base.first_day.month_key();
        while month <= self.base.last_day.month_key() {
            let date = DateOnly::new(month.year, month.month, day);
            if date >= self.base.first_day && date < self.base.last_day {
                days.push(date);
            }
            month = month.next();
        }
        days
    }

    /// A random stream for one row of the layer, keyed by what the row is — its feature and its
    /// day — and not by how many rows were drawn before it.
    fn stream(&self, feature: &str, day: DateOnly) -> SeededRandom {
        SeededRandom::new(self.layer_seed ^ fnv1a(&format!("{feature}|{}", day.iso())))
    }

    /// A time of day between 09:00 and 21:59, never after `now`.
    fn moment(&self, day: DateOnly, rng: &mut SeededRandom) -> Instant {
        let hours = rng.int(9, 21);
        let minutes = rng.int(0, 59);
        let drawn = self.calendar.start_of_day(day).adding_seconds(hours * 3_600 + minutes * 60);
        match self.now {
            Some(now) => drawn.min(now),
            None => drawn,
        }
    }

    fn accounts_by_id(&self) -> HashMap<Uuid, PaymentMethod> {
        let mut accounts = HashMap::new();
        for account in [&self.everyday, &self.cash, &self.travel, &self.multi, &self.tenge]
            .into_iter()
            .chain(self.base.payment_methods.iter())
        {
            accounts.entry(account.id).or_insert_with(|| account.clone());
        }
        accounts
    }

    fn word(&self, english: &str, russian: &str) -> String {
        if self.russian { russian.to_string() } else { english.to_string() }
    }

    // MARK: - Money

    /// Tenge for `rubles` at the fixed rate, moved by `spread_bp` hundredths of a percent, rounded
    /// half away from zero to whole `step`s of stored units (a tenge is 10 000, a tiyn 100).
    fn tenge_for(rubles: AmountE4, spread_bp: i64, step: i64) -> AmountE4 {
        let exact = rubles.decimal() / kzt_rate() * Decimal::from(10_000 + spread_bp) / Decimal::from(10_000);
        let per_whole = Decimal::from(AmountE4::UNITS_PER_WHOLE / step);
        Self::money(decimal_math::round(exact * per_whole, 0) / per_whole, 4)
    }

    /// `value` in stored units, rounded half away from zero to `scale` decimals.
    pub(crate) fn money(value: Decimal, scale: i64) -> AmountE4 {
        AmountE4::from_decimal(decimal_math::round(value, scale)).unwrap_or(AmountE4::ZERO)
    }

    /// `amount` rounded up to whole `step`s of its currency.
    fn rounded_up(amount: AmountE4, step: i64) -> AmountE4 {
        let unit = step * AmountE4::UNITS_PER_WHOLE;
        let steps = (amount.raw + unit - 1) / unit;
        AmountE4::new(1.max(steps) * unit)
    }

    /// A round opening balance of a currency, the margin kept above the lowest point, and the step
    /// the balance is rounded up to.
    fn opening_rule(currency: &CurrencyCode) -> (AmountE4, AmountE4, i64) {
        match currency.code.as_str() {
            "RUB" => (AmountE4::whole(30_000), AmountE4::whole(5_000), 100),
            "USD" => (AmountE4::whole(300), AmountE4::whole(50), 10),
            "EUR" => (AmountE4::whole(200), AmountE4::whole(50), 10),
            _ => (AmountE4::whole(150_000), AmountE4::whole(20_000), 1_000),
        }
    }

    /// The movements of one key summed by moment, oldest first: a balance is known between
    /// moments, not inside one.
    fn by_moment(moves: &[Move]) -> Vec<Move> {
        let mut sums: BTreeMap<Instant, AmountE4> = BTreeMap::new();
        for (at, amount) in moves {
            *sums.entry(*at).or_default() += *amount;
        }
        sums.into_iter().collect()
    }

    /// Every live account × each of its currencies, in the order of `BalanceKey`.
    pub(crate) fn keys(accounts: &[PaymentMethod]) -> Vec<BalanceKey> {
        let mut keys: Vec<BalanceKey> = accounts
            .iter()
            .filter(|a| !a.archived)
            .flat_map(|account| {
                account.currencies().into_iter().map(move |currency| BalanceKey { account_id: account.id, currency })
            })
            .collect();
        keys.sort();
        keys
    }

    // MARK: - Coming events

    /// The next birthday of the history's series after `last`, and the New Year under way or next
    /// that the history holds none of, each with a budget. A history too short for a birthday
    /// starts a series.
    fn coming_events(
        last: DateOnly,
        events: &[Event],
        ids: (Uuid, Uuid),
        series: (Uuid, Uuid),
        names: (String, String),
    ) -> Vec<Event> {
        let birthday = events.iter().rev().find(|e| e.kind == EventKind::Birthday);
        let date = match birthday {
            Some(birthday) => {
                let this = DateOnly::new(last.year, birthday.start_date.month, birthday.start_date.day);
                let next = DateOnly::new(last.year + 1, birthday.start_date.month, birthday.start_date.day);
                if this > last { this } else { next }
            }
            None => CalendarContext::utc().adding_days(40, last),
        };
        let new_year = events.iter().rev().find(|e| e.kind == EventKind::NewYear);
        // The first that has not ended by the last day and is not the history's.
        let held: BTreeSet<DateOnly> =
            events.iter().filter(|e| e.kind == EventKind::NewYear).map(|e| e.start_date).collect();
        let mut year = if last.month == 1 { last.year - 1 } else { last.year };
        while DateOnly::new(year + 1, 1, 1) < last || held.contains(&DateOnly::new(year, 12, 28)) {
            year += 1;
        }
        vec![
            Event {
                id: ids.0,
                name: birthday.map(|b| b.name.clone()).unwrap_or(names.0),
                kind: EventKind::Birthday,
                start_date: date,
                end_date: date,
                budget_e4: Some(AmountE4::whole(15_000)),
                recurring_yearly: true,
                series_id: Some(birthday.and_then(|b| b.series_id).unwrap_or(series.0)),
                ..Default::default()
            },
            Event {
                id: ids.1,
                name: new_year.map(|n| n.name.clone()).unwrap_or(names.1),
                kind: EventKind::NewYear,
                start_date: DateOnly::new(year, 12, 28),
                end_date: DateOnly::new(year + 1, 1, 1),
                budget_e4: Some(AmountE4::whole(30_000)),
                recurring_yearly: true,
                series_id: Some(new_year.and_then(|n| n.series_id).unwrap_or(series.1)),
                ..Default::default()
            },
        ]
    }
}

/// FNV-1a over the UTF-8 bytes: the same number on every platform and in every run.
pub fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}
