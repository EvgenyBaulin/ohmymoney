//! Port of CoreSampleTests/SampleAccountsTests.swift: the accounts layer over a history — its own
//! sequence of draws, pinned, and the history under it left exactly as the generator drew it.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use core_kit::model::{
    BalanceKey, EventKind, PaymentMethodKind, PlanningSettings, ReconciliationKind, ReconciliationOrigin,
    TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, MonthKey, Uuid};
use core_sample::sample_accounts::{kzt, usd_rate};
use core_sample::{SampleDataGenerator, SampleDataSet};

fn ending_on() -> DateOnly {
    DateOnly::new(2026, 9, 18)
}

fn moscow() -> CalendarContext {
    CalendarContext::moscow()
}

fn history_of(seed: u64, language: &str) -> SampleDataSet {
    SampleDataGenerator::new(seed).generate(6, ending_on(), None, &moscow(), language, 1)
}

fn history() -> SampleDataSet {
    history_of(20_260_920, "en")
}

fn layered_of(seed: u64, language: &str) -> SampleDataSet {
    history_of(seed, language).with_accounts(seed, &moscow(), language, None)
}

fn layered() -> SampleDataSet {
    layered_of(20_260_920, "en")
}

#[test]
fn reconciliationAdjustmentsAddNoExpectedSpending() {
    let set = layered();
    let category = set.settings.get(PlanningSettings::RECONCILE_EXPENSE_CATEGORY_KEY).expect("the category");
    let category_id = Uuid::parse(category).expect("an id");
    assert!(
        set.entries.iter().any(|e| e.transaction.external_id.as_deref().is_some_and(|k| k.starts_with("reconcile:")))
    );
    for month in set.expectations.month_keys() {
        assert_eq!(
            set.expectations.month(month).by_root_category.get(&Some(category_id)).copied().unwrap_or_default(),
            AmountE4::ZERO
        );
    }
}

/// The starting balances say they are the setup of the accounts, and every row of the sheet
/// records its difference: the short one has its operation, the others are at zero.
#[test]
fn theSheetRecordsAndTheOpeningIsTheSetup() {
    let set = layered();
    let opening = set.reconciliations.iter().find(|r| r.kind == ReconciliationKind::Opening).expect("an opening");
    assert_eq!(opening.origin, Some(ReconciliationOrigin::Setup));
    let sheet = set.reconciliations.iter().find(|r| r.kind == ReconciliationKind::Accounts).expect("a sheet");
    assert_eq!(sheet.origin, None);
    let opening_rows: Vec<_> = set.reconciled_balances.iter().filter(|b| b.reconciliation_id == opening.id).collect();
    let sheet_rows: Vec<_> = set.reconciled_balances.iter().filter(|b| b.reconciliation_id == sheet.id).collect();
    assert!(!opening_rows.is_empty());
    assert!(opening_rows.iter().all(|b| b.records_difference.is_none() && b.expected_e4.is_none()));
    assert!(!sheet_rows.is_empty());
    assert!(sheet_rows.iter().all(|b| b.records_difference == Some(true) && b.expected_e4.is_some()));
    assert_eq!(sheet_rows.iter().filter(|b| b.transaction_id.is_some()).count(), 1);
}

#[test]
fn theLayerDrawsTheSameSequence() {
    let history = history();
    let set = history.with_accounts(20_260_920, &moscow(), "en", None);
    assert_eq!(set.entries.len() - history.entries.len(), 43, "the number of added operations");
    assert_eq!(set.transfers.len(), 13, "the number of transfers");
    assert_eq!(
        common::accounts_digest(&set, &history),
        "53fb408bfdc931b116036342c426bb19f10fcf3ba01ea1cf16a47fe4b3cb333b",
        "the accounts layer drew a different sequence"
    );
}

