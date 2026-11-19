//! Port of CoreAccountingTests/DebtRulesTests.swift: debts, credits and their journal.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::debt_rules::{DebtEntryEffect, DebtError, DebtPaymentOutcome, DebtRules, NewDebtEntry};
use core_accounting::my_expenses_rule::MyExpensesRule;
use core_kit::model::{Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtOrigin, DebtType, Quality, SystemRole};
use core_kit::{AmountE4, DateOnly, Decimal, Uuid};

fn existing(number: u64, subcategory: Option<Uuid>) -> Debt {
    existing_debt(id(number), subcategory)
}

fn pay(
    debt: &Debt,
    amount: AmountE4,
    date: Option<DateOnly>,
    transaction: Option<Uuid>,
) -> Result<DebtPaymentOutcome, DebtError> {
    DebtRules::payment(debt, amount, date, transaction, None, None, false, Uuid::new_v4())
}

fn line(debt_id: Uuid, kind: DebtEntryKind, amount: AmountE4) -> DebtEntry {
    DebtRules::make_entry(NewDebtEntry::new(debt_id, kind, amount))
}

fn grouped(debt_id: Uuid, kind: DebtEntryKind, amount: AmountE4, group: &str) -> DebtEntry {
    DebtRules::make_entry(NewDebtEntry {
        group_name: Some(group.to_string()),
        ..NewDebtEntry::new(debt_id, kind, amount)
    })
}

#[test]
fn plusGrowsTheDebtAndMinusReducesIt() {
    assert_eq!(DebtRules::effect(DebtEntryKind::Borrowed), DebtEntryEffect::Increases);
    assert_eq!(DebtRules::effect(DebtEntryKind::TransferIn), DebtEntryEffect::Increases);
    assert_eq!(DebtRules::effect(DebtEntryKind::Payment), DebtEntryEffect::Decreases);
    assert_eq!(DebtRules::effect(DebtEntryKind::Offset), DebtEntryEffect::Decreases);
    assert_eq!(DebtRules::effect(DebtEntryKind::TransferOut), DebtEntryEffect::Decreases);
    assert_eq!(DebtRules::effect(DebtEntryKind::Adjustment), DebtEntryEffect::Signed);

    assert_eq!(DebtRules::signed_amount(money(100), DebtEntryKind::Borrowed), money(100));
    assert_eq!(DebtRules::signed_amount(money(100), DebtEntryKind::Payment), money(-100));
    assert_eq!(DebtRules::signed_amount(money(-100), DebtEntryKind::Payment), money(-100));
    assert_eq!(DebtRules::signed_amount(money(-100), DebtEntryKind::Adjustment), money(-100));
}

#[test]
fn theBalanceIsTheSumOfTheJournal() {
    let debt_id = id(200);
    let journal = vec![
        line(debt_id, DebtEntryKind::Borrowed, money(500_000)),
        line(debt_id, DebtEntryKind::Payment, money(25000)),
        line(debt_id, DebtEntryKind::Offset, money(5000)),
        line(debt_id, DebtEntryKind::Adjustment, money(-300)),
    ];
    assert_eq!(DebtRules::balance(&journal), money(469_700));
    assert_eq!(DebtRules::balance_of(debt_id, &journal), money(469_700));
    assert_eq!(DebtRules::balance_of(id(999), &journal), AmountE4::ZERO);
}

#[test]
fn groupsHaveTheirOwnTotalsInTheOrderTheyAppear() {
    let debt_id = id(200);
    let journal = vec![
        grouped(debt_id, DebtEntryKind::Borrowed, money(100_000), "Renovation"),
        line(debt_id, DebtEntryKind::Borrowed, money(50000)),
        grouped(debt_id, DebtEntryKind::Payment, money(30000), "Renovation"),
        grouped(debt_id, DebtEntryKind::Borrowed, money(20000), "Car"),
    ];
    let totals = DebtRules::group_totals(&journal);
    assert_eq!(
        totals.iter().map(|t| t.group_name.clone()).collect::<Vec<_>>(),
        vec![Some("Renovation".to_string()), None, Some("Car".to_string())]
    );
    assert_eq!(totals[0].total_e4, money(70000));
    assert_eq!(totals[0].count, 2);
    assert_eq!(totals[1].total_e4, money(50000));
    assert_eq!(totals[2].total_e4, money(20000));
    assert_eq!(AmountE4::sum(totals.iter().map(|t| t.total_e4)), DebtRules::balance(&journal));
}

