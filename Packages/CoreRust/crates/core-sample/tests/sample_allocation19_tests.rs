//! Port of CoreSampleTests/SampleAllocation19Tests.swift: the allocation, self-employment and the
//! owner's own currency the sample adds after the credit — its own sequence of draws, pinned;
//! every layer under it left as it was; and the rows the way the app writes them.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::{every_feature, moscow, through_the_credit};
use core_accounting::CategoryTree;
use core_kit::kit::currency_catalog::CurrencyCatalog;
use core_kit::kit::interest_math::InterestMath;
use core_kit::kit::iso_currencies::IsoCurrencies;
use core_kit::model::{
    AllocationAmount, AllocationRule, AllocationSettings, AllocationTarget, Category, CategoryKind, IncomeTax, Quality,
    RateSource, SelfEmploymentSettings, SystemRole, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Uuid};
use core_sample::SampleDataGenerator;
use core_sample::sample_credit19::latest_statement;

fn day_of(entry: &TransactionEntry) -> DateOnly {
    moscow().day_of(entry.transaction.occurred_at)
}

fn layered(language: &str) -> core_sample::SampleDataSet {
    every_feature(language, None, false)
}

#[test]
fn theLayerDrawsTheSameSequence() {
    assert_eq!(
        common::credit_digest(&layered("en"), &through_the_credit("en")),
        "682c56e6cc34e7d82f5fe6541790fc9c0976e24ddd72a6307c892892c68478a0",
        "the allocation layer drew a different sequence"
    );
}

/// The goal of the layer says why it is saved for, so the hard moments of a goal show on the
/// sample: «Зачем коплю» in the language of the set.
#[test]
fn theGoalSaysWhyItIsSavedFor() {
    let english = layered("en").goals.last().cloned().expect("a goal");
    assert_eq!(english.why_note.as_deref(), Some("The sea in July, with the whole family"));
    let russian = layered("ru").goals.last().cloned().expect("a goal");
    assert_eq!(russian.why_note.as_deref(), Some("Море в июле, всей семьёй"));
}

/// Everything under the layer is kept: it only adds.
#[test]
fn theLayersUnderItAreKept() {
    let earlier = through_the_credit("en");
    let set = layered("en");
    let old: HashSet<Uuid> = earlier.entries.iter().map(|e| e.transaction.id).collect();
    let kept: Vec<_> = set.entries.iter().filter(|e| old.contains(&e.transaction.id)).cloned().collect();
    assert_eq!(kept, earlier.entries);
    let kept: Vec<_> = set.transfers.iter().filter(|t| earlier.transfers.contains(t)).cloned().collect();
    assert_eq!(kept, earlier.transfers);
    assert_eq!(set.payment_methods[..earlier.payment_methods.len()], earlier.payment_methods[..]);
    assert_eq!(set.categories[..earlier.categories.len()], earlier.categories[..]);
    assert_eq!(set.goals[..earlier.goals.len()], earlier.goals[..]);
    assert!(set.debts == earlier.debts && set.debt_entries == earlier.debt_entries);
    assert_eq!(set.debt_costs, earlier.debt_costs);
    assert_eq!(set.reconciliations[..earlier.reconciliations.len()], earlier.reconciliations[..]);
    assert_eq!(set.banks, earlier.banks, "the debit account joins the bank of the credit card");
    let (now, before) = (set.planning(), earlier.planning());
    assert_eq!(now.scheduled, before.scheduled);
    assert_eq!(now.expected, before.expected);
    assert_eq!(
        now.budgets.iter().map(|b| b.id).collect::<Vec<_>>(),
        before.budgets.iter().map(|b| b.id).collect::<Vec<_>>()
    );
    assert!(earlier.allocation_rules.is_empty() && earlier.custom_currencies.is_empty());
}

/// «Отпуск 10 %» and «Подушка 10 %», the cushion's to the savings account; «Заработок» named.
#[test]
fn theRulesAreTenPercentEach() {
    let set = layered("ru");
    let vacation = set.goals.iter().find(|g| g.name == "Отпуск").expect("vacation");
    let category = set.categories.iter().find(|c| Some(c.id) == vacation.subcategory_id).expect("category");
    assert_eq!(
        set.categories.iter().find(|c| Some(c.id) == category.parent_id).and_then(|c| c.system_role),
        Some(SystemRole::Goals)
    );
    let cushion = set.payment_methods.iter().find(|m| m.cushion).expect("cushion");
    assert_eq!(
        set.allocation_rules,
        vec![
            AllocationRule {
                id: set.allocation_rules[0].id,
                target: AllocationTarget::Goal(vacation.id),
                amount: AllocationAmount::Percent(Decimal::from(10)),
                sort: 0,
                active: true,
            },
            AllocationRule {
                id: set.allocation_rules[1].id,
                target: AllocationTarget::Cushion(Some(cushion.id)),
                amount: AllocationAmount::Percent(Decimal::from(10)),
                sort: 1,
                active: true,
            },
        ]
    );
    let work = set.categories.iter().find(|c| c.name == "Заработок" && c.parent_id.is_none()).expect("work");
    assert_eq!(AllocationSettings::from_stored_values(&set.settings).earnings_category_id, Some(work.id));
}

