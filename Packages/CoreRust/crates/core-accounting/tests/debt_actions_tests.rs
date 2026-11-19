//! Port of CoreAccountingTests/DebtActionsTests.swift: pay, adjust, close and a typed share.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::debt_rules::{DebtActionError, DebtRules};
use core_accounting::my_expenses_rule::MyExpensesRule;
use core_accounting::refund_index::RefundIndex;
use core_accounting::row_totals::RowTotals;
use core_kit::kit::zone::Zone;
use core_kit::model::{CategoryKind, CategorySource, Debt, DebtDirection, DebtEntryKind, DebtType, TransactionKind};
use core_kit::{AmountE4, CurrencyCode, Decimal, Uuid};

fn friend_owes_me(debt_id: u64, person: Option<Uuid>) -> Debt {
    Debt {
        id: id(debt_id),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Friend".into(),
        person_id: person,
        ..Default::default()
    }
}

fn written(draft: &core_kit::model::TransactionDraft, number: u64, at: &str) -> core_kit::model::TransactionEntry {
    draft.materialize(id(number), moment(at), &Zone::utc(), &|a| Ok(a)).unwrap()
}

#[test]
fn aPaymentOnADebtIOweIsAnExpenseAndOnADebtOwedToMeAReimbursement() {
    assert_eq!(DebtRules::payment_kind(&existing_debt(id(200), None)), TransactionKind::Expense);
    assert_eq!(DebtRules::payment_kind(&purchase_debt(id(200))), TransactionKind::Expense);
    assert_eq!(DebtRules::payment_kind(&friend_owes_me(210, Some(id(40)))), TransactionKind::Reimbursement);
    // Money coming back is neither income nor spending.
    assert!(TransactionKind::Reimbursement.reduces_spending());
    assert_eq!(TransactionKind::Reimbursement.category_kind(), CategoryKind::Expense);
}

#[test]
fn payingALoanGoesToItsLoansSubcategory() {
    let categories = StartingCategories::new();
    let debt = existing_debt(id(200), Some(categories.loans_car));
    let paid_at = moment("2026-03-05");
    let draft = DebtRules::payment_draft(&debt, money(25000), paid_at, Some(id(60)), Some(categories.loans));

    assert_eq!(draft.kind, TransactionKind::Expense);
    assert_eq!(draft.debt_id, Some(debt.id));
    assert_eq!(draft.credit_debt_id, None);
    assert_eq!(draft.amount, money(25000));
    assert_eq!(draft.currency, CurrencyCode::rub());
    assert_eq!(draft.occurred_at, paid_at);
    assert_eq!(draft.payment_method_id, Some(id(60)));
    assert!(draft.is_balanced());
    assert_eq!(draft.parts.len(), 1);
    let part = &draft.parts[0];
    assert_eq!(part.category_id, Some(categories.loans_car));
    assert_eq!(part.category_source, CategorySource::System);
    assert!(!part.reimbursable);

    // Written, it is 25 000 of my spending in Loans — the rule of a debt I already had.
    let entry = written(&draft, 1, "2026-03-05");
    assert_eq!(MyExpensesRule::total(&[entry], &HashMap::from([(debt.id, debt.clone())])), money(25000));
}

#[test]
fn withoutASubcategoryThePaymentGoesToTheLoansRoot() {
    let categories = StartingCategories::new();
    let debt = existing_debt(id(200), None);
    let draft = DebtRules::payment_draft(&debt, money(-500), moment("2026-03-05"), None, Some(categories.loans));
    assert_eq!(draft.amount, money(500));
    assert_eq!(draft.parts.first().and_then(|p| p.category_id), Some(categories.loans));
    assert_eq!(draft.parts.first().map(|p| p.amount), Some(money(500)));

    let nowhere = DebtRules::payment_draft(&debt, money(500), moment("2026-03-05"), None, None);
    assert_eq!(nowhere.parts.first().and_then(|p| p.category_id), None);
    assert_eq!(nowhere.parts.first().map(|p| p.category_source), Some(CategorySource::Manual));
}

/// Something bought in instalments: the payment is an operation on the debt, but the purchase
/// was the expense, so the payment adds nothing to my spending.
#[test]
fn payingSomethingBoughtInInstalmentsIsNotSpendingAgain() {
    let categories = StartingCategories::new();
    let debt = purchase_debt(id(200));
    let draft = DebtRules::payment_draft(&debt, money(10000), moment("2026-03-10"), None, Some(categories.loans));
    assert_eq!(draft.kind, TransactionKind::Expense);
    assert_eq!(draft.debt_id, Some(debt.id));
    let entry = written(&draft, 2, "2026-03-10");
    assert_eq!(MyExpensesRule::total(&[entry], &HashMap::from([(debt.id, debt.clone())])), AmountE4::ZERO);
}

