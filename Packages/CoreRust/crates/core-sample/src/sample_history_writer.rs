//! Port of CoreSample/SampleHistoryWriter.swift.

use std::collections::HashMap;

use core_accounting::OperationLink;
use core_accounting::debt_rules::DebtRules;
use core_kit::kit::decimal_math;
use core_kit::model::{
    Category, CategoryKind, CategorySource, Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtOrigin, DebtType, Event,
    EventKind, ForWhom, Goal, PaymentMethod, PaymentMethodKind, Person, PersonRelation, Place, Quality, QualitySource,
    RateSource, ReimbursementLink, ReimbursementStatus, Template, Transaction, TransactionEntry, TransactionKind,
    TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Instant, MonthKey, Uuid};

use crate::sample_catalog::SampleCatalog;
use crate::sample_data_set::{SampleDataSet, days_between};
use crate::sample_expectations::SampleExpectations;
use crate::sample_planning::SamplePlanning;
use crate::seeded_random::SeededRandom;

/// The rent and the mobile plan, paid on the same day every month: the sample's planning
/// schedules them as they are (`SamplePlanning`).
pub(crate) const RENT_DAY: i64 = 1;
pub(crate) const RENT: AmountE4 = AmountE4::whole(45_000);
pub(crate) const MOBILE_DAY: i64 = 7;
pub(crate) const MOBILE: AmountE4 = AmountE4::whole(650);

const LOAN_PAYMENT: AmountE4 = AmountE4::whole(15_000);
const LOAN_PAYDAY: i64 = 25;
const PHONE_INSTALMENT: AmountE4 = AmountE4::whole(8_000);
const PHONE_PRICE: AmountE4 = AmountE4::whole(48_000);
const PHONE_OFFSET: i64 = 11;

/// How the history rates one part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rating {
    /// The quality of the category, stored — what the ↓ panel gives every part.
    ByCategory,
    /// My own rating, stored with source `manual`.
    ByHand(Quality),
    /// No quality stored: the rules decide it when the numbers are made.
    Unrated,
    /// A goal contribution: always good, source `system`.
    Goal,
}

/// One part as the history means it.
#[derive(Debug, Clone)]
struct PartSpec {
    category: Option<Category>,
    amount: AmountE4,
    rating: Rating,
    /// The synthetic history stands in for operations the owner typed, so its parts are filed the
    /// way the owner files them — by hand. `system` means the application put the category there
    /// from a rule of its own (a debt payment into Loans, a reimbursement into Surcharges).
    category_source: CategorySource,
    for_whom: ForWhom,
    for_person_id: Option<Uuid>,
    /// Set for a part paid for somebody else: who owes it.
    owed_by: Option<Uuid>,
    status: Option<ReimbursementStatus>,
    event_id: Option<Uuid>,
    goal_id: Option<Uuid>,
}

impl PartSpec {
    fn new(category: Option<&Category>, amount: AmountE4) -> Self {
        PartSpec {
            category: category.cloned(),
            amount,
            rating: Rating::ByCategory,
            category_source: CategorySource::Manual,
            for_whom: ForWhom::Me,
            for_person_id: None,
            owed_by: None,
            status: None,
            event_id: None,
            goal_id: None,
        }
    }

    fn of(category: &Category, amount: AmountE4) -> Self {
        Self::new(Some(category), amount)
    }

    fn uncategorize(&mut self) {
        self.category = None;
        self.category_source = CategorySource::Manual;
        self.rating = Rating::Unrated;
    }
}

/// How much a friend gives back of a part they owe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Payback {
    Exact,
    /// Fewer rubles come back than the part cost.
    Short,
    /// More come back: the rest is a surplus.
    Over,
}

/// What becomes of the part a friend owes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Returned(Payback),
    WrittenOff,
    Waiting,
}

#[derive(Debug, Clone)]
struct PendingReturn {
    due: DateOnly,
    part_id: Uuid,
    occurred_at: Instant,
    /// The month of the purchase: what comes back counts there.
    month: MonthKey,
    rubles: AmountE4,
    category: Option<Category>,
    for_whom: ForWhom,
    for_person_id: Option<Uuid>,
    debtor: Uuid,
    event_id: Option<Uuid>,
    description: Option<String>,
    /// Rubles on top of the part (a surplus) or missing from it (a shortfall).
    adjustment: AmountE4,
}

#[derive(Debug, Clone)]
struct PendingRefund {
    due: DateOnly,
    parts: Vec<PartSpec>,
    note: String,
}

#[derive(Debug, Clone, Default)]
struct MonthPlan {
    salary_day: i64,
    side_job_day: Option<i64>,
    travel_cashback: bool,
    interest: bool,
    family_day: Option<i64>,
    goal_day: Option<i64>,
}

struct Named {
    groceries: Category,
    coffee: Category,
    restaurants: Category,
    taxi: Category,
    public_transport: Category,
    fuel: Category,
    parking: Category,
    fines: Category,
    rent: Category,
    utilities: Category,
    household: Category,
    mobile: Category,
    internet: Category,
    ai_services: Category,
    pharmacy: Category,
    clothing: Category,
    electronics: Category,
    bars: Category,
    cinema: Category,
    gifts: Category,
    travel: Category,
    fees: Category,
    loans: Category,
    goal: Category,
    loan: Category,
    work: Category,
    side_jobs: Category,
    family: Category,
    cashback: Category,
    interest: Category,
    surcharges: Category,
}

struct Cast {
    alex: Person,
    robin: Person,
    sam: Person,
    jordan: Person,
    kim: Person,
}

impl Cast {
    fn all(&self) -> Vec<Person> {
        vec![self.alex.clone(), self.robin.clone(), self.sam.clone(), self.jordan.clone(), self.kim.clone()]
    }
}

struct Places {
    groceries: Vec<Place>,
    coffee: Vec<Place>,
    dining: Vec<Place>,
    bars: Vec<Place>,
    electronics: Place,
    pharmacy: Place,
    gifts: Place,
}

impl Places {
    fn all(&self) -> Vec<Place> {
        let mut all = Vec::new();
        all.extend(self.groceries.iter().cloned());
        all.extend(self.coffee.iter().cloned());
        all.extend(self.dining.iter().cloned());
        all.extend(self.bars.iter().cloned());
        all.extend([self.electronics.clone(), self.pharmacy.clone(), self.gifts.clone()]);
        all
    }
}

/// What one call of `emit` says beyond its kind, day and parts.
#[derive(Default)]
struct Emit<'a> {
    at: Option<Instant>,
    currency: Option<CurrencyCode>,
    note: Option<String>,
    place: Option<&'a Place>,
    method: Option<&'a PaymentMethod>,
    period_month: Option<MonthKey>,
    debt_id: Option<Uuid>,
    credit_debt_id: Option<Uuid>,
    external_id: Option<String>,
    /// False for a payment that only moves a debt.
    not_spending: bool,
    may_vanish: bool,
    force_deleted: bool,
    id: Option<Uuid>,
}

/// Writes one synthetic history day by day, oldest first, and keeps its known answers as it goes
/// (`SampleExpectations`): every operation states what it means — my purchase, a refund, a part
/// for a friend that will be written off, a payment that is not spending — and the money lands in
/// the right figure the moment the operation is written.
pub(crate) struct SampleHistoryWriter {
    rng: SeededRandom,
    calendar: CalendarContext,
    russian: bool,
    density: i64,
    first_day: DateOnly,
    last_day: DateOnly,
    /// The moment the set is made, when the last day is today: nothing is written after it.
    now: Option<Instant>,
    /// Days from the first day to the last one.
    span: i64,

    categories: Vec<Category>,
    categories_by_id: HashMap<Uuid, Category>,
    named: Named,
    rent_payment_id: Uuid,
    mobile_payment_id: Uuid,
    people: Cast,
    places: Places,
    main_card: PaymentMethod,
    cash: PaymentMethod,
    travel_card: PaymentMethod,
    goal: Goal,
    bank_loan: Debt,
    phone: Debt,
    phone_day: Option<DateOnly>,
    events: Vec<Event>,
    trips: Vec<Event>,
    birthdays: HashMap<DateOnly, Event>,
    new_years: HashMap<DateOnly, Event>,

    entries: Vec<TransactionEntry>,
    links: Vec<ReimbursementLink>,
    debts: Vec<Debt>,
    debt_entries: Vec<DebtEntry>,
    expectations: SampleExpectations,

    /// The operations of the day being written; they join `entries` in time order.
    today: Vec<(Instant, TransactionEntry)>,
    plan: MonthPlan,
    returns: Vec<PendingReturn>,
    refunds: Vec<PendingRefund>,
    phone_payments: i64,
    /// Operations written so far, and how many of them I deleted.
    written: i64,
    vanished: i64,
}

