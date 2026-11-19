//! Port of CoreSampleTests/SampleLoanAndSavingsTests.swift: the education loan and the savings
//! account the sample adds after its later count — its own sequence of draws, pinned; every layer
//! under it left exactly as it was; and the loan and the account the way the app writes them.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::{moscow, through_the_counts, through_the_loan_and_savings};
use core_accounting::CategoryTree;
use core_accounting::accounts::account_balances::AccountBalances;
use core_kit::kit::interest_math::InterestMath;
use core_kit::model::{
    AccountSettings, CategoryKind, DebtDirection, DebtEntryKind, DebtOrigin, DebtType, GracePayment, InterestPeriod,
    PaymentMethodKind, SystemRole, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Instant, Uuid};
use core_sample::sample_loan_and_savings16::LoanAndSavingsDates;
use core_sample::{SampleDataGenerator, SampleDataSet};

fn calendar_day(entry: &TransactionEntry) -> DateOnly {
    moscow().day_of(entry.transaction.occurred_at)
}

#[test]
fn theLayerDrawsTheSameSequence() {
    let earlier = through_the_counts("en", false);
    let set = through_the_loan_and_savings("en");
    // Two tranches, two grace payments with their interest, and the interest of the savings.
    assert_eq!(set.entries.len() - earlier.entries.len(), 7);
    assert_eq!(
        common::loan_and_savings_digest(&set, &earlier),
        "a03b3d1055345c1b589d46dc99d6412ffa15ce53a3878d156507c0f19065aa26",
        "the education loan and the savings account drew a different sequence"
    );
}

/// Every layer under it keeps what it wrote: the layer only adds.
#[test]
fn theLayersUnderItAreKept() {
    let earlier = through_the_counts("en", false);
    let set = through_the_loan_and_savings("en");
    let by_id: HashMap<Uuid, &TransactionEntry> = set.entries.iter().map(|e| (e.transaction.id, e)).collect();
    assert!(earlier.entries.iter().all(|e| by_id.get(&e.transaction.id) == Some(&e)));
    assert_eq!(set.payment_methods[..earlier.payment_methods.len()], earlier.payment_methods[..]);
    assert_eq!(set.categories[..earlier.categories.len()], earlier.categories[..]);
    assert_eq!(set.debts[..earlier.debts.len()], earlier.debts[..]);
    assert_eq!(set.debt_entries[..earlier.debt_entries.len()], earlier.debt_entries[..]);
    assert_eq!(set.reconciliations[..earlier.reconciliations.len()], earlier.reconciliations[..]);
    assert_eq!(set.reconciled_balances[..earlier.reconciled_balances.len()], earlier.reconciled_balances[..]);
    assert!(earlier.transfers.iter().all(|t| set.transfers.contains(t)));
    assert!(set.cards == earlier.cards && set.cashback_rules == earlier.cashback_rules);
    assert_eq!(set.planning(), earlier.planning());
    assert!(set.places == earlier.places && set.events == earlier.events);
    let main = set.payment_methods.iter().find(|m| m.is_default && !m.archived).map(|m| m.id);
    for (key, amount) in &earlier.account_expectations {
        if Some(key.account_id) == main {
            continue;
        }
        assert_eq!(set.account_expectations.get(key), Some(amount), "{key:?}");
    }
}

/// The loan: the state programme at 3 %, interest charged by the bank, the main schedule two years
/// ahead over 180 months, its payments no expense.
#[test]
fn theEducationLoanIsTheStateProgramme() {
    let set = through_the_loan_and_savings("ru");
    let loan = set.debts.iter().find(|d| d.name == "Образовательный кредит").expect("the loan");
    assert!(
        loan.direction == DebtDirection::IOwe && loan.type_ == DebtType::Loan && loan.origin == DebtOrigin::Existing
    );
    assert!(loan.interest_rate == Some(Decimal::from(3)) && loan.accrues_interest);
    assert!(loan.grace.as_ref().map(|g| g.payment) == Some(GracePayment::Programme) && loan.repay_months == Some(180));
    assert!(!loan.payments_are_expenses && loan.monthly_payment_e4.is_none());
    let main_from = loan.grace.as_ref().expect("grace").main_from;
    assert_eq!(main_from, DateOnly::new(set.last_day.year + 2, set.last_day.month, 1));
    let payday = loan.payment_day.expect("a payday");
    assert!((1..=28).contains(&payday));
    assert!(loan.has_dues());
    let subcategory = set.categories.iter().find(|c| Some(c.id) == loan.loans_subcategory_id).expect("subcategory");
    assert_eq!(subcategory.name, loan.name);
    assert_eq!(
        set.categories.iter().find(|c| Some(c.id) == subcategory.parent_id).and_then(|c| c.system_role),
        Some(SystemRole::Loans)
    );
}

