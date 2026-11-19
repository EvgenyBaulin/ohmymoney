//! Port of CoreSampleTests/SamplePlanningTests.swift: the sample's planning — payments, limits and
//! an expected income on top of the history.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_accounting::OperationLink;
use core_kit::model::{
    BudgetScope, Category, CategoryKind, ExpectedIncomeKind, ForWhom, Frequency, PaymentMethod, Person, PersonRelation,
    PlanningSettings, Quality, ScheduledKind, ScheduledPayment, Transaction, TransactionEntry, TransactionKind,
    TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, MonthKey, Uuid};
use core_sample::{SampleCatalog, SampleDataGenerator, SampleDataSet, SampleExpectations, SamplePlanning};

fn calendar() -> CalendarContext {
    CalendarContext::utc()
}

fn ending_on() -> DateOnly {
    DateOnly::new(2026, 9, 15)
}

fn make_set(seed: u64, language: &str) -> SampleDataSet {
    SampleDataGenerator::new(seed).generate(6, ending_on(), None, &calendar(), language, 1)
}

fn the_set() -> SampleDataSet {
    make_set(2026, "en")
}

fn category(name: &str, set: &SampleDataSet) -> Option<Uuid> {
    set.categories.iter().find(|c| c.name == name && c.kind == CategoryKind::Expense).map(|c| c.id)
}

fn payment(name: &str, planning: &SamplePlanning) -> ScheduledPayment {
    planning.scheduled.iter().find(|p| p.name == name).cloned().unwrap_or_else(|| panic!("{name}"))
}

fn catalog() -> Vec<Category> {
    SampleCatalog::make_categories("en", &SampleCatalog::category_seeds(), &mut Uuid::new_v4)
}

fn hand_made(
    categories: Vec<Category>,
    first_day: DateOnly,
    entries: Vec<TransactionEntry>,
    expectations: SampleExpectations,
) -> SampleDataSet {
    SampleDataSet {
        categories,
        people: vec![Person {
            id: Uuid::new_v4(),
            name: "Kim".into(),
            relation: PersonRelation::Family,
            ..Default::default()
        }],
        payment_methods: vec![
            PaymentMethod { id: Uuid::new_v4(), name: "Everyday card".into(), is_default: true, ..Default::default() },
            PaymentMethod { id: Uuid::new_v4(), name: "Travel card".into(), ..Default::default() },
        ],
        entries,
        cashback_category_id: Uuid::new_v4(),
        first_day,
        last_day: ending_on(),
        expectations,
        ..Default::default()
    }
}

fn income(whole: i64, day: DateOnly, category: Uuid, deleted: bool) -> TransactionEntry {
    let moment = calendar().start_of_day(day).adding_seconds(12 * 3_600);
    let id = Uuid::new_v4();
    TransactionEntry {
        transaction: Transaction {
            id,
            kind: TransactionKind::Income,
            occurred_at: moment,
            amount_e4: AmountE4::whole(whole),
            amount_rub_e4: AmountE4::whole(whole),
            deleted_at: deleted.then_some(moment),
            created_at: moment,
            updated_at: moment,
            ..Default::default()
        },
        parts: vec![TransactionPart {
            id: Uuid::new_v4(),
            transaction_id: id,
            category_id: Some(category),
            amount_e4: AmountE4::whole(whole),
            amount_rub_e4: AmountE4::whole(whole),
            ..Default::default()
        }],
    }
}

// What there is.