/// The layer draws from a stream of its own: every operation of the history keeps its id, its
/// moment, its money and its category, and the digest the generator pins is still the same.
#[test]
fn theHistoryUnderTheLayerKeepsItsDraws() {
    let history = history();
    let set = layered();
    let ids: HashSet<Uuid> = history.entries.iter().map(|e| e.transaction.id).collect();
    let mut kept = history.clone();
    kept.entries = set.entries.iter().filter(|e| ids.contains(&e.transaction.id)).cloned().collect();
    assert_eq!(kept.entries.len(), history.entries.len());
    assert_eq!(common::sequence_digest(&kept), common::sequence_digest(&history));
    assert_eq!(set.categories[..history.categories.len()], history.categories[..]);
    assert_eq!(set.people[..history.people.len()], history.people[..]);
    assert_eq!(set.debt_entries[..history.debt_entries.len()], history.debt_entries[..]);
    assert_eq!(set.links[..history.links.len()], history.links[..]);
    let first: Vec<Uuid> = set.payment_methods.iter().take(3).map(|m| m.id).collect();
    let before: Vec<Uuid> = history.payment_methods.iter().take(3).map(|m| m.id).collect();
    assert_eq!(first, before);
}

/// What the history knew stays known, and the layer adds only what its own rows spend: no income,
/// no cashback, no surplus; a purchase in its month and root category, a refund taken off the
/// month and category of the part it takes back, a part paid for somebody else in nobody's
/// spending.
#[test]
fn theLayerOnlyAddsWhatItsOwnRowsSpend() {
    let history = history();
    let set = layered();
    let calendar = moscow();
    let before: HashSet<Uuid> = history.entries.iter().map(|e| e.transaction.id).collect();
    let categories: HashMap<Uuid, _> = set.categories.iter().map(|c| (c.id, c.clone())).collect();
    let mut parts: HashMap<Uuid, (TransactionEntry, TransactionPart)> = HashMap::new();
    for entry in &set.entries {
        for part in &entry.parts {
            parts.insert(part.id, (entry.clone(), part.clone()));
        }
    }
    let mut spent: BTreeMap<MonthKey, AmountE4> = BTreeMap::new();
    let mut by_root: BTreeMap<MonthKey, BTreeMap<Option<Uuid>, AmountE4>> = BTreeMap::new();
    let mut add = |amount: AmountE4, month: MonthKey, category: Option<Uuid>| {
        *spent.entry(month).or_default() += amount;
        let root = category.and_then(|id| categories.get(&id)).map(|c| c.parent_id.unwrap_or(c.id));
        *by_root.entry(month).or_default().entry(root).or_default() += amount;
    };
    for entry in set.entries.iter().filter(|e| !before.contains(&e.transaction.id)) {
        // The layer's reconciliation changes cash, never expected spending.
        if entry.transaction.external_id.as_deref().is_some_and(|k| k.starts_with("reconcile:")) {
            continue;
        }
        let month = calendar.day_of(entry.transaction.occurred_at).month_key();
        match entry.transaction.kind {
            TransactionKind::Expense => {
                for part in entry.parts.iter().filter(|p| !p.reimbursable) {
                    add(part.amount_rub_e4, month, part.category_id);
                }
            }
            TransactionKind::Refund => {
                for part in &entry.parts {
                    let target = part
                        .refund_of_part_id
                        .and_then(|id| parts.get(&id))
                        .expect("a refund of the layer takes back a part");
                    add(
                        -part.amount_rub_e4,
                        calendar.day_of(target.0.transaction.occurred_at).month_key(),
                        target.1.category_id,
                    );
                }
            }
            _ => {}
        }
    }
    assert!(!spent.is_empty());
    let non_zero = |values: &BTreeMap<Option<Uuid>, AmountE4>| -> BTreeMap<Option<Uuid>, AmountE4> {
        values.iter().filter(|(_, v)| !v.is_zero()).map(|(k, v)| (*k, *v)).collect()
    };
    let months: BTreeSet<MonthKey> =
        history.expectations.month_keys().into_iter().chain(set.expectations.month_keys()).collect();
    for month in months {
        let known = history.expectations.month(month);
        let now = set.expectations.month(month);
        assert_eq!(now.income, known.income, "{}: income", month.iso());
        assert_eq!(now.surplus, known.surplus, "{}: surplus", month.iso());
        assert_eq!(now.cashback_by_method, known.cashback_by_method, "{}: cashback", month.iso());
        assert_eq!(
            now.my_expenses,
            known.my_expenses + spent.get(&month).copied().unwrap_or_default(),
            "{}: spending",
            month.iso()
        );
        let mut expected = known.by_root_category.clone();
        for (root, amount) in by_root.get(&month).cloned().unwrap_or_default() {
            *expected.entry(root).or_default() += amount;
        }
        assert_eq!(non_zero(&now.by_root_category), non_zero(&expected), "{}: by category", month.iso());
    }
}