/// Two tranches, each an expense in «Образование» on the loan, the line of the journal that grows
/// the debt naming it; neither moves money.
#[test]
fn eachTrancheIsAnExpenseInEducation() {
    let set = through_the_loan_and_savings("ru");
    let loan = set.debts.iter().find(|d| d.accrues_interest).expect("the loan");
    let education = set.categories.iter().find(|c| c.name == "Образование").expect("education");
    let tranches: Vec<_> = set.debt_entries.iter().filter(|e| e.debt_id == loan.id && e.tranche).collect();
    assert_eq!(tranches.len(), 2);
    let positive: Vec<_> = set.debt_entries.iter().filter(|e| e.debt_id == loan.id && e.amount_e4.raw > 0).collect();
    assert_eq!(positive, tranches);
    let tree = CategoryTree::new(&set.categories);
    for line in tranches {
        assert!(line.kind == DebtEntryKind::Borrowed && line.amount_e4.raw > 0);
        let entry = set.entries.iter().find(|e| Some(e.transaction.id) == line.transaction_id).expect("its expense");
        assert!(
            entry.transaction.kind == TransactionKind::Expense && entry.transaction.credit_debt_id == Some(loan.id)
        );
        assert_eq!(entry.transaction.amount_e4, line.amount_e4);
        assert_eq!(entry.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![Some(education.id)]);
        assert_eq!(Some(calendar_day(entry)), line.date);
        assert!(!AccountBalances::moves_money(entry, &tree));
    }
}

/// Every grace due up to the last day is paid exactly what the programme asks — 40 % of the
/// interest of its month on the money drawn —, and beside each payment the interest operation the
/// app writes: all of the payment, on the loan as a purchase on credit.
#[test]
fn everyGraceDueIsPaidWithItsInterestBeside() {
    let set = through_the_loan_and_savings("en");
    let loan = set.debts.iter().find(|d| d.accrues_interest).expect("the loan");
    let payday = loan.payment_day.expect("a payday");
    let mut drawn: Vec<_> = set.debt_entries.iter().filter(|e| e.debt_id == loan.id && e.tranche).collect();
    drawn.sort_by_key(|e| e.date.unwrap_or(set.last_day));
    let mut running = AmountE4::ZERO;
    let segments: Vec<(DateOnly, AmountE4)> = drawn
        .iter()
        .map(|line| {
            running += line.amount_e4;
            (line.date.unwrap_or(set.last_day), running)
        })
        .collect();
    let mut payments: Vec<_> =
        set.debt_entries.iter().filter(|e| e.debt_id == loan.id && e.kind == DebtEntryKind::Payment).collect();
    payments.sort_by_key(|e| e.date.unwrap_or(set.last_day));
    assert_eq!(payments.len(), 2);
    let tree = CategoryTree::new(&set.categories);
    for line in payments {
        let due = line.date.expect("a due");
        assert!(due.day == payday && due < set.last_day);
        let previous = due.month_key().previous();
        let accrued = InterestMath::accrue(
            &segments,
            Decimal::from(3),
            DateOnly::new(previous.year, previous.month, payday),
            due,
        );
        let asked = InterestMath::cents(accrued * Decimal::from(4) / Decimal::from(10));
        assert_eq!(line.amount_e4, -asked, "{}", due.iso());

        let payment = set.entries.iter().find(|e| Some(e.transaction.id) == line.transaction_id).expect("payment");
        assert!(payment.transaction.debt_id == Some(loan.id) && payment.transaction.kind == TransactionKind::Expense);
        assert_eq!(payment.transaction.amount_e4, asked);
        assert_eq!(payment.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![loan.loans_subcategory_id]);
        assert!(AccountBalances::moves_money(payment, &tree));

        let interest = set
            .entries
            .iter()
            .find(|entry| {
                entry.transaction.external_id.as_deref()
                    == Some(
                        format!(
                            "debtinterest:{}:{}",
                            payment.transaction.id.uuid_string().to_lowercase(),
                            entry.transaction.id.uuid_string().to_lowercase()
                        )
                        .as_str(),
                    )
            })
            .expect("its interest");
        assert!(interest.transaction.credit_debt_id == Some(loan.id) && interest.transaction.debt_id.is_none());
        assert_eq!(interest.transaction.amount_e4, asked);
        assert_eq!(interest.transaction.occurred_at, payment.transaction.occurred_at);
        assert_eq!(interest.transaction.payment_method_id, payment.transaction.payment_method_id);
        assert_eq!(interest.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![loan.loans_subcategory_id]);
        assert!(!AccountBalances::moves_money(interest, &tree));
    }
}