impl SampleHistoryWriter {
    pub(crate) fn new(
        seed: u64,
        first_day: DateOnly,
        last_day: DateOnly,
        now: Option<Instant>,
        calendar: &CalendarContext,
        language: &str,
        density: i64,
    ) -> Self {
        let mut rng = SeededRandom::new(seed);
        let russian = language.to_lowercase().starts_with("ru");
        let word = |english: &str, russian_text: &str| -> String {
            if russian { russian_text.to_string() } else { english.to_string() }
        };
        let span = days_between(first_day, last_day, calendar);

        // The whole starter tree, system categories included, plus what the dictionaries add
        // under Goals and Loans — the way the app files a goal and a loan.
        let seeds = SampleCatalog::category_seeds();
        let mut categories = SampleCatalog::make_categories(language, &seeds, &mut || rng.next_uuid());
        let mut lookup: HashMap<(CategoryKind, &str), Category> = HashMap::new();
        for (seed, category) in seeds.iter().zip(categories.iter()) {
            lookup.insert((seed.kind, seed.english), category.clone());
        }
        let category = |english: &str, kind: CategoryKind| -> Category {
            match lookup.get(&(kind, english)) {
                Some(found) => found.clone(),
                None => panic!("missing starter category {english}"),
            }
        };
        let expense = |english: &str| category(english, CategoryKind::Expense);
        let goal_subcategory = Category {
            id: rng.next_uuid(),
            parent_id: Some(expense("Goals").id),
            kind: CategoryKind::Expense,
            name: word("New laptop", "Новый ноутбук"),
            sort: 0,
            ..Default::default()
        };
        let loan_subcategory = Category {
            id: rng.next_uuid(),
            parent_id: Some(expense("Loans").id),
            kind: CategoryKind::Expense,
            name: word("Bank loan", "Кредит в банке"),
            sort: 0,
            ..Default::default()
        };
        categories.push(goal_subcategory.clone());
        categories.push(loan_subcategory.clone());
        let categories_by_id: HashMap<Uuid, Category> = categories.iter().map(|c| (c.id, c.clone())).collect();
        // Derived, not drawn: asking the random source for it here would shift every draw after it.
        let rent_payment_id = SamplePlanning::rent_payment_id(&categories);
        let mobile_payment_id = SamplePlanning::mobile_payment_id(&categories);
        let income = |english: &str| category(english, CategoryKind::Income);
        let named = Named {
            groceries: expense("Groceries"),
            coffee: expense("Coffee shops"),
            restaurants: expense("Restaurants"),
            taxi: expense("Taxi"),
            public_transport: expense("Public transport"),
            fuel: expense("Fuel"),
            parking: expense("Parking"),
            fines: expense("Fines"),
            rent: expense("Rent"),
            utilities: expense("Utilities"),
            household: expense("Household"),
            mobile: expense("Mobile"),
            internet: expense("Home internet"),
            ai_services: expense("AI services"),
            pharmacy: expense("Pharmacy"),
            clothing: expense("Clothing"),
            electronics: expense("Electronics"),
            bars: expense("Bars"),
            cinema: expense("Cinema"),
            gifts: expense("Gifts"),
            travel: expense("Travel"),
            fees: expense("Fees"),
            loans: expense("Loans"),
            goal: goal_subcategory.clone(),
            loan: loan_subcategory.clone(),
            work: income("Work"),
            side_jobs: income("Side jobs"),
            family: income("Family"),
            cashback: income("Cashback"),
            interest: income("Interest"),
            surcharges: income("Surcharges"),
        };

        // An obviously fictional, neutral cast.
        let mut person = |name: &str, relation: PersonRelation| Person {
            id: rng.next_uuid(),
            name: name.to_string(),
            relation,
            ..Default::default()
        };
        let people = Cast {
            alex: person("Alex", PersonRelation::Friend),
            robin: person("Robin", PersonRelation::Friend),
            sam: person("Sam", PersonRelation::Partner),
            jordan: person("Jordan", PersonRelation::Family),
            kim: person("Kim", PersonRelation::Family),
        };
        let mut place = |name: &str| Place { id: rng.next_uuid(), name: name.to_string(), ..Default::default() };
        let groceries = vec![place("Green Market"), place("Fresh Corner Grocer")];
        let coffee = vec![place("Corner Cafe"), place("Riverside Coffee")];
        let dining = vec![place("Riverside Diner"), place("Old Town Bistro")];
        let bars = vec![place("Night Owl Bar"), place("Harbor Pub")];
        let electronics = place("Central Electronics");
        let pharmacy = place("Sunrise Pharmacy");
        let gifts = place("Paper Crane Gifts");
        let places = Places { groceries, coffee, dining, bars, electronics, pharmacy, gifts };
        let main_card = PaymentMethod {
            id: rng.next_uuid(),
            name: "Everyday card".into(),
            kind: PaymentMethodKind::Card,
            is_default: true,
            ..Default::default()
        };
        let cash = PaymentMethod {
            id: rng.next_uuid(),
            name: "Cash".into(),
            kind: PaymentMethodKind::Cash,
            ..Default::default()
        };
        let travel_card = PaymentMethod {
            id: rng.next_uuid(),
            name: "Travel card".into(),
            kind: PaymentMethodKind::Card,
            ..Default::default()
        };
        let goal = Goal {
            id: rng.next_uuid(),
            name: goal_subcategory.name.clone(),
            target_e4: AmountE4::whole(150_000),
            monthly_plan_e4: Some(AmountE4::whole(10_000)),
            subcategory_id: Some(goal_subcategory.id),
            ..Default::default()
        };
        // A loan I had before the app: its payments are my expenses in Loans.
        let bank_loan = Debt {
            id: rng.next_uuid(),
            direction: DebtDirection::IOwe,
            type_: DebtType::Loan,
            name: loan_subcategory.name.clone(),
            monthly_payment_e4: Some(LOAN_PAYMENT),
            payment_day: Some(LOAN_PAYDAY),
            payments_are_expenses: true,
            origin: DebtOrigin::Existing,
            loans_subcategory_id: Some(loan_subcategory.id),
            ..Default::default()
        };
        // A phone bought here in instalments: the purchase is the expense, its payments are not.
        let phone_day = (PHONE_OFFSET <= span).then(|| calendar.adding_days(PHONE_OFFSET, first_day));
        let phone = Debt {
            id: rng.next_uuid(),
            direction: DebtDirection::IOwe,
            type_: DebtType::Installment,
            name: word("New phone", "Новый телефон"),
            monthly_payment_e4: Some(PHONE_INSTALMENT),
            payment_day: Some(phone_day.map(|d| d.day).unwrap_or(12).min(28)),
            payments_are_expenses: false,
            origin: DebtOrigin::Purchase,
            ..Default::default()
        };

        let mut writer = SampleHistoryWriter {
            rng,
            calendar: calendar.clone(),
            russian,
            density,
            first_day,
            last_day,
            now,
            span,
            categories,
            categories_by_id,
            named,
            rent_payment_id,
            mobile_payment_id,
            people,
            places,
            main_card,
            cash,
            travel_card,
            goal,
            bank_loan: bank_loan.clone(),
            phone,
            phone_day,
            events: Vec::new(),
            trips: Vec::new(),
            birthdays: HashMap::new(),
            new_years: HashMap::new(),
            entries: Vec::new(),
            links: Vec::new(),
            debts: Vec::new(),
            debt_entries: Vec::new(),
            expectations: SampleExpectations::default(),
            today: Vec::new(),
            plan: MonthPlan { salary_day: 1, ..Default::default() },
            returns: Vec::new(),
            refunds: Vec::new(),
            phone_payments: 0,
            written: 0,
            vanished: 0,
        };
        writer.debts.push(bank_loan.clone());
        let loan_began = calendar.adding_days(-300, first_day);
        let id = writer.rng.next_uuid();
        writer.debt_entries.push(DebtEntry {
            id,
            debt_id: bank_loan.id,
            date: Some(loan_began),
            description: Some(bank_loan.name.clone()),
            amount_e4: AmountE4::whole(500_000),
            kind: DebtEntryKind::Borrowed,
            ..Default::default()
        });
        writer.pay_loan_before_the_history(loan_began);
        writer.plan_events();
        writer
    }

    /// The loan began long before the history, and it was paid every month since: one line of the
    /// journal for each payday between the day it began and the first day of the history, the
    /// monthly payment each, with no operation — the operations of those months are not in the
    /// history.
    ///
    /// The ids come from a stream of their own, seeded from the loan's: a draw of the history's
    /// would shift every one after it.
    fn pay_loan_before_the_history(&mut self, began: DateOnly) {
        let mut stream = SeededRandom::new(Self::earlier_payments_seed(self.bank_loan.id));
        let note = self.word("Bank loan payment", "Платёж по кредиту");
        let payday = |month: MonthKey| DateOnly::new(month.year, month.month, LOAN_PAYDAY);
        let mut month = began.month_key();
        // The payday of the month it began came before the loan itself: the first due is next month.
        if payday(month) < began {
            month = month.next();
        }
        while payday(month) < self.first_day {
            // Never more than is owed, though the loan is old enough that nothing is left.
            let amount = LOAN_PAYMENT.min(DebtRules::balance_of(self.bank_loan.id, &self.debt_entries));
            if amount.raw <= 0 {
                break;
            }
            self.debt_entries.push(DebtEntry {
                id: stream.next_uuid(),
                debt_id: self.bank_loan.id,
                date: Some(payday(month)),
                description: Some(note.clone()),
                amount_e4: -amount,
                kind: DebtEntryKind::Payment,
                ..Default::default()
            });
            month = month.next();
        }
    }