/// Self-employment on, with the categories the app makes, the tax category and the deduction left
/// on the first day of the month before the last day's.
#[test]
fn selfEmploymentIsOnWithTheCategoriesOfTheApp() {
    let set = layered("ru");
    let settings = SelfEmploymentSettings::from_stored_values(&set.settings);
    assert!(settings.enabled && settings.offered);
    assert_eq!(settings.deduction_left_e4, Some(AmountE4::whole(4_000)));
    assert_eq!(settings.deduction_left_on, Some(set.last_day.month_key().previous().first_day()));
    let tree = CategoryTree::new(&set.categories);
    let named = |name: &str| -> &Category {
        set.categories.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("{name}"))
    };
    let work = named("Заработок");
    let self_employed = named("Самозанятость");
    assert!(self_employed.parent_id == Some(work.id) && self_employed.kind == CategoryKind::Income);
    assert_eq!(named("от физлиц").parent_id, Some(self_employed.id));
    assert_eq!(tree.tax(Some(named("от физлиц").id)), Some(IncomeTax { rate: Decimal::from(4), npd: true }));
    assert_eq!(tree.tax(Some(named("от организаций").id)), Some(IncomeTax { rate: Decimal::from(6), npd: true }));
    assert_eq!(tree.tax(Some(self_employed.id)), None);
    let tax = named("Налог самозанятого");
    assert!(settings.tax_category_id == Some(tax.id) && tax.kind == CategoryKind::Expense);
    assert_eq!(
        set.categories.iter().find(|c| Some(c.id) == tax.parent_id).map(|c| c.name.as_str()),
        Some("Налоги и сборы")
    );
}

/// Two incomes of self-employment on the debit account of «Т-Банк»; the tax of the month before —
/// 3 % of the income from individuals, 4 % of any from organisations, the rates the deduction
/// leaves — paid in the last day's month under `npd:<month>`.
#[test]
fn theTaxOfTheMonthBeforeIsPaid() {
    let set = layered("ru");
    let account = set.payment_methods.iter().find(|m| m.name == "Дебетовая Т-Банка").expect("account");
    assert_eq!(set.banks.iter().find(|b| Some(b.id) == account.bank_id).map(|b| b.name.as_str()), Some("Т-Банк"));
    let tree = CategoryTree::new(&set.categories);
    let incomes: Vec<_> = set
        .entries
        .iter()
        .filter(|e| {
            e.transaction.kind == TransactionKind::Income
                && tree.tax(e.parts.first().and_then(|p| p.category_id)).is_some()
        })
        .collect();
    assert_eq!(incomes.len(), 2);
    assert!(incomes.iter().all(|e| e.transaction.payment_method_id == Some(account.id)));
    let month = set.last_day.month_key().previous();
    let mut expected = Decimal::ZERO;
    for income in incomes.iter().filter(|e| day_of(e).month_key() == month) {
        let rate = tree.tax(income.parts[0].category_id).map(|t| t.rate).unwrap_or_default();
        let after = if rate == Decimal::from(4) { 3 } else { 4 };
        expected += income.transaction.amount_e4.decimal() * Decimal::from(after) / Decimal::from(100);
    }
    let key = format!("npd:{}", month.iso());
    let payment = set.entries.iter().find(|e| e.transaction.external_id.as_deref() == Some(key.as_str())).expect("tax");
    assert_eq!(payment.transaction.amount_e4, InterestMath::cents(expected));
    assert_eq!(payment.transaction.payment_method_id, Some(account.id));
    assert_eq!(
        payment.parts.first().and_then(|p| p.category_id),
        SelfEmploymentSettings::from_stored_values(&set.settings).tax_category_id
    );
    assert_eq!(day_of(payment).month_key(), set.last_day.month_key());
    assert!(day_of(payment) <= set.last_day);
}

