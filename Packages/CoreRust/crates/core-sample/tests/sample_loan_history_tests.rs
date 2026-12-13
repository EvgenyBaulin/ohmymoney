//! Port of CoreSampleTests/SampleLoanHistoryTests.swift: the bank loan of the sample was taken 300
//! days before the history begins, so it was paid for months before it too. Its journal says so,
//! month after month from the first due on, and the demo asks about nothing the sample did not mean
//! it to ask about.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::model::{Debt, DebtEntry, DebtEntryKind, DebtType};
use core_kit::{AmountE4, CalendarContext, DateOnly, MonthKey, Uuid};
use core_sample::{SampleDataGenerator, SampleDataSet};

fn endings() -> [DateOnly; 6] {
    [
        DateOnly::new(2026, 9, 18),
        DateOnly::new(2026, 3, 31),
        DateOnly::new(2026, 2, 28),
        DateOnly::new(2026, 1, 1),
        DateOnly::new(2026, 9, 25),
        DateOnly::new(2025, 12, 26),
    ]
}

fn set(ending_on: DateOnly, seed: u64, language: &str) -> SampleDataSet {
    SampleDataGenerator::new(seed).generate(6, ending_on, None, &CalendarContext::moscow(), language, 1)
}

struct Loan {
    debt: Debt,
    journal: Vec<DebtEntry>,
    began: DateOnly,
}

fn loan(set: &SampleDataSet) -> Loan {
    let debt = set.debts.iter().find(|d| d.type_ == DebtType::Loan).cloned().expect("a loan");
    let journal: Vec<DebtEntry> = set.debt_entries.iter().filter(|e| e.debt_id == debt.id).cloned().collect();
    let opening = journal.iter().find(|e| e.kind == DebtEntryKind::Borrowed).cloned().expect("opening");
    Loan { debt, began: opening.date.expect("a day"), journal }
}

/// One payment for every month from the first one the loan owes through the last of the history —
/// before the history as a line of the journal alone, in it as the operation and its line.
#[test]
fn everyMonthSinceTheLoanBeganHasItsPayment() {
    for ending in endings() {
        let set = set(ending, 20_260_920, "en");
        let loan = loan(&set);
        let payday = loan.debt.payment_day.expect("payday");
        let mut dates: Vec<DateOnly> =
            loan.journal.iter().filter(|e| e.kind == DebtEntryKind::Payment).filter_map(|e| e.date).collect();
        dates.sort();
        let last = *dates.last().expect("a payment");
        let mut first = loan.began.month_key();
        if DateOnly::new(first.year, first.month, payday) < loan.began {
            first = first.next();
        }
        let mut months: Vec<MonthKey> = Vec::new();
        let mut month = first;
        while month <= last.month_key() {
            months.push(month);
            month = month.next();
        }
        assert_eq!(dates.iter().map(|d| d.month_key()).collect::<Vec<_>>(), months, "{}", ending.iso());
        assert!(dates.iter().all(|d| d.day == payday));
        assert!(dates[0] >= loan.began, "nothing is paid before the loan began");
        assert!(last <= set.last_day);
    }
}

/// What comes before the history is the journal alone: no operation, no account, the monthly
/// payment each, and money that was never in the history does not move on any account.
#[test]
fn theEarlyPaymentsAreLinesOfTheJournalAlone() {
    let set = set(endings()[0], 20_260_920, "en");
    let loan = loan(&set);
    let early: Vec<_> = loan
        .journal
        .iter()
        .filter(|e| e.kind == DebtEntryKind::Payment && e.date.unwrap_or(set.first_day) < set.first_day)
        .collect();
    assert!(early.len() >= 9, "ten months between the loan and the history");
    for line in &early {
        assert!(line.transaction_id.is_none());
        assert!(line.payment_method_id.is_none());
        assert!(line.account_currency.is_none());
        assert_eq!(line.amount_e4, -AmountE4::whole(15_000));
        assert!(!line.closes_term);
    }
    assert_eq!(
        early.iter().map(|e| e.id).collect::<BTreeSet<_>>().len(),
        early.len(),
        "every line has an id of its own"
    );
    // The payments of the history are the operations' own, as ever.
    let in_history: Vec<_> = loan
        .journal
        .iter()
        .filter(|e| e.kind == DebtEntryKind::Payment && e.date.unwrap_or(set.last_day) >= set.first_day)
        .collect();
    assert!(in_history.len() >= 5);
    assert!(in_history.iter().all(|e| e.transaction_id.is_some()));
    // What is owed at the end is the loan less everything paid, and stays above zero.
    let balance = AmountE4::sum(loan.journal.iter().map(|e| e.amount_e4));
    assert!(balance.raw > 0);
    let paid = (early.len() + in_history.len()) as i64;
    assert_eq!(balance, AmountE4::whole(500_000) - AmountE4::whole(15_000 * paid));
}

/// The lines are not drawn: the same seed gives the same ids, and a different language the same
/// ones, since the ids come from the loan's own and the month.
#[test]
fn theIdsAreMadeNotDrawn() {
    let one = loan(&set(endings()[0], 20_260_920, "en"));
    let again = loan(&set(endings()[0], 20_260_920, "en"));
    assert_eq!(one.journal, again.journal);
    let russian = loan(&set(endings()[0], 20_260_920, "ru"));
    let early = |loan: &Loan| -> Vec<Uuid> {
        loan.journal
            .iter()
            .filter(|e| e.kind == DebtEntryKind::Payment && e.transaction_id.is_none())
            .map(|e| e.id)
            .collect()
    };
    assert_eq!(early(&one), early(&russian));
    let another = loan(&set(endings()[0], 7, "en"));
    let theirs: BTreeSet<Uuid> = early(&another).into_iter().collect();
    assert!(early(&one).iter().all(|id| !theirs.contains(id)));
}

/// A long history pays the loan off and stops: the journal never goes below zero, the last
/// payment is what was left, and each payment of the history matches its operation.
#[test]
fn aLongHistoryNeverPaysMoreThanIsOwed() {
    for months in [24, 30, 40] {
        let set = SampleDataGenerator::new(20_260_920).generate(
            months,
            endings()[0],
            None,
            &CalendarContext::moscow(),
            "en",
            1,
        );
        let loan = loan(&set);
        let mut payments: Vec<&DebtEntry> = loan.journal.iter().filter(|e| e.kind == DebtEntryKind::Payment).collect();
        payments.sort_by_key(|e| e.date);
        let mut owed = loan.journal.iter().find(|e| e.kind == DebtEntryKind::Borrowed).unwrap().amount_e4;
        for line in payments {
            assert!(line.amount_e4.raw < 0);
            owed += line.amount_e4;
            assert!(owed.raw >= 0, "{months} months, after {:?}", line.date);
            if let Some(id) = line.transaction_id {
                let operation = set.entries.iter().find(|e| e.transaction.id == id).expect("its operation");
                assert_eq!(operation.transaction.amount_e4, -line.amount_e4);
            }
        }
        if months >= 40 {
            assert_eq!(owed.raw, 0, "paid off, and nothing paid after");
        }
    }
}