    /// A seed of the early payments' own: the first eight bytes of the loan's id mixed with a tag.
    fn earlier_payments_seed(loan: Uuid) -> u64 {
        let tag: u64 = 0x4C4F_414E_5041_4944; // "LOANPAID"
        high_word(loan) ^ tag
    }

    pub(crate) fn write(mut self) -> SampleDataSet {
        let mut day = self.first_day;
        let mut offset = 0;
        while day <= self.last_day {
            if day == self.first_day || day.day == 1 {
                self.plan_month(day == self.first_day);
            }
            self.settle_returns(day);
            self.take_refunds(day);
            self.monthly(day);
            self.celebrate(day);
            self.guaranteed(offset, day);
            for _ in 0..self.density {
                self.everyday(day);
            }
            if let Some(trip) = self.trips.iter().find(|t| t.covers(day)).cloned() {
                self.travel(day, &trip);
            }
            self.close_day();
            day = self.calendar.adding_days(1, day);
            offset += 1;
        }

        let mut template = |text: String, category: &Category, whole: i64, pinned: bool, use_count: i64| Template {
            id: self.rng.next_uuid(),
            text,
            category_id: Some(category.id),
            amount_e4: Some(AmountE4::whole(whole)),
            currency: Some(CurrencyCode::rub()),
            pinned,
            use_count,
            ..Default::default()
        };
        let coffee = self.named.coffee.clone();
        let taxi = self.named.taxi.clone();
        let groceries = self.named.groceries.clone();
        let russian = self.russian;
        let word = |english: &str, russian_text: &str| -> String {
            if russian { russian_text.to_string() } else { english.to_string() }
        };
        let templates = vec![
            template(word("coffee 250", "кофе 250"), &coffee, 250, true, 42),
            template(word("taxi 300", "такси 300"), &taxi, 300, false, 11),
            template(word("groceries 1500", "продукты 1500"), &groceries, 1_500, false, 27),
        ];
        let mut events = self.events.clone();
        events.sort_by(|left, right| left.start_date.cmp(&right.start_date).then(left.id.cmp(&right.id)));
        SampleDataSet {
            categories: self.categories,
            people: self.people.all(),
            places: self.places.all(),
            payment_methods: vec![self.main_card, self.cash, self.travel_card],
            events,
            templates,
            goals: vec![self.goal],
            debts: self.debts,
            debt_entries: self.debt_entries,
            entries: self.entries,
            links: self.links,
            cashback_category_id: self.named.cashback.id,
            first_day: self.first_day,
            last_day: self.last_day,
            expectations: self.expectations,
            ..Default::default()
        }
    }

    fn close_day(&mut self) {
        // A stable sort by moment keeps the order of writing among operations of one moment.
        self.today.sort_by_key(|(moment, _)| *moment);
        self.entries.extend(self.today.drain(..).map(|(_, entry)| entry));
    }

    // MARK: - The calendar of the history

    /// Trips spread over the history, one every 300 days or so; a birthday of my partner and New
    /// Year every year they fall in, each kind in one series so years can be compared.
    fn plan_events(&mut self) {
        let trip_names = [
            self.word("Seaside trip", "Поездка на море"),
            self.word("Mountain trip", "Поездка в горы"),
            self.word("City break", "Выходные в другом городе"),
        ];
        let span = self.span;
        if span >= 40 {
            let count = 1.max((span + 1) / 300);
            let segment = (span + 1) / count;
            for index in 0..count {
                let length = self.rng.int(3, 6);
                // Far enough from the end for the money lent abroad to come back inside the range.
                let low = index * segment + 10;
                let high = low.max((index + 1) * segment - length - 20);
                let start = self.calendar.adding_days(self.rng.int(low, high), self.first_day);
                let trip = Event {
                    id: self.rng.next_uuid(),
                    name: trip_names[(index as usize) % trip_names.len()].clone(),
                    kind: EventKind::Trip,
                    start_date: start,
                    end_date: self.calendar.adding_days(length, start),
                    budget_e4: Some(AmountE4::whole(80_000)),
                    ..Default::default()
                };
                self.trips.push(trip.clone());
                self.events.push(trip);
            }
        }

        if span >= 10 {
            // A date late enough for a year earlier to be inside a history of two years.
            let low = if span > 400 { 380 } else { 0 };
            let pick = self.calendar.adding_days(self.rng.int(low, span), self.first_day);
            let series = self.rng.next_uuid();
            for year in self.first_day.year..=self.last_day.year {
                let date = DateOnly::new(year, pick.month, pick.day.min(28));
                if date < self.first_day || date > self.last_day {
                    continue;
                }
                let event = Event {
                    id: self.rng.next_uuid(),
                    name: self.word("Sam's birthday", "День рождения Сэма"),
                    kind: EventKind::Birthday,
                    start_date: date,
                    end_date: date,
                    budget_e4: Some(AmountE4::whole(15_000)),
                    recurring_yearly: true,
                    series_id: Some(series),
                    ..Default::default()
                };
                self.birthdays.insert(date, event.clone());
                self.events.push(event);
            }
        }

        let series = self.rng.next_uuid();
        for year in (self.first_day.year - 1)..=self.last_day.year {
            let start = DateOnly::new(year, 12, 28);
            let end = DateOnly::new(year + 1, 1, 1);
            let shopping = DateOnly::new(year, 12, 30).max(self.first_day);
            if shopping > end.min(self.last_day) {
                continue;
            }
            let event = Event {
                id: self.rng.next_uuid(),
                name: self.word("New Year", "Новый год"),
                kind: EventKind::NewYear,
                start_date: start,
                end_date: end,
                budget_e4: Some(AmountE4::whole(30_000)),
                recurring_yearly: true,
                series_id: Some(series),
                ..Default::default()
            };
            self.new_years.insert(shopping, event.clone());
            self.events.push(event);
        }
    }

    fn plan_month(&mut self, is_first: bool) {
        let salary_day = self.rng.int(1, 3);
        let side_job_day = if self.rng.chance(1, 3) { Some(self.rng.int(12, 26)) } else { None };
        let travel_cashback = is_first || self.rng.chance(1, 2);
        let interest = self.rng.chance(1, 2);
        let family_day = if self.rng.chance(1, 8) { Some(self.rng.int(5, 25)) } else { None };
        let goal_day = if is_first || self.rng.chance(3, 4) { Some(self.rng.int(8, 12)) } else { None };
        self.plan = MonthPlan { salary_day, side_job_day, travel_cashback, interest, family_day, goal_day };
    }

    // MARK: - Monthly life