/// The last income is allocated by the rules, a second after it: 10 % of the income less its tax
/// into «Отпуск» and as much to the cushion, both keyed `alloc:<income>:<uuid>`; the salaries of
/// the history are not.
#[test]
fn theLastIncomeIsAllocated() {
    let set = layered("ru");
    let keyed: Vec<_> = set
        .entries
        .iter()
        .filter(|e| e.transaction.external_id.as_deref().is_some_and(|k| k.starts_with("alloc:")))
        .collect();
    assert_eq!(keyed.len(), 1);
    let contribution = keyed[0];
    let income_id = contribution
        .transaction
        .external_id
        .as_deref()
        .and_then(|k| k.split(':').nth(1))
        .and_then(Uuid::parse)
        .expect("an income id");
    let income = set.entries.iter().find(|e| e.transaction.id == income_id).expect("income");
    assert_eq!(
        set.categories
            .iter()
            .find(|c| Some(c.id) == income.parts.first().and_then(|p| p.category_id))
            .map(|c| c.name.as_str()),
        Some("от организаций")
    );
    assert_eq!(contribution.transaction.occurred_at, income.transaction.occurred_at.adding_seconds(1));
    let tax = InterestMath::cents(income.transaction.amount_e4.decimal() * Decimal::from(4) / Decimal::from(100));
    let share = InterestMath::cents((income.transaction.amount_e4 - tax).decimal() / Decimal::from(10));
    assert_eq!(contribution.transaction.amount_e4, share);
    assert_eq!(
        contribution.parts.first().and_then(|p| p.goal_id),
        set.goals.iter().find(|g| g.name == "Отпуск").map(|g| g.id)
    );
    assert_eq!(contribution.parts.first().and_then(|p| p.quality), Some(Quality::Good));
    let transfer = set
        .transfers
        .iter()
        .find(|t| t.external_id.as_deref().is_some_and(|k| k.starts_with("alloc:")))
        .expect("transfer");
    let prefix = format!("alloc:{}:", income_id.uuid_string());
    assert!(transfer.external_id.as_deref().is_some_and(|k| k.starts_with(&prefix)));
    assert_ne!(transfer.external_id, contribution.transaction.external_id);
    assert!(transfer.from_amount_e4 == share && transfer.to_amount_e4 == share);
    assert_eq!(Some(transfer.from_account_id), income.transaction.payment_method_id);
    assert_eq!(set.payment_methods.iter().find(|m| m.id == transfer.to_account_id).map(|m| m.cushion), Some(true));
    assert_eq!(transfer.occurred_at, contribution.transaction.occurred_at);
}

/// «Мили»: a code that is no code of ISO 4217, no digits after the point, three rates typed by
/// hand inside the history.
#[test]
fn theOwnCurrencyHasItsRates() {
    let set = layered("ru");
    let miles = set.custom_currencies.first().expect("miles");
    assert_eq!(set.custom_currencies.len(), 1);
    assert!(miles.code == CurrencyCode::new("MIL") && miles.name == "Мили" && miles.fraction_digits == 0);
    assert!(!IsoCurrencies::contains(&miles.code));
    assert!(CurrencyCatalog::refusal_for_code("MIL", &[]).is_none());
    assert!(CurrencyCatalog::refusal(miles, &[]).is_none());
    assert_eq!(set.rates.len(), 3);
    assert!(set.rates.iter().all(|r| r.currency == miles.code && r.source == RateSource::Manual));
    let dates: Vec<_> = set.rates.iter().map(|r| r.date).collect();
    let mut sorted = dates.clone();
    sorted.sort();
    assert_eq!(dates, sorted);
    assert!(set.rates.iter().all(|r| r.date >= set.first_day && r.date <= set.last_day));
}

/// A history of a month gets none of it.
#[test]
fn aShortHistoryGetsNone() {
    let day = DateOnly::new(2026, 9, 1);
    let history = SampleDataGenerator::new(3).generate(1, day, None, &moscow(), "en", 1);
    let set = history.with_every_feature(3, &moscow(), "en", None, false);
    assert!(set.allocation_rules.is_empty() && set.custom_currencies.is_empty() && set.rates.is_empty());
    assert!(!SelfEmploymentSettings::from_stored_values(&set.settings).enabled);
}

/// The layer fits every last day: the tax is paid inside the last day's month and after the
/// incomes it pays for, the allocation comes after its income, nothing after the last day.
#[test]
fn theDaysFitEveryLastDay() {
    let days = [
        DateOnly::new(2026, 10, 1),
        DateOnly::new(2026, 10, 2),
        DateOnly::new(2026, 10, 3),
        DateOnly::new(2027, 3, 1),
        DateOnly::new(2027, 2, 28),
        DateOnly::new(2026, 12, 31),
    ];
    for last_day in days {
        let set = SampleDataGenerator::new(11).generate(4, last_day, None, &moscow(), "en", 1).with_every_feature(
            11,
            &moscow(),
            "en",
            None,
            false,
        );
        let month = last_day.month_key().previous();
        let key = format!("npd:{}", month.iso());
        let payment =
            set.entries.iter().find(|e| e.transaction.external_id.as_deref() == Some(key.as_str())).expect("tax");
        assert!(day_of(payment).month_key() == last_day.month_key() && day_of(payment) <= last_day);
        let tree = CategoryTree::new(&set.categories);
        let incomes: Vec<_> = set
            .entries
            .iter()
            .filter(|e| {
                e.transaction.kind == TransactionKind::Income
                    && tree.tax(e.parts.first().and_then(|p| p.category_id)).is_some()
            })
            .collect();
        assert_eq!(incomes.len(), 2, "{}", last_day.iso());
        for income in incomes.iter().filter(|e| day_of(e).month_key() == month) {
            assert!(income.transaction.occurred_at < payment.transaction.occurred_at);
        }
        assert!(!set.entries.iter().any(|e| day_of(e) > last_day));
        assert!(!set.transfers.iter().any(|t| moscow().day_of(t.occurred_at) > last_day));
        let statement = latest_statement(last_day);
        assert!(statement < last_day && statement.day == 5);
    }
}