/// Money moves on an account only after its last count before the layer: the counts under it
/// still find what they found.
#[test]
fn nothingMovesMoneyBeforeACountOfItsAccount() {
    let earlier = through_the_counts("en", false);
    let set = through_the_loan_and_savings("en");
    let before: HashSet<Uuid> = earlier.entries.iter().map(|e| e.transaction.id).collect();
    let tree = CategoryTree::new(&set.categories);
    let moments: HashMap<Uuid, Instant> =
        set.reconciliations.iter().map(|r| (r.id, r.reconciled_at.unwrap_or(Instant::from_millis(i64::MIN)))).collect();
    let last_count = |account: Uuid| -> Option<Instant> {
        earlier
            .reconciled_balances
            .iter()
            .filter(|b| b.account_id == account)
            .filter_map(|b| moments.get(&b.reconciliation_id).copied())
            .max()
    };
    for entry in set.entries.iter().filter(|e| !before.contains(&e.transaction.id)) {
        if !AccountBalances::moves_money(entry, &tree) {
            continue;
        }
        let Some(account) = entry.transaction.payment_method_id else { continue };
        let Some(counted) = last_count(account) else { continue };
        assert!(entry.transaction.occurred_at > counted, "{:?}", entry.transaction.id);
    }
    let transfers: HashSet<Uuid> = earlier.transfers.iter().map(|t| t.id).collect();
    for transfer in set.transfers.iter().filter(|t| !transfers.contains(&t.id)) {
        for account in [transfer.from_account_id, transfer.to_account_id] {
            let Some(counted) = last_count(account) else { continue };
            assert!(transfer.occurred_at > counted);
        }
    }
}