    fn monthly(&mut self, day: DateOnly) {
        let month = day.month_key();
        let previous = month.previous();
        let main = self.main_card.clone();
        if day.day == RENT_DAY {
            // Rent is a scheduled payment, and the app writes the operations of one with the link
            // that explains them.
            let parts = vec![PartSpec::of(&self.named.rent.clone(), RENT)];
            let external = OperationLink::Scheduled { payment_id: self.rent_payment_id, due: day }.external_id();
            self.emit(
                TransactionKind::Expense,
                day,
                parts,
                Emit { method: Some(&main), external_id: Some(external), ..Default::default() },
            );
        }
        if day.day == self.plan.salary_day {
            // Paid on the 1st–3rd for the month before: income belongs to that month.
            let parts = vec![PartSpec::of(&self.named.work.clone(), self.amount(120_000, 6_000, 60_000))];
            let note = self.word("Salary", "Зарплата");
            self.emit(
                TransactionKind::Income,
                day,
                parts,
                Emit { note: Some(note), method: Some(&main), period_month: Some(previous), ..Default::default() },
            );
        }
        if day.day == 2 {
            let parts = vec![PartSpec::of(&self.named.cashback.clone(), self.amount(900, 600, 150))];
            let note = self.word("Cashback", "Кэшбэк");
            self.emit(
                TransactionKind::Income,
                day,
                parts,
                Emit { note: Some(note), method: Some(&main), period_month: Some(previous), ..Default::default() },
            );
        }
        if day.day == MOBILE_DAY {
            // The mobile plan is the other declared bill, paid with its link like the rent. The home
            // internet beside it is no payment of the planning, so it stays a plain expense.
            let parts = vec![PartSpec::of(&self.named.mobile.clone(), MOBILE)];
            let external = OperationLink::Scheduled { payment_id: self.mobile_payment_id, due: day }.external_id();
            self.emit(
                TransactionKind::Expense,
                day,
                parts,
                Emit { method: Some(&main), external_id: Some(external), ..Default::default() },
            );
            let parts = vec![PartSpec::of(&self.named.internet.clone(), AmountE4::whole(750))];
            self.emit(TransactionKind::Expense, day, parts, Emit { method: Some(&main), ..Default::default() });
        }
        if day.day == 10 {
            let parts = vec![PartSpec::of(&self.named.utilities.clone(), self.amount(4_500, 1_500, 2_000))];
            self.emit(TransactionKind::Expense, day, parts, Emit { method: Some(&main), ..Default::default() });
        }
        if Some(day.day) == self.plan.goal_day {
            let mut part = PartSpec::of(&self.named.goal.clone(), self.amount(9_000, 3_000, 3_000));
            part.rating = Rating::Goal;
            part.goal_id = Some(self.goal.id);
            let note = self.goal.name.clone();
            self.emit(
                TransactionKind::Expense,
                day,
                vec![part],
                Emit { note: Some(note), method: Some(&main), ..Default::default() },
            );
        }
        if day.day == 15 {
            // A service billed in dollars: foreign currency outside any trip.
            let parts = vec![PartSpec::of(&self.named.ai_services.clone(), AmountE4::whole(20))];
            self.emit(
                TransactionKind::Expense,
                day,
                parts,
                Emit { currency: Some(CurrencyCode::usd()), method: Some(&main), ..Default::default() },
            );
            if self.plan.travel_cashback {
                let parts = vec![PartSpec::of(&self.named.cashback.clone(), self.amount(300, 200, 50))];
                let note = self.word("Cashback", "Кэшбэк");
                let travel = self.travel_card.clone();
                self.emit(
                    TransactionKind::Income,
                    day,
                    parts,
                    Emit { note: Some(note), method: Some(&travel), ..Default::default() },
                );
            }
        }
        if Some(day.day) == self.plan.side_job_day {
            let parts = vec![PartSpec::of(&self.named.side_jobs.clone(), self.amount(18_000, 9_000, 3_000))];
            let note = self.word("Side job", "Подработка");
            self.emit(
                TransactionKind::Income,
                day,
                parts,
                Emit { note: Some(note), method: Some(&main), ..Default::default() },
            );
        }
        if Some(day.day) == self.plan.family_day {
            let parts = vec![PartSpec::of(&self.named.family.clone(), self.amount(10_000, 5_000, 2_000))];
            let note = self.word("From my parents", "От родителей");
            self.emit(
                TransactionKind::Income,
                day,
                parts,
                Emit { note: Some(note), method: Some(&main), ..Default::default() },
            );
        }
        if day.day == 20 {
            let parts = vec![PartSpec::of(&self.named.work.clone(), self.amount(50_000, 3_000, 30_000))];
            let note = self.word("Advance", "Аванс");
            self.emit(
                TransactionKind::Income,
                day,
                parts,
                Emit { note: Some(note), method: Some(&main), ..Default::default() },
            );
        }
        if day.day == LOAN_PAYDAY {
            self.pay_loan(day);
        }
        if let Some(phone_day) = self.phone_day
            && Some(day.day) == self.phone.payment_day
            && day > phone_day
            && self.phone_payments < 6
        {
            self.pay_phone(day);
        }
        if day.day == self.calendar.days_in_month(month) && self.plan.interest {
            let parts = vec![PartSpec::of(&self.named.interest.clone(), self.amount(500, 300, 100))];
            let note = self.word("Interest", "Проценты");
            self.emit(
                TransactionKind::Income,
                day,
                parts,
                Emit { note: Some(note), method: Some(&main), ..Default::default() },
            );
        }
    }

    /// A payment on a debt I had before the app: my expense in its Loans subcategory, and a line in
    /// the debt's journal. The category is the application's choice, so its source is `system`.
    fn pay_loan(&mut self, day: DateOnly) {
        let note = self.word("Bank loan payment", "Платёж по кредиту");
        // A long history outlives the loan: the last payment is what is left, and a loan that is
        // paid off is paid no more — the journal never goes below zero.
        let amount = LOAN_PAYMENT.min(DebtRules::balance_of(self.bank_loan.id, &self.debt_entries));
        if amount.raw <= 0 {
            return;
        }
        let mut part = PartSpec::of(&self.named.loan.clone(), amount);
        part.category_source = CategorySource::System;
        let main = self.main_card.clone();
        let entry = self.emit(
            TransactionKind::Expense,
            day,
            vec![part],
            Emit {
                note: Some(note.clone()),
                method: Some(&main),
                debt_id: Some(self.bank_loan.id),
                ..Default::default()
            },
        );
        let id = self.rng.next_uuid();
        self.debt_entries.push(DebtEntry {
            id,
            debt_id: self.bank_loan.id,
            date: Some(day),
            description: Some(note),
            amount_e4: -amount,
            kind: DebtEntryKind::Payment,
            transaction_id: Some(entry.transaction.id),
            ..Default::default()
        });
    }

    /// A payment for the phone: it only moves the debt, the purchase was the expense. The debt has
    /// no Loans subcategory, so the application files it in the Loans root — `system` too.
    fn pay_phone(&mut self, day: DateOnly) {
        let note = self.word("Phone instalment", "Платёж за телефон");
        let mut part = PartSpec::of(&self.named.loans.clone(), PHONE_INSTALMENT);
        part.category_source = CategorySource::System;
        let main = self.main_card.clone();
        let entry = self.emit(
            TransactionKind::Expense,
            day,
            vec![part],
            Emit {
                note: Some(note.clone()),
                method: Some(&main),
                debt_id: Some(self.phone.id),
                not_spending: true,
                ..Default::default()
            },
        );
        let id = self.rng.next_uuid();
        self.debt_entries.push(DebtEntry {
            id,
            debt_id: self.phone.id,
            date: Some(day),
            description: Some(note),
            amount_e4: -PHONE_INSTALMENT,
            kind: DebtEntryKind::Payment,
            transaction_id: Some(entry.transaction.id),
            ..Default::default()
        });
        self.phone_payments += 1;
    }

    fn buy_phone(&mut self, day: DateOnly) {
        let note = self.word("New phone", "Новый телефон");
        let main = self.main_card.clone();
        let place = self.places.electronics.clone();
        let parts = vec![PartSpec::of(&self.named.electronics.clone(), PHONE_PRICE)];
        self.emit(
            TransactionKind::Expense,
            day,
            parts,
            Emit {
                note: Some(note.clone()),
                place: Some(&place),
                method: Some(&main),
                credit_debt_id: Some(self.phone.id),
                ..Default::default()
            },
        );
        self.debts.push(self.phone.clone());
        // The debt starts at the price, with no operation.
        let id = self.rng.next_uuid();
        self.debt_entries.push(DebtEntry {
            id,
            debt_id: self.phone.id,
            date: Some(day),
            description: Some(note),
            amount_e4: PHONE_PRICE,
            kind: DebtEntryKind::Borrowed,
            ..Default::default()
        });
    }

    // MARK: - Events

    fn celebrate(&mut self, day: DateOnly) {
        let main = self.main_card.clone();
        if let Some(birthday) = self.birthdays.get(&day).cloned() {
            let sam = self.people.sam.clone();
            let mut gift = PartSpec::of(&self.named.gifts.clone(), self.amount(5_000, 2_000, 1_500));
            gift.for_whom = ForWhom::Partner;
            gift.for_person_id = Some(sam.id);
            gift.event_id = Some(birthday.id);
            let note = self.word("Birthday gift", "Подарок на день рождения");
            let gifts = self.places.gifts.clone();
            self.emit(
                TransactionKind::Expense,
                day,
                vec![gift],
                Emit { note: Some(note), place: Some(&gifts), method: Some(&main), ..Default::default() },
            );
            let mut dinner = PartSpec::of(&self.named.restaurants.clone(), self.amount(6_000, 2_500, 2_500));
            dinner.for_whom = ForWhom::Partner;
            dinner.for_person_id = Some(sam.id);
            dinner.event_id = Some(birthday.id);
            let note = self.word("Birthday dinner", "Ужин в день рождения");
            let place = self.rng.choice(&self.places.dining);
            self.emit(
                TransactionKind::Expense,
                day,
                vec![dinner],
                Emit { note: Some(note), place: Some(&place), method: Some(&main), ..Default::default() },
            );
        }
        if let Some(new_year) = self.new_years.get(&day).cloned() {
            for person in [self.people.jordan.clone(), self.people.kim.clone()] {
                let mut gift = PartSpec::of(&self.named.gifts.clone(), self.amount(4_000, 2_000, 1_000));
                gift.for_whom = ForWhom::Family;
                gift.for_person_id = Some(person.id);
                gift.event_id = Some(new_year.id);
                let note = self.word("New Year gift", "Новогодний подарок");
                let gifts = self.places.gifts.clone();
                self.emit(
                    TransactionKind::Expense,
                    day,
                    vec![gift],
                    Emit { note: Some(note), place: Some(&gifts), method: Some(&main), ..Default::default() },
                );
            }
            let mut table = PartSpec::of(&self.named.groceries.clone(), self.amount(7_000, 2_000, 3_000));
            table.for_whom = ForWhom::Family;
            table.event_id = Some(new_year.id);
            let note = self.word("New Year table", "Новогодний стол");
            let place = self.rng.choice(&self.places.groceries);
            self.emit(
                TransactionKind::Expense,
                day,
                vec![table],
                Emit { note: Some(note), place: Some(&place), method: Some(&main), ..Default::default() },
            );
        }
    }