#[test]
fn theSampleCarriesFivePaymentsTwoLimitsAndAnExpectedIncome() {
    let planning = the_set().planning();
    assert_eq!(planning.scheduled.len(), 5);
    assert_eq!(planning.scheduled.iter().filter(|p| p.kind == ScheduledKind::Bill).count(), 2);
    assert_eq!(planning.scheduled.iter().filter(|p| p.kind == ScheduledKind::Subscription).count(), 3);
    assert!(planning.scheduled.iter().all(|p| p.active));
    assert_eq!(planning.prices.len(), 2);
    assert_eq!(planning.budgets.len(), 2);
    assert_eq!(planning.expected.len(), 1);
    assert_eq!(planning.expected_links.len(), 1);
    let ids: Vec<Uuid> = planning
        .scheduled
        .iter()
        .map(|p| p.id)
        .chain(planning.prices.iter().map(|p| p.id))
        .chain(planning.expected.iter().map(|p| p.id))
        .chain(planning.expected_links.iter().map(|p| p.id))
        .chain(planning.budgets.iter().map(|p| p.id))
        .collect();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
}

/// The rent and the mobile plan are the ones the history pays: the same amounts, days, categories
/// and card. The history paid 1 and 7 September, so they are next due in October.
#[test]
fn theBillsAreTheOnesTheHistoryPays() {
    let set = the_set();
    let planning = set.planning();
    let card = set.payment_methods.iter().find(|m| m.is_default).expect("card");

    let rent = payment("Apartment rent", &planning);
    assert_eq!(rent.kind, ScheduledKind::Bill);
    assert_eq!(rent.amount_e4, AmountE4::whole(45_000));
    assert_eq!(rent.currency, CurrencyCode::rub());
    assert_eq!(rent.freq, Frequency::Monthly);
    assert_eq!(rent.interval, 1);
    assert_eq!(rent.day, Some(1));
    assert_eq!(rent.next_date, Some(DateOnly::new(2026, 10, 1)));
    assert_eq!(rent.category_id, category("Rent", &set));
    assert_eq!(rent.payment_method_id, Some(card.id));
    assert_eq!(rent.remind_days_before, Some(3));

    let mobile = payment("Mobile plan", &planning);
    assert_eq!(mobile.amount_e4, AmountE4::whole(650));
    assert_eq!(mobile.day, Some(7));
    assert_eq!(mobile.next_date, Some(DateOnly::new(2026, 10, 7)));
    assert_eq!(mobile.category_id, category("Mobile", &set));

    // The history does pay them: 45 000 in Rent on 1 September, 650 in Mobile on the 7th.
    let september: Vec<_> = set
        .entries
        .iter()
        .filter(|e| {
            calendar().day_of(e.transaction.occurred_at).month_key() == MonthKey::new(2026, 9)
                && !e.transaction.is_deleted()
        })
        .collect();
    let paid_on = |payment: &ScheduledPayment, day: i64| -> Vec<&TransactionEntry> {
        september
            .iter()
            .copied()
            .filter(|e| {
                calendar().day_of(e.transaction.occurred_at).day == day
                    && e.parts.iter().map(|p| p.category_id).collect::<Vec<_>>() == vec![payment.category_id]
                    && e.transaction.amount_e4 == payment.amount_e4
            })
            .collect()
    };
    assert!(!paid_on(&rent, 1).is_empty());
    assert!(!paid_on(&mobile, 7).is_empty());

    // And they pay them the way «Mark as paid» does: each operation carries the link of its
    // payment and due date.
    for (payment, day) in [(&rent, 1), (&mobile, 7)] {
        let links: Vec<_> = paid_on(payment, day).iter().map(|e| e.transaction.external_id.clone()).collect();
        let expected =
            OperationLink::Scheduled { payment_id: payment.id, due: DateOnly::new(2026, 9, day) }.external_id();
        assert_eq!(links, vec![Some(expected)], "{}", payment.name);
    }
}