/// A row of the layer is the same row whichever day the history ends on. Only the difference the
/// sheet writes moves, with the sheet it belongs to.
#[test]
fn aRowOfTheLayerIsTheSameRowOnAnyDay() {
    let calendar = moscow();
    let layered = |day: i64| -> (SampleDataSet, HashSet<Uuid>) {
        let history =
            SampleDataGenerator::new(20_260_918).generate(6, DateOnly::new(2026, 8, day), None, &calendar, "en", 1);
        let ids = history.entries.iter().map(|e| e.transaction.id).collect();
        (history.with_accounts(20_260_918, &calendar, "en", None), ids)
    };
    for (first, second) in [(6, 20), (11, 29), (1, 31)] {
        let early = layered(first);
        let late = layered(second);
        let rows: HashMap<Uuid, &TransactionEntry> = late
            .0
            .entries
            .iter()
            .filter(|e| !late.1.contains(&e.transaction.id))
            .map(|e| (e.transaction.id, e))
            .collect();
        let mut shared = 0;
        for entry in early.0.entries.iter().filter(|e| !early.1.contains(&e.transaction.id)) {
            let Some(again) = rows.get(&entry.transaction.id) else { continue };
            if entry.transaction.external_id.as_deref().is_some_and(|k| k.starts_with("reconcile:")) {
                continue;
            }
            shared += 1;
            let label = format!("{first} → {second}: {}", entry.transaction.id.uuid_string());
            assert_eq!(again.transaction.kind, entry.transaction.kind, "{label}");
            assert_eq!(
                calendar.day_of(again.transaction.occurred_at),
                calendar.day_of(entry.transaction.occurred_at),
                "{label}"
            );
            assert_eq!(again.transaction.payment_method_id, entry.transaction.payment_method_id, "{label}");
            assert_eq!(
                again.parts.iter().map(|p| p.id).collect::<Vec<_>>(),
                entry.parts.iter().map(|p| p.id).collect::<Vec<_>>(),
                "{label}"
            );
            assert_eq!(
                again.parts.iter().map(|p| p.refund_of_part_id).collect::<Vec<_>>(),
                entry.parts.iter().map(|p| p.refund_of_part_id).collect::<Vec<_>>(),
                "{label}"
            );
        }
        assert!(shared > 20, "{first} → {second}: the rows of the days both histories hold");
        let transfers: HashMap<Uuid, _> = late.0.transfers.iter().map(|t| (t.id, t)).collect();
        for transfer in &early.0.transfers {
            let Some(again) = transfers.get(&transfer.id) else { continue };
            assert!(
                calendar.day_of(again.occurred_at) == calendar.day_of(transfer.occurred_at)
                    && again.from() == transfer.from()
                    && again.to() == transfer.to(),
                "{first} → {second}: transfer {}",
                transfer.id.uuid_string()
            );
        }
        let links: HashMap<Uuid, _> = late.0.links.iter().map(|l| (l.id, l)).collect();
        for link in &early.0.links {
            let Some(again) = links.get(&link.id) else { continue };
            assert!(again.part_id == link.part_id && again.reimbursement_tx_id == link.reimbursement_tx_id);
        }
    }
}

/// The goal in dollars is on its way on the last day of a history of any length: more than a
/// third of it is put aside, never all of it.
#[test]
fn theGoalInDollarsIsOnItsWay() {
    for months in [6, 12, 24] {
        for seed in [1u64, 7, 20_260_918] {
            let set = SampleDataGenerator::new(seed)
                .generate(months, ending_on(), None, &moscow(), "en", 1)
                .with_accounts(seed, &moscow(), "en", None);
            let goal = set.goals.iter().find(|g| g.currency == CurrencyCode::usd()).expect("a goal in dollars");
            let mut saved = Decimal::ZERO;
            for entry in &set.entries {
                for part in entry.parts.iter().filter(|p| p.goal_id == Some(goal.id)) {
                    saved += if entry.transaction.currency == CurrencyCode::usd() {
                        part.amount_e4.decimal()
                    } else {
                        part.amount_rub_e4.decimal() / usd_rate()
                    };
                }
            }
            let label = format!("{months} months, seed {seed}: {saved} of {}", goal.target_e4.decimal());
            assert!(saved < goal.target_e4.decimal(), "{label}");
            assert!(saved * Decimal::from(3) > goal.target_e4.decimal(), "{label}");
        }
    }
}