    fn travel(&mut self, day: DateOnly, trip: &Event) {
        let travel_card = self.travel_card.clone();
        for _ in 0..self.density {
            if !self.rng.chance(1, 2) {
                continue;
            }
            let mut spend = PartSpec::of(&self.named.travel.clone(), self.cents(60, 45, 5));
            spend.event_id = Some(trip.id);
            let currency = self.rng.choice(&[CurrencyCode::usd(), CurrencyCode::eur()]);
            self.emit(
                TransactionKind::Expense,
                day,
                vec![spend],
                Emit { currency: Some(currency), method: Some(&travel_card), ..Default::default() },
            );
        }
        // Dinner with a friend abroad, in dollars; the friend pays back fewer rubles than it cost,
        // so the loss stays with the friend and the trip.
        if day == self.calendar.adding_days(1, trip.start_date) {
            let alex = self.people.alex.clone();
            let due_in = days_between(day, trip.end_date, &self.calendar) + 3;
            self.share_bill(
                day,
                ShareBill {
                    debtor: Some(alex),
                    currency: CurrencyCode::usd(),
                    fate: Some(Fate::Returned(Payback::Short)),
                    due_in: Some(due_in),
                    event_id: Some(trip.id),
                    ..ShareBill::default()
                },
            );
        }
    }

    // MARK: - Everyday life

    fn everyday(&mut self, day: DateOnly) {
        if self.rng.chance(3, 7) {
            self.buy_groceries(day, None, false);
        }
        if self.rng.chance(4, 7) {
            self.buy_coffee(day, false);
        }
        if self.rng.chance(3, 7) {
            self.ride(day);
        }
        if self.rng.chance(1, 10) {
            self.eat_out(day, None);
        }
        if self.rng.chance(1, 14) {
            self.go_to_the_bar(day);
        }
        if self.rng.chance(1, 20) {
            let mut medicine = PartSpec::of(&self.named.pharmacy.clone(), self.amount(500, 250, 100));
            self.uncategorize_now(&mut medicine);
            let pharmacy = self.places.pharmacy.clone();
            let method = if self.rng.chance(1, 2) { self.main_card.clone() } else { self.cash.clone() };
            self.emit(
                TransactionKind::Expense,
                day,
                vec![medicine],
                Emit { place: Some(&pharmacy), method: Some(&method), ..Default::default() },
            );
        }
        if self.rng.chance(1, 45) {
            let electronics = self.rng.chance(1, 2);
            let category = if electronics { self.named.electronics.clone() } else { self.named.clothing.clone() };
            let parts = vec![PartSpec::of(&category, self.amount(14_000, 7_000, 2_000))];
            let place = self.places.electronics.clone();
            let main = self.main_card.clone();
            self.emit(
                TransactionKind::Expense,
                day,
                parts,
                Emit {
                    place: if electronics { Some(&place) } else { None },
                    method: Some(&main),
                    ..Default::default()
                },
            );
        }
        if self.rng.chance(1, 50) {
            let fuel = self.rng.chance(2, 3);
            let (category, amount) = if fuel {
                (self.named.fuel.clone(), self.amount(3_000, 1_000, 1_000))
            } else {
                (self.named.parking.clone(), self.amount(300, 200, 100))
            };
            let mut car = PartSpec::of(&category, amount);
            self.uncategorize_now(&mut car);
            let main = self.main_card.clone();
            self.emit(TransactionKind::Expense, day, vec![car], Emit { method: Some(&main), ..Default::default() });
        }
        if self.rng.chance(1, 60) {
            let contested = if self.rng.chance(1, 3) { Some(self.rng.int(5, 20)) } else { None };
            self.pay_fine(day, contested);
        }
        if self.rng.chance(1, 40) {
            self.pay_fee(day);
        }
        if self.rng.chance(1, 30) {
            self.order_online(day);
        }
        if self.rng.chance(1, 30) {
            self.buy_gift(day, None);
        }
        if self.rng.chance(1, 25) {
            self.share_bill(day, ShareBill::default());
        }
        if self.rng.chance(1, 90) {
            self.return_purchase(day);
        }
        if self.rng.chance(1, 40) {
            let mut ticket = PartSpec::of(&self.named.cinema.clone(), self.amount(700, 300, 300));
            if self.rng.chance(1, 2) {
                ticket.for_whom = ForWhom::Partner;
                ticket.for_person_id = Some(self.people.sam.id);
            } else {
                self.uncategorize_now(&mut ticket);
            }
            let main = self.main_card.clone();
            self.emit(TransactionKind::Expense, day, vec![ticket], Emit { method: Some(&main), ..Default::default() });
        }
    }

    /// Most shopping is mine; some is for the family or my partner; now and then the household
    /// things bought with it are a second part the panel was never opened for.
    fn buy_groceries(&mut self, day: DateOnly, split: Option<bool>, deleted: bool) {
        let mut food = PartSpec::of(&self.named.groceries.clone(), self.amount(1_800, 900, 200));
        if self.rng.chance(1, 6) {
            food.for_whom = ForWhom::Family;
        } else if self.rng.chance(1, 10) {
            food.for_whom = ForWhom::Partner;
            food.for_person_id = Some(self.people.sam.id);
        }
        let place = self.rng.choice(&self.places.groceries);
        let main = self.main_card.clone();
        let split = match split {
            Some(split) => split,
            None => self.rng.chance(1, 12),
        };
        if split {
            let mut household = PartSpec::of(&self.named.household.clone(), self.amount(500, 300, 100));
            household.rating = Rating::Unrated;
            self.emit(
                TransactionKind::Expense,
                day,
                vec![food, household],
                Emit { place: Some(&place), method: Some(&main), ..Default::default() },
            );
            return;
        }
        self.uncategorize_now(&mut food);
        self.emit(
            TransactionKind::Expense,
            day,
            vec![food],
            Emit {
                place: Some(&place),
                method: Some(&main),
                may_vanish: true,
                force_deleted: deleted,
                ..Default::default()
            },
        );
    }

    fn buy_coffee(&mut self, day: DateOnly, uncategorized: bool) {
        let mut coffee = PartSpec::of(&self.named.coffee.clone(), self.amount(220, 90, 80));
        if uncategorized {
            coffee.uncategorize();
        } else {
            self.uncategorize_now(&mut coffee);
        }
        let place = self.rng.choice(&self.places.coffee);
        let method = if self.rng.chance(1, 2) { self.main_card.clone() } else { self.cash.clone() };
        self.emit(
            TransactionKind::Expense,
            day,
            vec![coffee],
            Emit { place: Some(&place), method: Some(&method), may_vanish: true, ..Default::default() },
        );
    }

    fn ride(&mut self, day: DateOnly) {
        let taxi = self.rng.chance(1, 3);
        let mut ride = if taxi {
            PartSpec::of(&self.named.taxi.clone(), self.amount(350, 150, 40))
        } else {
            PartSpec::of(&self.named.public_transport.clone(), self.amount(60, 30, 40))
        };
        self.uncategorize_now(&mut ride);
        let main = self.main_card.clone();
        self.emit(
            TransactionKind::Expense,
            day,
            vec![ride],
            Emit { method: Some(&main), may_vanish: true, ..Default::default() },
        );
    }

    fn eat_out(&mut self, day: DateOnly, for_partner: Option<bool>) {
        let mut meal = PartSpec::of(&self.named.restaurants.clone(), self.amount(1_900, 800, 400));
        let for_partner = match for_partner {
            Some(value) => value,
            None => self.rng.chance(1, 4),
        };
        if for_partner {
            meal.for_whom = ForWhom::Partner;
            meal.for_person_id = Some(self.people.sam.id);
        } else {
            self.uncategorize_now(&mut meal);
        }
        let place = self.rng.choice(&self.places.dining);
        let main = self.main_card.clone();
        self.emit(
            TransactionKind::Expense,
            day,
            vec![meal],
            Emit { place: Some(&place), method: Some(&main), ..Default::default() },
        );
    }