/// 149 at first, 199 from the same day three months before the coming charge, 249 from the coming
/// charge itself, 2–6 days after the last day of the history.
#[test]
fn theCloudSubscriptionHasAPriceHistoryAndAChangeAnnouncedAhead() {
    let set = the_set();
    let planning = set.planning();
    let cloud = payment("Cloud storage", &planning);
    let next = cloud.next_date.expect("next");
    assert_eq!(cloud.kind, ScheduledKind::Subscription);
    assert_eq!(cloud.amount_e4, AmountE4::whole(149));
    assert_eq!(cloud.category_id, category("Cloud", &set));
    assert!(next >= DateOnly::new(2026, 9, 17) && next <= DateOnly::new(2026, 9, 21));
    // What seed 2026 draws: a shifted draw is caught here, not only by the sequence digest.
    assert_eq!(next, DateOnly::new(2026, 9, 21));
    assert_eq!(cloud.day, Some(next.day));

    let mut prices = planning.prices.clone();
    prices.sort_by_key(|p| p.date);
    assert_eq!(prices.iter().map(|p| p.payment_id).collect::<Vec<_>>(), vec![cloud.id, cloud.id]);
    assert_eq!(prices.iter().map(|p| p.date).collect::<Vec<_>>(), vec![DateOnly::new(2026, 6, next.day), next]);
    assert_eq!(
        prices.iter().map(|p| p.amount_e4).collect::<Vec<_>>(),
        vec![AmountE4::whole(199), AmountE4::whole(249)]
    );
}

/// Music for Kim, family, who gives back 250 of its 299.
#[test]
fn musicIsPaidForARelativeWhoGivesMostOfItBack() {
    let set = the_set();
    let planning = set.planning();
    let music = payment("Music subscription", &planning);
    let kim = set.people.iter().find(|p| p.name == "Kim").expect("Kim");
    assert_eq!(kim.relation, PersonRelation::Family);
    assert_eq!(music.kind, ScheduledKind::Subscription);
    assert_eq!(music.amount_e4, AmountE4::whole(299));
    assert_eq!(music.for_whom, ForWhom::Family);
    assert_eq!(music.for_person_id, Some(kim.id));
    assert!(music.reimbursable);
    assert_eq!(music.debtor_person_id, Some(kim.id));
    assert_eq!(music.reimbursement_amount_e4, Some(AmountE4::whole(250)));
    assert_eq!(music.reimbursement_currency, Some(CurrencyCode::rub()));
    assert_eq!(music.category_id, category("Subscriptions & services", &set));
    let day = music.day.expect("day");
    assert!((1..=28).contains(&day));
    assert_eq!(day, 26, "the day seed 2026 draws");
    // The first such day on or after 15 September.
    let expected = if day >= 15 { DateOnly::new(2026, 9, day) } else { DateOnly::new(2026, 10, day) };
    assert_eq!(music.next_date, Some(expected));
}

#[test]
fn hostingIsPaidOnceAYearInDollarsOnTheTravelCard() {
    let set = the_set();
    let planning = set.planning();
    let hosting = payment("Domain and hosting", &planning);
    let travel_card = set.payment_methods.iter().find(|m| m.name == "Travel card").expect("travel card");
    assert_eq!(hosting.kind, ScheduledKind::Subscription);
    assert_eq!(hosting.currency, CurrencyCode::usd());
    assert_eq!(hosting.amount_e4, AmountE4::whole(48));
    assert_eq!(hosting.freq, Frequency::Yearly);
    assert_eq!(hosting.payment_method_id, Some(travel_card.id));
    assert_eq!(hosting.category_id, category("Hosting", &set));
    assert!(hosting.cancel_url.is_some());
    let month = hosting.month.expect("month");
    let day = hosting.day.expect("day");
    assert_eq!(month, 3, "the month seed 2026 draws");
    assert_eq!(day, 26, "the day seed 2026 draws");
    let next = hosting.next_date.expect("next");
    assert!(next.month == month && next.day == day);
    assert!(next >= ending_on() && next < DateOnly::new(2027, 9, 15));
}

// Limits.