/// «Техника» and «Техника » are one group, and a group of spaces is none: the card showed two
/// identical headers with two subtotals.
#[test]
fn aGroupIsNamedWithoutTheSpacesAroundIt() {
    let debt_id = id(200);
    let journal = vec![
        DebtRules::make_entry(NewDebtEntry {
            group_name: Some("Техника".into()),
            description: Some(" TV ".into()),
            ..NewDebtEntry::new(debt_id, DebtEntryKind::Borrowed, money(100))
        }),
        DebtRules::make_entry(NewDebtEntry {
            group_name: Some("Техника ".into()),
            description: Some("  ".into()),
            note: Some(" \n".into()),
            ..NewDebtEntry::new(debt_id, DebtEntryKind::Borrowed, money(50))
        }),
        DebtRules::make_entry(NewDebtEntry {
            group_name: Some("   ".into()),
            ..NewDebtEntry::new(debt_id, DebtEntryKind::Borrowed, money(20))
        }),
    ];
    assert_eq!(
        journal.iter().map(|e| e.group_name.clone()).collect::<Vec<_>>(),
        vec![Some("Техника".to_string()), Some("Техника".to_string()), None]
    );
    assert_eq!(
        journal.iter().map(|e| e.description.clone()).collect::<Vec<_>>(),
        vec![Some("TV".to_string()), None, None]
    );
    assert_eq!(journal[1].note, None);
    let totals = DebtRules::group_totals(&journal);
    assert_eq!(
        totals.iter().map(|t| t.group_name.clone()).collect::<Vec<_>>(),
        vec![Some("Техника".to_string()), None]
    );
    assert_eq!(totals.first().map(|t| t.total_e4), Some(money(150)));
}

#[test]
fn aShareOfTheFullAmount() {
    let half = DebtRules::share(money(1_000_000), "0.5".parse::<Decimal>().unwrap()).unwrap();
    assert_eq!(half, money(500_000));
    let third = DebtRules::share(money(100), Decimal::from(1) / Decimal::from(3)).unwrap();
    assert_eq!(third, m("33.3333"));

    let entry = DebtRules::make_share_entry(
        Uuid::new_v4(),
        id(200),
        DebtEntryKind::Borrowed,
        money(1_000_000),
        "0.5".parse::<Decimal>().unwrap(),
        None,
        None,
        Some("joint loan"),
        None,
    )
    .unwrap();
    assert_eq!(entry.amount_e4, money(500_000));
    assert_eq!(entry.full_amount_e4, Some(money(1_000_000)));
}

#[test]
fn aShareHasToBeAboveZeroAndAtMostTheWhole() {
    assert_eq!(DebtRules::share(money(1000), Decimal::ZERO), Err(DebtError::ShareOutOfRange));
    assert_eq!(DebtRules::share(money(1000), "1.5".parse::<Decimal>().unwrap()), Err(DebtError::ShareOutOfRange));
}

#[test]
fn aPaymentOnADebtIAlreadyHadIsAnExpenseAndReducesTheBalance() {
    let categories = StartingCategories::new();
    let debt = existing(200, Some(categories.loans_car));
    let outcome = pay(&debt, money(25000), Some(day("2026-03-05")), Some(id(1))).unwrap();

    assert_eq!(outcome.entry.amount_e4, money(-25000));
    assert_eq!(outcome.entry.kind, DebtEntryKind::Payment);
    assert_eq!(outcome.entry.transaction_id, Some(id(1)));
    assert!(outcome.is_expense());
    let expense = outcome.expense.as_ref().unwrap();
    assert_eq!(expense.amount_e4, money(25000));
    assert_eq!(expense.system_role(), SystemRole::Loans);
    assert_eq!(expense.subcategory_id, Some(categories.loans_car));
    assert_eq!(expense.quality, Quality::Neutral);
    assert_eq!(outcome.reduces_balance_by_e4(), money(25000));
}

#[test]
fn aPaymentOnSomethingBoughtInInstalmentsOnlyReducesTheBalance() {
    let debt = purchase_debt(id(200));
    let outcome = pay(&debt, money(10000), None, None).unwrap();
    assert_eq!(outcome.entry.amount_e4, money(-10000));
    assert!(outcome.expense.is_none());
    assert!(!outcome.is_expense());
}