#[test]
fn moneyAFriendGivesBackIsAReimbursementWithoutACategory() {
    let categories = StartingCategories::new();
    let debt = Debt {
        id: id(211),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Friend".into(),
        person_id: Some(id(41)),
        currency: CurrencyCode::usd(),
        loans_subcategory_id: Some(categories.loans_car),
        ..Default::default()
    };
    let draft = DebtRules::payment_draft(&debt, money(50), moment("2026-03-12"), Some(id(61)), Some(categories.loans));

    assert_eq!(draft.kind, TransactionKind::Reimbursement);
    assert_eq!(draft.currency, CurrencyCode::usd());
    assert_eq!(draft.debt_id, Some(debt.id));
    assert_eq!(draft.payment_method_id, Some(id(61)));
    let part = &draft.parts[0];
    assert_eq!(part.category_id, None);
    assert_eq!(part.for_person_id, Some(id(41)));
    assert_eq!(part.amount, money(50));

    let entry = written(&draft, 3, "2026-03-12");
    let debts = HashMap::from([(debt.id, debt.clone())]);
    assert_eq!(MyExpensesRule::total(std::slice::from_ref(&entry), &debts), AmountE4::ZERO);
    let totals = RowTotals::from_entries([&entry], &debts, &RefundIndex::default());
    assert_eq!(totals.income, AmountE4::ZERO);
    assert_eq!(totals.money_returned, money(50));
}

// MARK: adjust

#[test]
fn anAdjustmentIsTheNewBalanceMinusTheOld() {
    let debt = existing_debt(id(200), None);
    let down = DebtRules::adjustment(
        &debt,
        money(100_000),
        money(98500),
        Some(day("2026-03-31")),
        Some("bank statement"),
        Uuid::new_v4(),
    )
    .unwrap();
    assert_eq!(down.kind, DebtEntryKind::Adjustment);
    assert_eq!(down.debt_id, debt.id);
    assert_eq!(down.amount_e4, money(-1500));
    assert_eq!(down.date, Some(day("2026-03-31")));
    assert_eq!(down.note.as_deref(), Some("bank statement"));

    let up = DebtRules::adjustment(&debt, m("1000.50"), money(1200), None, None, Uuid::new_v4()).unwrap();
    assert_eq!(up.amount_e4, m("199.5"));

    // The journal lands on the balance typed in.
    let journal = vec![
        DebtRules::make_entry(core_accounting::debt_rules::NewDebtEntry::new(
            debt.id,
            DebtEntryKind::Borrowed,
            money(100_000),
        )),
        down,
    ];
    assert_eq!(DebtRules::balance(&journal), money(98500));
}

#[test]
fn anAdjustmentToTheSameBalanceIsRefused() {
    let result =
        DebtRules::adjustment(&existing_debt(id(200), None), money(700), money(700), None, None, Uuid::new_v4());
    assert_eq!(result.err(), Some(DebtActionError::NothingToAdjust));
}

// MARK: close

#[test]
fn closingKeepsTheRemainderUnlessItIsWrittenOff() {
    let debt = existing_debt(id(200), None);
    let (kept_debt, kept_entry) = DebtRules::closing(&debt, money(1200), false, None, Uuid::new_v4());
    assert!(kept_debt.closed);
    assert_eq!(kept_debt.id, debt.id);
    assert_eq!(kept_debt.name, debt.name);
    assert!(kept_entry.is_none());

    let (off_debt, entry) = DebtRules::closing(&debt, money(1200), true, Some(day("2026-04-01")), id(5));
    assert!(off_debt.closed);
    assert_eq!(entry.as_ref().map(|e| e.id), Some(id(5)));
    assert_eq!(entry.as_ref().map(|e| e.kind), Some(DebtEntryKind::Adjustment));
    assert_eq!(entry.as_ref().map(|e| e.amount_e4), Some(money(-1200)));
    assert_eq!(entry.as_ref().and_then(|e| e.date), Some(day("2026-04-01")));

    // An overpaid debt is brought back up to zero the same way.
    let (_, overpaid) = DebtRules::closing(&debt, money(-300), true, None, Uuid::new_v4());
    assert_eq!(overpaid.map(|e| e.amount_e4), Some(money(300)));
}

#[test]
fn closingASettledDebtWritesNothing() {
    let (closed, entry) =
        DebtRules::closing(&friend_owes_me(210, Some(id(40))), AmountE4::ZERO, true, None, Uuid::new_v4());
    assert!(closed.closed);
    assert!(entry.is_none());
}

// MARK: a share typed by hand

#[test]
fn aShareCanBeTypedManyWays() {
    let cases = [
        ("1/2", "0.5"),
        ("0.5", "0.5"),
        ("0,5", "0.5"),
        ("50%", "0.5"),
        (" 50 % ", "0.5"),
        ("1", "1"),
        ("100%", "1"),
        ("2/4", "0.5"),
        ("3/3", "1"),
        ("12,5%", "0.125"),
        ("1,5/3", "0.5"),
    ];
    for (text, expected) in cases {
        assert_eq!(DebtRules::parse_share(text), Some(expected.parse::<Decimal>().unwrap()), "{text}");
    }
}

#[test]
fn aThirdIsDividedExactly() {
    let third = DebtRules::parse_share(" 1 / 3 ").unwrap();
    assert_eq!(third, Decimal::from(1) / Decimal::from(3));
    assert_eq!(DebtRules::share(money(100), third).unwrap(), m("33.3333"));
}

#[test]
fn notAShare() {
    let cases = [
        "", " ", "0", "0/5", "1/0", "3/2", "1.5", "150%", "-1/2", "-0.5", "1/2/3", "half", "1/", "/2", "%", "50%%",
        "1//2",
    ];
    for text in cases {
        assert_eq!(DebtRules::parse_share(text), None, "{text:?}");
    }
}