    /// Bars sit in a neutral category, and I rate every evening there bad myself.
    fn go_to_the_bar(&mut self, day: DateOnly) {
        let mut drinks = PartSpec::of(&self.named.bars.clone(), self.amount(1_500, 700, 300));
        drinks.rating = Rating::ByHand(Quality::Bad);
        let note = self.word("Evening at the bar", "Вечер в баре");
        let place = self.rng.choice(&self.places.bars);
        let method = if self.rng.chance(1, 2) { self.main_card.clone() } else { self.cash.clone() };
        self.emit(
            TransactionKind::Expense,
            day,
            vec![drinks],
            Emit { note: Some(note), place: Some(&place), method: Some(&method), ..Default::default() },
        );
    }

    /// A fine is bad by its category. Now and then it is contested and the money comes back: a
    /// refund of a bad purchase.
    fn pay_fine(&mut self, day: DateOnly, contested_after: Option<i64>) {
        let fine = self.amount(1_000, 500, 500);
        let note = self.word("Parking fine", "Штраф за парковку");
        let main = self.main_card.clone();
        let fines = self.named.fines.clone();
        self.emit(
            TransactionKind::Expense,
            day,
            vec![PartSpec::of(&fines, fine)],
            Emit { note: Some(note), method: Some(&main), ..Default::default() },
        );
        if let Some(days) = contested_after {
            let due = self.calendar.adding_days(days, day);
            if due <= self.last_day {
                let note = self.word("Fine cancelled", "Штраф отменён");
                self.refunds.push(PendingRefund { due, parts: vec![PartSpec::of(&fines, fine)], note });
            }
        }
    }

    fn pay_fee(&mut self, day: DateOnly) {
        let parts = vec![PartSpec::of(&self.named.fees.clone(), self.amount(150, 100, 30))];
        let note = self.word("Bank fee", "Комиссия банка");
        let main = self.main_card.clone();
        self.emit(
            TransactionKind::Expense,
            day,
            parts,
            Emit { note: Some(note), method: Some(&main), ..Default::default() },
        );
    }

    /// An order with a service fee on top: the fee is a second part in Other → Fees that was never
    /// rated, so its quality comes from the rules — bad, like its category.
    fn order_online(&mut self, day: DateOnly) {
        let mut fee = PartSpec::of(&self.named.fees.clone(), self.amount(250, 150, 50));
        fee.rating = Rating::Unrated;
        let household = PartSpec::of(&self.named.household.clone(), self.amount(2_500, 1_500, 300));
        let note = self.word("Online order", "Заказ в интернете");
        let main = self.main_card.clone();
        self.emit(
            TransactionKind::Expense,
            day,
            vec![household, fee],
            Emit { note: Some(note), method: Some(&main), ..Default::default() },
        );
    }

    fn buy_gift(&mut self, day: DateOnly, person: Option<Person>) {
        let person = match person {
            Some(person) => person,
            None => {
                let candidates = [
                    self.people.alex.clone(),
                    self.people.robin.clone(),
                    self.people.jordan.clone(),
                    self.people.kim.clone(),
                ];
                self.rng.choice(&candidates)
            }
        };
        let mut gift = PartSpec::of(&self.named.gifts.clone(), self.amount(2_500, 1_500, 500));
        gift.for_whom = if person.relation == PersonRelation::Family { ForWhom::Family } else { ForWhom::Friends };
        gift.for_person_id = Some(person.id);
        let note = self.word("Gift", "Подарок");
        let gifts = self.places.gifts.clone();
        let main = self.main_card.clone();
        self.emit(
            TransactionKind::Expense,
            day,
            vec![gift],
            Emit { note: Some(note), place: Some(&gifts), method: Some(&main), ..Default::default() },
        );
    }

    fn return_purchase(&mut self, day: DateOnly) {
        let groceries = self.rng.chance(1, 2);
        let category = if groceries { self.named.groceries.clone() } else { self.named.clothing.clone() };
        let parts = vec![PartSpec::of(&category, self.amount(900, 400, 150))];
        let note = self.word("Refund", "Возврат");
        let main = self.main_card.clone();
        self.emit(
            TransactionKind::Refund,
            day,
            parts,
            Emit { note: Some(note), method: Some(&main), ..Default::default() },
        );
    }

    fn take_refunds(&mut self, day: DateOnly) {
        let due: Vec<PendingRefund> = self.refunds.iter().filter(|r| r.due == day).cloned().collect();
        let main = self.main_card.clone();
        for refund in due {
            self.emit(
                TransactionKind::Refund,
                day,
                refund.parts,
                Emit { note: Some(refund.note), method: Some(&main), ..Default::default() },
            );
        }
        self.refunds.retain(|r| r.due != day);
    }

    /// About 1 % of the parts of purchases are written without a category, and so without a
    /// quality: a little more of the everyday ones, which are most of them.
    fn uncategorize_now(&mut self, part: &mut PartSpec) {
        if self.rng.chance(1, 80) {
            part.uncategorize();
        }
    }

    // MARK: - Paid for somebody else

    /// A bill shared with a friend (or with Kim, who is family): my half, and theirs, which they
    /// owe me. Sometimes the part was for somebody other than the one who pays it back — a ticket
    /// for Robin that Alex settles.
    ///
    /// `cancelled_after` cancels a concert that many days after the friend paid me back: both
    /// tickets come back to my card in one refund. Mine takes my spending back; theirs is written
    /// the way the app writes any part paid for somebody else, and its refund takes nothing off my
    /// spending, since that money was never mine.
    fn share_bill(&mut self, day: DateOnly, options: ShareBill) {
        let debtor = match options.debtor {
            Some(debtor) => debtor,
            None => {
                let candidates = [self.people.alex.clone(), self.people.robin.clone(), self.people.kim.clone()];
                self.rng.choice(&candidates)
            }
        };
        let rub = options.currency == CurrencyCode::rub();
        let tickets = match options.tickets {
            Some(tickets) => tickets,
            None => rub && self.rng.chance(1, 4),
        };
        let category = if tickets { self.named.cinema.clone() } else { self.named.restaurants.clone() };
        let total = if rub { self.amount(3_200, 1_600, 800) } else { self.cents(90, 40, 30) };
        // An odd kopeck splits into halves of x.xx5, as «3201.01/2» typed in the entry line does:
        // stored units hold it, and only the display rounds it.
        let halves = total.split(2);
        let mut theirs = PartSpec::of(&category, halves[1]);
        theirs.for_whom = if debtor.relation == PersonRelation::Family { ForWhom::Family } else { ForWhom::Friends };
        theirs.owed_by = Some(debtor.id);
        let for_somebody_else = match options.for_somebody_else {
            Some(value) => value,
            None => self.rng.chance(1, 6),
        };
        if for_somebody_else {
            // Robin's ticket that Alex pays back, and the other way round; Kim pays for Jordan.
            theirs.for_person_id = Some(if debtor.id == self.people.alex.id {
                self.people.robin.id
            } else if debtor.id == self.people.robin.id {
                self.people.alex.id
            } else {
                self.people.jordan.id
            });
        }
        theirs.event_id = options.event_id;
        let mut mine = PartSpec::of(&category, halves[0]);
        mine.event_id = options.event_id;

        let mut fate = match options.fate {
            Some(fate) => fate,
            None => self.roll_fate(),
        };
        let due_in = match options.due_in {
            Some(days) => days,
            None => self.rng.int(1, 21),
        };
        let due = self.calendar.adding_days(due_in, day);
        if matches!(fate, Fate::Returned(_)) && due > self.last_day {
            fate = Fate::Waiting;
        }
        theirs.status = Some(match fate {
            Fate::Returned(_) => ReimbursementStatus::Returned,
            Fate::WrittenOff => ReimbursementStatus::WrittenOff,
            Fate::Waiting => ReimbursementStatus::Expected,
        });

        let note = if options.event_id.is_some() {
            self.word("Dinner abroad", "Ужин в поездке")
        } else if tickets {
            self.word("Concert tickets", "Билеты на концерт")
        } else {
            self.word("Dinner with friends", "Ужин с друзьями")
        };
        let place = if tickets { None } else { Some(self.rng.choice(&self.places.dining)) };
        let method = if rub { self.main_card.clone() } else { self.travel_card.clone() };
        let entry = self.emit(
            TransactionKind::Expense,
            day,
            vec![mine.clone(), theirs.clone()],
            Emit {
                currency: Some(options.currency.clone()),
                note: Some(note),
                place: place.as_ref(),
                method: Some(&method),
                ..Default::default()
            },
        );

        let Fate::Returned(payback) = fate else { return };
        if tickets && let Some(cancelled_after) = options.cancelled_after {
            let cancelled = self.calendar.adding_days(cancelled_after, due);
            if cancelled <= self.last_day {
                let mut their_ticket = PartSpec::of(&category, halves[1]);
                their_ticket.for_whom = theirs.for_whom;
                their_ticket.for_person_id = theirs.for_person_id;
                their_ticket.owed_by = Some(debtor.id);
                let note = self.word("Concert cancelled", "Концерт отменён");
                self.refunds.push(PendingRefund { due: cancelled, parts: vec![mine, their_ticket], note });
            }
        }
        let part = entry.parts[1].clone();
        let adjustment = match payback {
            Payback::Exact => AmountE4::ZERO,
            Payback::Short => {
                // 5–15 % less, in whole kopecks.
                let percent = self.rng.int(5, 15);
                -AmountE4::new(part.amount_rub_e4.raw * percent / 100 / 100 * 100)
            }
            Payback::Over => AmountE4::whole(self.rng.int(50, 300)),
        };
        self.returns.push(PendingReturn {
            due,
            part_id: part.id,
            occurred_at: entry.transaction.occurred_at,
            month: day.month_key(),
            rubles: part.amount_rub_e4,
            category: Some(category),
            for_whom: part.for_whom,
            for_person_id: part.for_person_id,
            debtor: debtor.id,
            event_id: part.event_id,
            description: part.note.clone().or(entry.transaction.note.clone()),
            adjustment,
        });
    }