/// Groceries with rollover and bad spending without, both from April, the first month of the
/// history, sized by the complete months April–August: the mean rounded up to a thousand for
/// groceries, down for bad spending.
#[test]
fn theLimitsStartWithTheHistoryAndFollowItsSpending() {
    let set = the_set();
    let planning = set.planning();
    let groceries = category("Groceries", &set).expect("groceries");
    let limit = planning.budgets.iter().find(|b| b.scope == BudgetScope::Category).expect("limit");
    let bad = planning.budgets.iter().find(|b| b.scope == BudgetScope::BadTotal).expect("bad");
    let april = MonthKey::new(2026, 4);
    assert_eq!(limit.category_id, Some(groceries));
    assert!(limit.rollover);
    assert_eq!(limit.start_month, Some(april));
    assert!(bad.category_id.is_none() && bad.for_whom.is_none() && !bad.rollover);
    assert_eq!(bad.start_month, Some(april));

    let months: Vec<MonthKey> = (4..=8).map(|m| MonthKey::new(2026, m)).collect();
    let thousand = AmountE4::whole(1_000).raw;
    let spent = AmountE4::sum(
        months
            .iter()
            .map(|m| set.expectations.month(*m).by_root_category.get(&Some(groceries)).copied().unwrap_or_default()),
    );
    let bad_spent = AmountE4::sum(
        months.iter().map(|m| set.expectations.month(*m).by_quality.get(&Quality::Bad).copied().unwrap_or_default()),
    );
    assert_eq!(limit.amount_e4.raw % thousand, 0);
    assert_eq!(bad.amount_e4.raw % thousand, 0);
    assert!(limit.amount_e4.raw * 5 >= spent.raw);
    assert!((limit.amount_e4.raw - thousand) * 5 < spent.raw);
    assert!(bad.amount_e4.raw * 5 <= bad_spent.raw);
    assert!((bad.amount_e4.raw + thousand) * 5 > bad_spent.raw);
}

/// Two complete months: groceries 20 300 and 23 100 — a mean of 21 700, a limit of 22 000; bad
/// spending 3 900 and 4 500 — a mean of 4 200, a limit of 4 000. September, not over yet, does not
/// count.
#[test]
fn aLimitIsTheMeanOfTheCompleteMonthsRounded() {
    let categories = catalog();
    let groceries = categories.iter().find(|c| c.name == "Groceries").expect("groceries").id;
    let mut expectations = SampleExpectations::default();
    let (july, august, september) = (MonthKey::new(2026, 7), MonthKey::new(2026, 8), MonthKey::new(2026, 9));
    expectations.spend(AmountE4::whole(20_300), july, Some(groceries), Quality::Neutral);
    expectations.spend(AmountE4::whole(23_100), august, Some(groceries), Quality::Neutral);
    expectations.spend(AmountE4::whole(90_000), september, Some(groceries), Quality::Neutral);
    expectations.spend(AmountE4::whole(3_900), july, None, Quality::Bad);
    expectations.spend(AmountE4::whole(4_500), august, None, Quality::Bad);
    expectations.spend(AmountE4::whole(50_000), september, None, Quality::Bad);
    let set = hand_made(categories, DateOnly::new(2026, 7, 1), vec![], expectations);

    let budgets = set.planning().budgets;
    assert_eq!(budgets.iter().map(|b| b.scope).collect::<Vec<_>>(), vec![BudgetScope::Category, BudgetScope::BadTotal]);
    assert_eq!(
        budgets.iter().map(|b| b.amount_e4).collect::<Vec<_>>(),
        vec![AmountE4::whole(22_000), AmountE4::whole(4_000)]
    );
    assert_eq!(budgets.iter().map(|b| b.start_month).collect::<Vec<_>>(), vec![Some(july), Some(july)]);
}

/// A history of one month has no complete month: the limits are 25 000 and 5 000.
#[test]
fn aHistoryWithoutACompleteMonthGetsTheDefaultLimits() {
    let set = hand_made(catalog(), DateOnly::new(2026, 9, 1), vec![], SampleExpectations::default());
    assert_eq!(
        set.planning().budgets.iter().map(|b| b.amount_e4).collect::<Vec<_>>(),
        vec![AmountE4::whole(25_000), AmountE4::whole(5_000)]
    );
}

// Expected income.