/// The savings account: 16 % paid monthly onto itself from the day it was opened, its first count
/// that day, the first month's interest recorded on the pay date in the category the setting
/// remembers, and a top-up from the main account.
#[test]
fn theSavingsAccountEarnsAndRecordsItsInterest() {
    let set = through_the_loan_and_savings("ru");
    let savings = set.payment_methods.iter().find(|m| m.name == "Накопительный счёт").expect("savings");
    let terms = savings.interest.as_ref().expect("terms");
    assert!(terms.rate == Decimal::from(16) && terms.period == InterestPeriod::Monthly && terms.capitalizes());
    assert!(terms.ends_on.is_none() && terms.day.is_none());
    let opened = terms.opened_on.expect("opened");
    assert!(opened.day <= 28);
    assert!(
        savings.kind == PaymentMethodKind::Account
            && savings.main_currency() == CurrencyCode::rub()
            && !savings.is_default
    );

    let count = set.reconciled_balances.iter().find(|b| b.account_id == savings.id).expect("count");
    assert!(count.is_starting_point());
    assert_eq!(set.reconciliations.iter().find(|r| r.id == count.reconciliation_id).map(|r| r.date), Some(opened));

    let category =
        set.settings.get(AccountSettings::INTEREST_CATEGORY_KEY).and_then(|v| Uuid::parse(v)).expect("category");
    assert_eq!(set.categories.iter().find(|c| c.id == category).map(|c| c.kind), Some(CategoryKind::Income));
    let income: Vec<_> = set
        .entries
        .iter()
        .filter(|e| {
            e.transaction.payment_method_id == Some(savings.id) && e.transaction.kind == TransactionKind::Income
        })
        .collect();
    assert_eq!(income.len(), 1);
    let paid = income[0];
    assert_eq!(paid.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![Some(category)]);
    let next = opened.month_key().next();
    let pay_date = DateOnly::new(next.year, next.month, opened.day);
    assert_eq!(calendar_day(paid), pay_date);

    // What the month earned: the balance of each day, the loan's first payment out of it.
    let mut balance: Vec<(DateOnly, AmountE4)> = vec![(opened, count.actual_e4)];
    for entry in set.entries.iter().filter(|e| e.transaction.payment_method_id == Some(savings.id)) {
        if entry.transaction.kind != TransactionKind::Expense || entry.transaction.debt_id.is_none() {
            continue;
        }
        let day = calendar_day(entry);
        assert!(day > opened && day < pay_date);
        balance.push((day, count.actual_e4 - entry.transaction.amount_e4));
    }
    assert_eq!(balance.len(), 2, "the loan's first grace payment is made from it");
    let earned = InterestMath::cents(InterestMath::accrue(&balance, Decimal::from(16), opened, pay_date));
    assert_eq!(paid.transaction.amount_e4, earned);
    assert!(earned.raw > 0);

    let main = set.payment_methods.iter().find(|m| m.is_default && !m.archived).expect("main");
    let top_up = set.transfers.iter().find(|t| t.to_account_id == savings.id).expect("top-up");
    assert!(top_up.from_account_id == main.id && top_up.occurred_at > paid.transaction.occurred_at);
}

/// The names in English.
#[test]
fn theNamesFollowTheLanguage() {
    let set = through_the_loan_and_savings("en");
    assert!(set.debts.iter().any(|d| d.name == "Education loan"));
    assert!(set.payment_methods.iter().any(|m| m.name == "Savings account"));
}

/// A history too short for the first tranche gets neither the loan nor the account.
#[test]
fn aShortHistoryGetsNeither() {
    let day = DateOnly::new(2026, 9, 1);
    let history = SampleDataGenerator::new(3).generate(1, day, None, &moscow(), "en", 1);
    let set: SampleDataSet = history.with_every_feature(3, &moscow(), "en", None, false);
    assert!(!set.debts.iter().any(|d| d.accrues_interest));
    assert!(!set.payment_methods.iter().any(|m| m.interest.is_some()));
}

/// The days work out for every last day of a year: the second due five to eight days before it,
/// the first a month earlier, the savings account opened before the first and paid after it, and
/// nothing past the 28th.
#[test]
fn theDaysFitEveryLastDay() {
    let calendar = moscow();
    let mut day = DateOnly::new(2027, 1, 1);
    for _ in 0..366 {
        let dates = LoanAndSavingsDates::new(day, &calendar).expect("dates");
        let gap = if dates.second_due.month_key() == day.month_key() {
            day.day - dates.second_due.day
        } else {
            calendar.days_in_month(dates.second_due.month_key()) - dates.second_due.day + day.day
        };
        assert!((5..=8).contains(&gap), "{}", day.iso());
        assert_eq!(dates.first_due.month_key().next(), dates.second_due.month_key());
        assert!(dates.first_tranche < dates.savings_opened && dates.savings_opened < dates.first_due);
        assert!(dates.first_due < dates.savings_paid && dates.savings_paid < dates.second_due);
        assert!(dates.first_due < dates.second_tranche && dates.second_tranche < dates.second_due);
        assert!(dates.payday <= 28 && dates.savings_opened.day <= 28);
        day = calendar.adding_days(1, day);
    }
}