    fn roll_fate(&mut self) -> Fate {
        match self.rng.int_below(0, 20) {
            0..7 => Fate::Returned(Payback::Exact),
            7..9 => Fate::Returned(Payback::Short),
            9..11 => Fate::Returned(Payback::Over),
            11..14 => Fate::WrittenOff,
            _ => Fate::Waiting,
        }
    }

    /// A person pays back everything of theirs that is due today in one reimbursement, the way the
    /// reimbursement sheet records it: the money is spread over the parts oldest first; every part
    /// is closed and linked with what reached it, in rubles; what is left over is a surplus in
    /// Surcharges, and what a part misses is a shortfall — my expense in its category, with the
    /// description, «for whom», person and event of the purchase. Both point back at the
    /// reimbursement through `external_id`.
    fn settle_returns(&mut self, day: DateOnly) {
        let due: Vec<PendingReturn> = self.returns.iter().filter(|r| r.due == day).cloned().collect();
        if due.is_empty() {
            return;
        }
        self.returns.retain(|r| r.due != day);
        let mut debtors: Vec<Uuid> = Vec::new();
        for item in &due {
            if !debtors.contains(&item.debtor) {
                debtors.push(item.debtor);
            }
        }

        for debtor in debtors {
            let mut parts: Vec<PendingReturn> = due.iter().filter(|r| r.debtor == debtor).cloned().collect();
            parts
                .sort_by(|left, right| left.occurred_at.cmp(&right.occurred_at).then(left.part_id.cmp(&right.part_id)));
            let owed = AmountE4::sum(parts.iter().map(|p| p.rubles));
            let received = (owed + AmountE4::sum(parts.iter().map(|p| p.adjustment))).max(AmountE4::whole(1));
            let now = self.timestamp(day);
            let reimbursement_id = self.rng.next_uuid();
            let mut payback = PartSpec::new(None, received);
            payback.category_source = CategorySource::Manual;
            payback.for_person_id = Some(debtor);
            self.emit(
                TransactionKind::Reimbursement,
                day,
                vec![payback],
                Emit { at: Some(now), id: Some(reimbursement_id), ..Default::default() },
            );

            let mut left = received;
            let mut shortfalls: Vec<(PendingReturn, AmountE4)> = Vec::new();
            for part in &parts {
                let share = left.min(part.rubles);
                left -= share;
                let id = self.rng.next_uuid();
                self.links.push(ReimbursementLink {
                    id,
                    reimbursement_tx_id: reimbursement_id,
                    part_id: part.part_id,
                    amount_e4: share,
                });
                let missing = part.rubles - share;
                self.expectations.settle(share, missing, part.month);
                if missing.raw > 0 {
                    shortfalls.push((part.clone(), missing));
                }
            }
            let key = format!("reimb:{}:", reimbursement_id.uuid_string().to_lowercase());
            if left.raw > 0 {
                let mut surplus = PartSpec::of(&self.named.surcharges.clone(), left);
                surplus.category_source = CategorySource::System;
                let note = self.word("Surplus of a reimbursement", "Излишек возврата");
                self.emit(
                    TransactionKind::Income,
                    day,
                    vec![surplus],
                    Emit {
                        at: Some(now),
                        note: Some(note),
                        external_id: Some(format!("{key}surplus")),
                        ..Default::default()
                    },
                );
            }
            for (part, missing) in shortfalls {
                let mut loss = PartSpec::new(part.category.as_ref(), missing);
                // The application put this category here, not the owner.
                loss.category_source = CategorySource::System;
                loss.for_whom = part.for_whom;
                loss.for_person_id = part.for_person_id.or(Some(part.debtor));
                loss.event_id = part.event_id;
                let note = match &part.description {
                    Some(description) => description.clone(),
                    None => self.word("Shortfall of a reimbursement", "Недостача возврата"),
                };
                self.emit(
                    TransactionKind::Expense,
                    day,
                    vec![loss],
                    Emit {
                        at: Some(now),
                        note: Some(note),
                        external_id: Some(format!("{key}shortfall:{}", part.part_id.uuid_string().to_lowercase())),
                        ..Default::default()
                    },
                );
            }
        }
    }

    // MARK: - Cases every history has

    /// Every rule gets at least one case on fixed days from the start, whatever the dice say, so
    /// even a short history checks each of them.
    fn guaranteed(&mut self, offset: i64, day: DateOnly) {
        let alex = self.people.alex.clone();
        let robin = self.people.robin.clone();
        let kim = self.people.kim.clone();
        let returned = |payback| Some(Fate::Returned(payback));
        match offset {
            1 => self.go_to_the_bar(day),
            2 => self.pay_fine(day, Some(6)),
            3 => self.order_online(day),
            4 => self.share_bill(
                day,
                ShareBill {
                    debtor: Some(alex),
                    fate: returned(Payback::Over),
                    due_in: Some(4),
                    ..ShareBill::default()
                },
            ),
            5 => self.share_bill(
                day,
                ShareBill {
                    debtor: Some(robin),
                    fate: returned(Payback::Short),
                    due_in: Some(5),
                    ..ShareBill::default()
                },
            ),
            6 => self
                .share_bill(day, ShareBill { debtor: Some(kim), fate: Some(Fate::WrittenOff), ..ShareBill::default() }),
            // Two bills of Alex's, paid back in one go, a little short: the newer one takes the loss.
            7 => self.share_bill(
                day,
                ShareBill {
                    debtor: Some(alex),
                    for_somebody_else: Some(true),
                    fate: returned(Payback::Exact),
                    due_in: Some(7),
                    ..ShareBill::default()
                },
            ),
            // Robin pays me back for the ticket, then the concert is cancelled.
            8 => self.share_bill(
                day,
                ShareBill {
                    debtor: Some(robin),
                    tickets: Some(true),
                    fate: returned(Payback::Exact),
                    due_in: Some(3),
                    cancelled_after: Some(3),
                    ..ShareBill::default()
                },
            ),
            9 => self.share_bill(
                day,
                ShareBill {
                    debtor: Some(alex),
                    fate: returned(Payback::Short),
                    due_in: Some(5),
                    ..ShareBill::default()
                },
            ),
            10 => self.buy_groceries(day, Some(true), false),
            PHONE_OFFSET => self.buy_phone(day),
            12 => {
                let jordan = self.people.jordan.clone();
                self.buy_gift(day, Some(jordan));
            }
            13 => {
                self.eat_out(day, Some(true));
                self.buy_gift(day, Some(robin));
            }
            15 => self.buy_coffee(day, true),
            16 => self.buy_groceries(day, Some(false), true),
            17 => self.return_purchase(day),
            18 => self
                .share_bill(day, ShareBill { debtor: Some(robin), fate: Some(Fate::Waiting), ..ShareBill::default() }),
            _ => {}
        }
    }

    // MARK: - Writing one operation