/// 40 000 in two parts, due 6 October — three weeks after 15 September. Its prepayment is the
/// latest live side job of the last 62 days that is less than the whole: not the one deleted on
/// the 10th, not the salary, not the side job of 30 000 000.
#[test]
fn theExpectedIncomeTakesTheLatestSideJobAsItsPrepayment() {
    let categories = catalog();
    let side_jobs = categories.iter().find(|c| c.name == "Side jobs").expect("side jobs").id;
    let work = categories.iter().find(|c| c.name == "Work" && c.kind == CategoryKind::Income).expect("work").id;
    let older = income(15_000, DateOnly::new(2026, 8, 20), side_jobs, false);
    let latest = income(12_000, DateOnly::new(2026, 9, 5), side_jobs, false);
    let salary = income(120_000, DateOnly::new(2026, 9, 6), work, false);
    let deleted = income(20_000, DateOnly::new(2026, 9, 10), side_jobs, true);
    let too_large = income(30_000_000, DateOnly::new(2026, 9, 12), side_jobs, false);
    let latest_id = latest.transaction.id;
    let set = hand_made(
        categories,
        DateOnly::new(2026, 8, 1),
        vec![older, latest, salary, deleted, too_large],
        SampleExpectations::default(),
    );

    let planning = set.planning();
    let income = planning.expected.first().expect("income");
    assert_eq!(income.name, "Website for a client");
    assert_eq!(income.kind, ExpectedIncomeKind::OneOff);
    assert_eq!(income.category_id, Some(side_jobs));
    assert!(income.person_id.is_none());
    assert_eq!(income.total_e4, AmountE4::whole(40_000));
    assert_eq!(income.currency, CurrencyCode::rub());
    assert_eq!(income.due_date, Some(DateOnly::new(2026, 10, 6)));
    assert_eq!(income.parts_expected, 2);
    assert!(!income.closed);
    assert_eq!(planning.expected_links.iter().map(|l| l.expected_income_id).collect::<Vec<_>>(), vec![income.id]);
    assert_eq!(planning.expected_links.iter().map(|l| l.transaction_id).collect::<Vec<_>>(), vec![latest_id]);
}

/// A side job paid at noon on 14 July is 62½ days older than the last operation, at midnight on
/// 15 September: too old to be the prepayment.
#[test]
fn anOldSideJobIsNoPrepayment() {
    let categories = catalog();
    let side_jobs = categories.iter().find(|c| c.name == "Side jobs").expect("side jobs").id;
    let groceries = categories.iter().find(|c| c.name == "Groceries").expect("groceries").id;
    let old = income(15_000, DateOnly::new(2026, 7, 14), side_jobs, false);
    let id = Uuid::new_v4();
    let at = calendar().start_of_day(ending_on());
    let shopping = TransactionEntry {
        transaction: Transaction {
            id,
            kind: TransactionKind::Expense,
            occurred_at: at,
            amount_e4: AmountE4::whole(100),
            amount_rub_e4: AmountE4::whole(100),
            created_at: at,
            updated_at: at,
            ..Default::default()
        },
        parts: vec![TransactionPart {
            id: Uuid::new_v4(),
            transaction_id: id,
            category_id: Some(groceries),
            amount_e4: AmountE4::whole(100),
            amount_rub_e4: AmountE4::whole(100),
            ..Default::default()
        }],
    };
    let set = hand_made(categories, DateOnly::new(2026, 7, 1), vec![old, shopping], SampleExpectations::default());
    assert_eq!(set.planning().expected.len(), 1);
    assert!(set.planning().expected_links.is_empty());
}

/// In the generated history the link, when there is one, points at a live side job of the
/// history: the planning adds no operation of its own.
#[test]
fn theLinkPointsAtAnIncomeOfTheHistory() {
    for seed in [0u64, 1, 2, 3, 2026] {
        let set = make_set(seed, "en");
        let side_jobs = set
            .categories
            .iter()
            .find(|c| c.name == "Side jobs" && c.kind == CategoryKind::Income)
            .expect("side jobs")
            .id;
        for link in set.planning().expected_links {
            let entry = set.entries.iter().find(|e| e.transaction.id == link.transaction_id).expect("entry");
            assert_eq!(entry.transaction.kind, TransactionKind::Income);
            assert!(!entry.transaction.is_deleted());
            assert!(entry.parts.iter().all(|p| p.category_id == Some(side_jobs)));
            assert!(entry.transaction.amount_rub_e4 < AmountE4::whole(40_000));
        }
    }
}