#[test]
fn aPaymentNeedsAnAmountAboveZero() {
    assert_eq!(pay(&existing(200, None), AmountE4::ZERO, None, None).err(), Some(DebtError::NegativeAmount));
}

#[test]
fn somethingBoughtInInstalmentsIsNeverCountedTwice() {
    let categories = StartingCategories::new();
    let debt = purchase_debt(id(200));
    let purchase = entry_with(
        id(1),
        EntrySpec { on: "2026-01-10", credit_debt_id: Some(debt.id), ..Default::default() },
        vec![part(id(11), money(120_000), Some(categories.groceries))],
    );
    let payments = vec![
        entry_with(
            id(2),
            EntrySpec { on: "2026-02-10", debt_id: Some(debt.id), ..Default::default() },
            vec![part(id(21), money(60000), Some(categories.loans_car))],
        ),
        entry_with(
            id(3),
            EntrySpec { on: "2026-03-10", debt_id: Some(debt.id), ..Default::default() },
            vec![part(id(31), money(60000), Some(categories.loans_car))],
        ),
    ];
    let mut all = vec![purchase];
    all.extend(payments.iter().cloned());
    let total = MyExpensesRule::total(&all, &HashMap::from([(debt.id, debt.clone())]));
    assert_eq!(total, money(120_000));

    let mut journal = vec![
        DebtRules::credit_purchase_opening(&debt, money(120_000), None, Some(id(1)), None, Uuid::new_v4()).unwrap(),
    ];
    for payment in &payments {
        journal.push(pay(&debt, money(60000), None, Some(payment.id())).unwrap().entry);
    }
    assert_eq!(DebtRules::balance(&journal), AmountE4::ZERO);
    assert!(DebtRules::purchase_is_expense(&debt));
    assert!(!DebtRules::payment_is_expense(&debt));
}

#[test]
fn aDebtIAlreadyHadCountsItsPaymentsAndNothingElse() {
    let categories = StartingCategories::new();
    let debt = existing(200, Some(categories.loans_car));
    let payments = vec![
        entry_with(
            id(2),
            EntrySpec { on: "2026-02-10", debt_id: Some(debt.id), ..Default::default() },
            vec![part(id(21), money(25000), Some(categories.loans_car))],
        ),
        entry_with(
            id(3),
            EntrySpec { on: "2026-03-10", debt_id: Some(debt.id), ..Default::default() },
            vec![part(id(31), money(25000), Some(categories.loans_car))],
        ),
    ];
    assert_eq!(MyExpensesRule::total(&payments, &HashMap::from([(debt.id, debt.clone())])), money(50000));
    assert!(!DebtRules::purchase_is_expense(&debt));
    assert!(DebtRules::payment_is_expense(&debt));
}

#[test]
fn moneyComingBackOnADebtOwedToMeIsNeverMyExpense() {
    // A debt somebody owes me is created with the defaults of the model, and they say
    // «payments are expenses». On this side of the Debts section a payment is money coming
    // back to me, so it reduces the balance and nothing else: counting it as spending in Loans
    // would invent an expense out of money I received.
    let categories = StartingCategories::new();
    let friend = Debt {
        id: id(210),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Friend".into(),
        ..Default::default()
    };
    assert!(friend.payments_are_expenses);
    assert!(!DebtRules::payment_is_expense(&friend));

    let outcome = pay(&friend, money(5000), None, Some(id(1))).unwrap();
    assert_eq!(outcome.entry.amount_e4, money(-5000));
    assert!(outcome.expense.is_none());
    assert_eq!(outcome.reduces_balance_by_e4(), money(5000));

    let recorded = entry_with(
        id(1),
        EntrySpec { debt_id: Some(friend.id), ..Default::default() },
        vec![part(id(11), money(5000), Some(categories.loans_car))],
    );
    assert_eq!(MyExpensesRule::total(&[recorded], &HashMap::from([(friend.id, friend.clone())])), AmountE4::ZERO);
}

#[test]
fn theDefaultOfPaymentsAreExpensesFollowsTheOrigin() {
    assert!(DebtRules::default_payments_are_expenses(DebtOrigin::Existing));
    assert!(!DebtRules::default_payments_are_expenses(DebtOrigin::Purchase));
}