/// The money on the card in tenge and in the cash follows what is spent from them, so neither
/// piles up money nobody spends however long the history is.
#[test]
fn theCardInTengeAndTheCashFollowTheirSpending() {
    for months in [6, 12, 24] {
        for seed in [1u64, 7, 20_260_918] {
            let set = SampleDataGenerator::new(seed)
                .generate(months, ending_on(), None, &moscow(), "en", 1)
                .with_accounts(seed, &moscow(), "en", None);
            let opening =
                set.reconciliations.iter().find(|r| r.kind == ReconciliationKind::Opening).expect("an opening");
            let tenge = set.payment_methods.iter().find(|m| m.currencies() == vec![kzt()]).expect("the tenge card");
            let cash = set.payment_methods.iter().find(|m| m.kind == PaymentMethodKind::Cash).expect("the cash");
            let borrowed = AmountE4::sum(
                set.debt_entries.iter().filter(|e| e.payment_method_id == Some(cash.id)).map(|e| e.amount_e4),
            );
            for (key, extra) in [
                (BalanceKey { account_id: tenge.id, currency: kzt() }, AmountE4::ZERO),
                (BalanceKey { account_id: cash.id, currency: CurrencyCode::rub() }, borrowed),
            ] {
                let start = set
                    .reconciled_balances
                    .iter()
                    .find(|b| b.reconciliation_id == opening.id && b.key() == key)
                    .expect("a starting balance")
                    .actual_e4;
                let end = *set.account_expectations.get(&key).expect("an end");
                let label = format!("{months} months, seed {seed}, {}: {} → {}", key.currency.code, start.raw, end.raw);
                assert!(end.raw <= start.raw * 2 + extra.raw, "{label}");
            }
        }
    }
}

/// Of the two groups, the one in the summary comes first, in either language: the order is the
/// groups' own, not their names'.
#[test]
fn theGroupInTheSummaryComesFirst() {
    for language in ["en", "ru"] {
        let mut groups = layered_of(20_260_920, language).account_groups;
        groups.sort_by(|l, r| l.sort.cmp(&r.sort).then(l.name.cmp(&r.name)));
        assert_eq!(groups.iter().map(|g| g.in_summary).collect::<Vec<_>>(), vec![true, false]);
    }
}

/// Giving the history its accounts draws nothing: rubles stay, and every operation is on an
/// account that holds its currency or says what that account was charged. Done twice, nothing
/// more changes.
#[test]
fn assigningAccountsDrawsNothingAndMovesNoRuble() {
    let history = history();
    let assigned = history.assigning_accounts();
    assert_eq!(assigned.assigning_accounts().entries, assigned.entries);
    assert_eq!(assigned.assigning_accounts().payment_methods, assigned.payment_methods);
    assert_eq!(assigned.expectations, history.expectations);

    let accounts: HashMap<Uuid, _> = assigned.payment_methods.iter().map(|m| (m.id, m)).collect();
    assert!(assigned.payment_methods.iter().all(|m| m.currency == Some(CurrencyCode::rub())));
    assert_eq!(assigned.payment_methods.iter().filter(|m| m.other_currencies == vec![CurrencyCode::usd()]).count(), 2);
    for (entry, before) in assigned.entries.iter().zip(&history.entries) {
        assert_eq!(entry.transaction.id, before.transaction.id);
        assert_eq!(entry.transaction.amount_rub_e4, before.transaction.amount_rub_e4);
        assert_eq!(entry.parts, before.parts);
        let account = entry.transaction.payment_method_id.and_then(|id| accounts.get(&id)).expect("on an account");
        if account.holds(&entry.transaction.currency) {
            assert_eq!(entry.transaction.account_currency, None);
        } else {
            assert_eq!(entry.transaction.account_currency, Some(CurrencyCode::rub()));
            assert_eq!(entry.transaction.account_amount_e4, Some(entry.transaction.amount_rub_e4));
        }
    }
    assert!(assigned.entries.iter().any(|e| e.transaction.account_currency.is_some()));
}