// Determinism.

#[test]
fn theSameSeedGivesTheSameRows() {
    let first = make_set(77, "en");
    let second = make_set(77, "en");
    assert_eq!(first.planning(), second.planning());
    assert_eq!(first.planning(), first.planning());
    assert_eq!(first.planning_book(), second.planning_book());
}

#[test]
fn anotherSeedGivesOtherIds() {
    let first: BTreeSet<Uuid> = make_set(77, "en").planning().scheduled.iter().map(|p| p.id).collect();
    let second: BTreeSet<Uuid> = make_set(78, "en").planning().scheduled.iter().map(|p| p.id).collect();
    assert!(first.is_disjoint(&second));
}

/// The planning is built on top of the history and takes nothing from its random stream.
#[test]
fn thePlanningLeavesTheHistoryAlone() {
    let set = make_set(2026, "en");
    let _ = set.planning();
    let again = make_set(2026, "en");
    assert_eq!(set.entries, again.entries);
    assert_eq!(set.expectations, again.expectations);
    assert_eq!(set.debt_entries, again.debt_entries);
}

/// The Debug menu swaps the sample's system categories for the database's own; the planning of
/// what is left is the same.
#[test]
fn aSetWithoutItsSystemCategoriesGivesTheSamePlanning() {
    let mut set = make_set(5, "en");
    let system: BTreeSet<Uuid> = set.categories.iter().filter(|c| c.system_role.is_some()).map(|c| c.id).collect();
    let adopted = Uuid::new_v4();
    set.categories = set
        .categories
        .iter()
        .filter(|c| !system.contains(&c.id))
        .map(|c| {
            let mut c = c.clone();
            if c.parent_id.is_some_and(|p| system.contains(&p)) {
                c.parent_id = Some(adopted);
            }
            c
        })
        .collect();
    assert_eq!(set.planning(), make_set(5, "en").planning());
}

#[test]
fn aRussianSampleHasRussianNamesAndTheSameCategories() {
    let set = make_set(2026, "ru");
    let planning = set.planning();
    let mut names: Vec<_> = planning.scheduled.iter().map(|p| p.name.clone()).collect();
    names.sort();
    assert_eq!(
        names,
        vec!["Аренда квартиры", "Домен и хостинг", "Мобильная связь", "Облачное хранилище", "Подписка на музыку"]
    );
    assert_eq!(planning.expected.iter().map(|e| e.name.clone()).collect::<Vec<_>>(), vec!["Сайт для клиента"]);
    assert!(planning.scheduled.iter().all(|p| p.category_id.is_some()));
    let rent = planning.scheduled.iter().find(|p| p.name == "Аренда квартиры").expect("rent");
    assert_eq!(rent.category_id, set.categories.iter().find(|c| c.name == "Аренда").map(|c| c.id));
    assert_eq!(planning.budgets.len(), 2);
}

/// The book carries the planning and the journals of the debts, with the default settings.
#[test]
fn theBookIsThePlanningWithTheDebtJournals() {
    let set = the_set();
    let book = set.planning_book();
    let planning = set.planning();
    assert_eq!(book.scheduled, planning.scheduled);
    assert_eq!(book.prices, planning.prices);
    assert_eq!(book.expected, planning.expected);
    assert_eq!(book.expected_links, planning.expected_links);
    assert_eq!(book.budgets, planning.budgets);
    assert_eq!(book.debt_entries, set.debt_entries);
    assert!(book.reconciliations.is_empty());
    assert_eq!(book.settings, PlanningSettings::default());
}