    /// Writes one operation and adds what it means to the known answers. A payment that only moves
    /// a debt is no spending; an everyday operation may be the one in two hundred I delete.
    fn emit(
        &mut self,
        kind: TransactionKind,
        day: DateOnly,
        specs: Vec<PartSpec>,
        options: Emit<'_>,
    ) -> TransactionEntry {
        let transaction_id = match options.id {
            Some(id) => id,
            None => self.rng.next_uuid(),
        };
        let occurred_at = match options.at {
            Some(moment) => moment,
            None => self.timestamp(day),
        };
        let currency = options.currency.clone().unwrap_or_else(CurrencyCode::rub);
        let rate = if currency == CurrencyCode::rub() { None } else { rub_per_unit(&currency) };
        let mut parts = Vec::with_capacity(specs.len());
        for spec in &specs {
            let rubles = match rate {
                Some(rate) => AmountE4::new(spec.amount.raw * whole(rate)),
                None => spec.amount,
            };
            let (quality, source) = self.stored(spec, kind);
            parts.push(TransactionPart {
                id: self.rng.next_uuid(),
                transaction_id,
                category_id: spec.category.as_ref().map(|c| c.id),
                category_source: spec.category_source,
                quality,
                quality_source: source,
                amount_e4: spec.amount,
                amount_rub_e4: rubles,
                for_whom: spec.for_whom,
                for_person_id: spec.for_person_id,
                reimbursable: spec.owed_by.is_some(),
                debtor_person_id: spec.owed_by,
                reimbursement_status: spec.owed_by.map(|_| spec.status.unwrap_or(ReimbursementStatus::Expected)),
                event_id: spec.event_id,
                goal_id: spec.goal_id,
                ..Default::default()
            });
        }
        // One operation in two hundred of all of them is deleted. Only everyday ones may vanish,
        // and the next everyday one vanishes whenever the history falls behind that share: it
        // holds at any density.
        let deleted = options.force_deleted || (options.may_vanish && (self.vanished + 1) * 200 <= self.written + 1);
        self.written += 1;
        if deleted {
            self.vanished += 1;
        }
        let mut deleted_at = deleted.then(|| occurred_at.adding_seconds(3_600));
        // Deleted within the hour, but never after the set is made.
        if let (Some(now), Some(moment)) = (self.now, deleted_at)
            && moment > now
        {
            deleted_at = Some(now.max(occurred_at));
        }
        let entry = TransactionEntry {
            transaction: Transaction {
                id: transaction_id,
                kind,
                occurred_at,
                currency,
                amount_e4: AmountE4::sum(parts.iter().map(|p: &TransactionPart| p.amount_e4)),
                rate,
                rate_date: rate.map(|_| day),
                rate_source: rate.map(|_| RateSource::Manual),
                amount_rub_e4: AmountE4::sum(parts.iter().map(|p: &TransactionPart| p.amount_rub_e4)),
                note: options.note.clone(),
                place_id: options.place.map(|p| p.id),
                payment_method_id: options.method.map(|m| m.id),
                period_month: options.period_month,
                debt_id: options.debt_id,
                credit_debt_id: options.credit_debt_id,
                external_id: options.external_id.clone(),
                // Pinned to the operation's own moment, so the same seed gives the same bytes.
                created_at: occurred_at,
                updated_at: deleted_at.unwrap_or(occurred_at),
                deleted_at,
                ..Default::default()
            },
            parts,
        };
        self.today.push((occurred_at, entry.clone()));
        if !deleted {
            self.record(&entry, &specs, day, !options.not_spending);
        }
        entry
    }

    /// What the operation means for the known answers. Deleted operations never get here.
    fn record(&mut self, entry: &TransactionEntry, specs: &[PartSpec], day: DateOnly, is_spending: bool) {
        let month = day.month_key();
        let transaction = &entry.transaction;
        for (part, spec) in entry.parts.iter().zip(specs) {
            let root = spec.category.as_ref().map(|c| c.parent_id.unwrap_or(c.id));
            let quality = part.quality.unwrap_or_else(|| self.rule_quality(spec.category.as_ref()));
            match transaction.kind {
                TransactionKind::Expense => {
                    if !is_spending {
                        continue;
                    }
                    if let Some(status) = part.reimbursement_status
                        && part.reimbursable
                    {
                        // Not mine unless written off; a returned one is settled with its reimbursement.
                        self.expectations.pay_for_others(part.amount_rub_e4, month, status);
                        if status == ReimbursementStatus::WrittenOff {
                            self.expectations.spend(part.amount_rub_e4, month, root, quality);
                        }
                    } else {
                        self.expectations.spend(part.amount_rub_e4, month, root, quality);
                    }
                }
                TransactionKind::Refund => {
                    // A part bought for somebody else and taken back: that money was never mine, so
                    // its refund leaves my spending alone.
                    if spec.owed_by.is_some() {
                        continue;
                    }
                    self.expectations.spend(-part.amount_rub_e4, month, root, quality);
                }
                TransactionKind::Income => {
                    let category_id = spec.category.as_ref().map(|c| c.id);
                    let cashback_to =
                        if category_id == Some(self.named.cashback.id) { transaction.payment_method_id } else { None };
                    let is_surplus = category_id == Some(self.named.surcharges.id);
                    self.expectations.receive(
                        part.amount_rub_e4,
                        transaction.period_month.unwrap_or(month),
                        cashback_to,
                        is_surplus,
                    );
                }
                // Money given back is neither income nor spending.
                TransactionKind::Reimbursement => {}
            }
        }
    }

    fn stored(&self, spec: &PartSpec, kind: TransactionKind) -> (Option<Quality>, Option<QualitySource>) {
        if kind != TransactionKind::Expense && kind != TransactionKind::Refund {
            return (None, None);
        }
        match spec.rating {
            Rating::ByCategory => (Some(self.rule_quality(spec.category.as_ref())), Some(QualitySource::Category)),
            Rating::ByHand(quality) => (Some(quality), Some(QualitySource::Manual)),
            Rating::Unrated => (None, None),
            Rating::Goal => (Some(Quality::Good), Some(QualitySource::System)),
        }
    }

    /// The quality the rules give a part of this category: its own, else its parent's, else
    /// neutral.
    fn rule_quality(&self, category: Option<&Category>) -> Quality {
        let Some(category) = category else { return Quality::Neutral };
        if let Some(quality) = category.quality {
            return quality;
        }
        category
            .parent_id
            .and_then(|parent| self.categories_by_id.get(&parent))
            .and_then(|parent| parent.quality)
            .unwrap_or(Quality::Neutral)
    }

    // MARK: - Small helpers

    fn word(&self, english: &str, russian: &str) -> String {
        if self.russian { russian.to_string() } else { english.to_string() }
    }

    /// Rubles scattered around `center`, in whole kopecks, never below `minimum`.
    fn amount(&mut self, center: i64, spread: i64, minimum: i64) -> AmountE4 {
        let value = self.rng.amount(AmountE4::whole(center), AmountE4::whole(spread));
        let kopecks = AmountE4::new(value.raw / 100 * 100);
        kopecks.max(AmountE4::whole(minimum))
    }

    /// The same for a foreign currency, in whole cents.
    fn cents(&mut self, center: i64, spread: i64, minimum: i64) -> AmountE4 {
        self.amount(center, spread, minimum)
    }

    /// A plausible time of day, so the operations of one day do not all land on midnight.
    fn timestamp(&mut self, day: DateOnly) -> Instant {
        let hours = self.rng.int(7, 22);
        let minutes = self.rng.int(0, 59);
        let seconds = hours * 3_600 + minutes * 60;
        self.calendar.start_of_day(day).adding_seconds(self.lived_so_far(seconds, day))
    }

    /// A time drawn over 07:00–22:59, pressed into the part of the last day lived before `now`:
    /// between 07:00 and `now` once the morning has come, between midnight and `now` before it.
    /// The draws stay the same, and so does their order.
    fn lived_so_far(&self, seconds: i64, day: DateOnly) -> i64 {
        let Some(now) = self.now else { return seconds };
        if day != self.last_day {
            return seconds;
        }
        let elapsed = 0.max(now.millis_since(self.calendar.start_of_day(day)) / 1000);
        let open = 7 * 3_600;
        let close = 23 * 3_600;
        if elapsed >= close {
            return seconds;
        }
        if elapsed <= open {
            return seconds * elapsed / close;
        }
        open + (seconds - open) * (elapsed - open) / (close - open)
    }
}

/// The options of one shared bill; each left out is drawn.
#[derive(Clone)]
struct ShareBill {
    debtor: Option<Person>,
    for_somebody_else: Option<bool>,
    currency: CurrencyCode,
    tickets: Option<bool>,
    fate: Option<Fate>,
    due_in: Option<i64>,
    cancelled_after: Option<i64>,
    event_id: Option<Uuid>,
}

impl Default for ShareBill {
    fn default() -> Self {
        ShareBill {
            debtor: None,
            for_somebody_else: None,
            currency: CurrencyCode::rub(),
            tickets: None,
            fate: None,
            due_in: None,
            cancelled_after: None,
            event_id: None,
        }
    }
}

/// Fixed, approximate rates, only to give synthetic foreign spending a plausible ruble figure —
/// never fetched, never real market data. Whole rubles, so a part converts exactly and the parts
/// of an operation add up in rubles too.
fn rub_per_unit(currency: &CurrencyCode) -> Option<Decimal> {
    match currency.code.as_str() {
        "USD" => Some(Decimal::from(95)),
        "EUR" => Some(Decimal::from(103)),
        _ => None,
    }
}

fn whole(rate: Decimal) -> i64 {
    decimal_math::int64_rounding(rate).unwrap_or(1)
}

/// The first eight bytes of an id as one number, high byte first.
pub(crate) fn high_word(id: Uuid) -> u64 {
    id.as_bytes()[..8].iter().fold(0u64, |acc, byte| (acc << 8) | u64::from(*byte))
}