#[test]
fn theSameSeedGivesTheSameLayerAndItIsAppliedOnce() {
    let first = layered();
    let second = layered();
    assert_eq!(first.entries, second.entries);
    assert_eq!(first.transfers, second.transfers);
    assert_eq!(first.reconciled_balances, second.reconciled_balances);
    assert_eq!(first.account_expectations, second.account_expectations);
    assert_eq!(first.expectations, second.expectations);

    let again = first.with_accounts(1, &moscow(), "en", None);
    assert_eq!(again.entries, first.entries);
    assert_eq!(again.payment_methods, first.payment_methods);
    assert_ne!(layered_of(7, "en").transfers, first.transfers);
}

/// Names follow the language of the set; the people and places stay made-up.
#[test]
fn theNamesFollowTheLanguage() {
    let russian = layered_of(20_260_920, "ru");
    let mut names: Vec<String> = russian.account_groups.iter().map(|g| g.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["Казахстан", "Россия"]);
    assert!(russian.payment_methods.iter().any(|m| m.name == "Мультивалютный счёт"));
    assert!(russian.categories.iter().any(|c| c.name == "Сверка" && c.kind == core_kit::model::CategoryKind::Expense));
    let english = layered();
    let mut names: Vec<String> = english.account_groups.iter().map(|g| g.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["Kazakhstan", "Russia"]);
    assert!(english.payment_methods.iter().any(|m| m.name == "Tenge card"));
}

/// The birthday with its budget is still to come on the last day of any history, and the New
/// Year under way or next has a budget — also one the history holds none of. Each is the only one
/// of its series on its date.
#[test]
fn theEventsWithBudgetsAreUnderWayOrToCome() {
    for (month, day, years_ahead) in
        [(12, 27, 0), (12, 28, 0), (12, 29, 0), (12, 30, 0), (12, 31, 0), (1, 1, -1), (1, 2, 0), (9, 18, 0)]
    {
        let last = DateOnly::new(2026, month, day);
        let set = SampleDataGenerator::new(11).generate(3, last, None, &moscow(), "en", 1).with_accounts(
            11,
            &moscow(),
            "en",
            None,
        );
        assert!(
            set.events.iter().any(|e| e.kind == EventKind::Birthday && e.budget_e4.is_some() && e.start_date > last),
            "ending {}",
            last.iso()
        );
        let new_year = DateOnly::new(last.year + years_ahead, 12, 28);
        let budgeted = set
            .events
            .iter()
            .filter(|e| e.kind == EventKind::NewYear && e.budget_e4.is_some() && e.end_date >= last)
            .map(|e| e.start_date)
            .min();
        assert_eq!(budgeted, Some(new_year), "ending {}", last.iso());
        for kind in [EventKind::Birthday, EventKind::NewYear] {
            let starts: Vec<DateOnly> = set.events.iter().filter(|e| e.kind == kind).map(|e| e.start_date).collect();
            let unique: HashSet<DateOnly> = starts.iter().copied().collect();
            assert_eq!(starts.len(), unique.len(), "{kind} twice on one date");
        }
    }
}

/// A history of a single day has no room for the features: it still gets its accounts, its
/// opening count and nothing after the moment it is made.
#[test]
fn aShortHistoryGetsWhatFits() {
    let day = DateOnly::new(2026, 9, 1);
    let now = moscow().start_of_day(day).adding_seconds(10 * 3_600);
    let history = SampleDataGenerator::new(3).generate(1, day, Some(now), &moscow(), "en", 1);
    let set = history.with_accounts(3, &moscow(), "en", Some(now));
    assert_eq!(set.account_groups.len(), 2);
    assert_eq!(set.reconciliations.iter().map(|r| r.kind).collect::<Vec<_>>(), vec![ReconciliationKind::Opening]);
    assert!(set.transfers.is_empty());
    assert!(!set.entries.iter().any(|e| e.transaction.occurred_at > now));
    assert_eq!(set.reconciled_balances.len(), 10);
}