#[test]
fn anOffsetReducesTheDebtWithoutAPayment() {
    let debt = existing(200, None);
    let offset =
        DebtRules::offset(&debt, money(5000), Some(day("2026-03-01")), None, None, None, Uuid::new_v4()).unwrap();
    assert_eq!(offset.amount_e4, money(-5000));
    assert_eq!(offset.kind, DebtEntryKind::Offset);
}

fn move_debt(
    source: &Debt,
    destination: &Debt,
    amount: AmountE4,
    balance: Option<AmountE4>,
    date: Option<DateOnly>,
) -> Result<core_accounting::debt_rules::DebtTransfer, DebtError> {
    DebtRules::transfer(source, destination, amount, balance, date, None, None, None, Uuid::new_v4(), Uuid::new_v4())
}

#[test]
fn transferringADebtClosesTheFirstAndOpensALineInTheSecond() {
    let source = existing(200, None);
    let destination = Debt {
        id: id(210),
        direction: DebtDirection::IOwe,
        type_: DebtType::Personal,
        name: "Friend".into(),
        payments_are_expenses: true,
        origin: DebtOrigin::Existing,
        ..Default::default()
    };
    let transfer =
        move_debt(&source, &destination, money(100_000), Some(money(100_000)), Some(day("2026-03-15"))).unwrap();

    assert_eq!(transfer.out.debt_id, source.id);
    assert_eq!(transfer.out.kind, DebtEntryKind::TransferOut);
    assert_eq!(transfer.out.amount_e4, money(-100_000));
    assert_eq!(transfer.into.debt_id, destination.id);
    assert_eq!(transfer.into.kind, DebtEntryKind::TransferIn);
    assert_eq!(transfer.into.amount_e4, money(100_000));
    assert!(transfer.closes_source);
    assert!((transfer.out.amount_e4 + transfer.into.amount_e4).is_zero());

    let source_journal = vec![line(source.id, DebtEntryKind::Borrowed, money(100_000)), transfer.out.clone()];
    assert!(DebtRules::balance(&source_journal).is_zero());
    assert_eq!(DebtRules::balance([&transfer.into]), money(100_000));
}

#[test]
fn aPartialTransferLeavesTheSourceOpen() {
    let transfer =
        move_debt(&existing(200, None), &existing(210, None), money(40000), Some(money(100_000)), None).unwrap();
    assert!(!transfer.closes_source);
}

/// «Igor» has 30 000 left and 50 000 is typed: the source would close with −20 000 on it, a
/// closed debt showing money nobody will pay.
#[test]
fn aTransferOfMoreThanTheSourceHasIsRefused() {
    let (a, b) = (existing(200, None), existing(210, None));
    assert_eq!(move_debt(&a, &b, money(120_000), Some(money(100_000)), None).err(), Some(DebtError::ExceedsBalance));
    assert_eq!(move_debt(&a, &b, money(1), Some(AmountE4::ZERO), None).err(), Some(DebtError::ExceedsBalance));
    let all = move_debt(&a, &b, money(100_000), Some(money(100_000)), None).unwrap();
    assert!(all.closes_source);
}

#[test]
fn aDebtCannotBeTransferredIntoItself() {
    let debt = existing(200, None);
    assert_eq!(move_debt(&debt, &debt, money(1000), None, None).err(), Some(DebtError::SameDebt));
}

#[test]
fn theTwoListsHaveTheirOwnTotals() {
    let i_owe = existing(200, None);
    let owed_to_me = Debt {
        id: id(210),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Friend".into(),
        payments_are_expenses: false,
        origin: DebtOrigin::Existing,
        ..Default::default()
    };
    let closed = Debt {
        id: id(220),
        direction: DebtDirection::IOwe,
        type_: DebtType::Loan,
        name: "Old loan".into(),
        closed: true,
        ..Default::default()
    };
    let journal = vec![
        line(i_owe.id, DebtEntryKind::Borrowed, money(500_000)),
        line(i_owe.id, DebtEntryKind::Payment, money(100_000)),
        line(owed_to_me.id, DebtEntryKind::Borrowed, money(30000)),
        line(closed.id, DebtEntryKind::Borrowed, money(900_000)),
    ];
    let totals = DebtRules::balances(&[i_owe, owed_to_me, closed], &journal);
    assert_eq!(totals[&DebtDirection::IOwe], money(400_000));
    assert_eq!(totals[&DebtDirection::OwedToMe], money(30000));
}
