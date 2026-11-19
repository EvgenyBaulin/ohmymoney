//! Port of CoreAccountingTests/DebtDeletionTests.swift: deleting a debt, the debt goes, every
//! figure of the operations that point at it stays.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::category_tree::CategoryTree;
use core_accounting::debt_rules::{DebtDeletion, DebtRules, NewDebtEntry, PaymentMeaning};
use core_accounting::my_expenses_rule::MyExpensesRule;
use core_kit::model::{
    BalanceKey, Category, CategoryKind, Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtOrigin, DebtType,
    PaymentMethod, PaymentMethodKind, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Uuid};

fn card() -> Uuid {
    id(1)
}
fn phone_debt() -> Uuid {
    id(201)
}
fn now() -> Instant {
    moment("2026-09-27")
}

fn accounts() -> Vec<PaymentMethod> {
    vec![PaymentMethod {
        id: card(),
        name: "Card".into(),
        kind: PaymentMethodKind::Card,
        is_default: true,
        ..Default::default()
    }]
}

fn transaction(
    number: u64,
    kind: TransactionKind,
    at: &str,
    amount: i64,
    note: Option<&str>,
    credit: Option<Uuid>,
    debt: Option<Uuid>,
) -> Transaction {
    Transaction {
        id: id(number),
        note: note.map(String::from),
        payment_method_id: Some(card()),
        credit_debt_id: credit,
        debt_id: debt,
        ..Transaction::new(kind, moment(at), CurrencyCode::rub(), money(amount))
    }
}

fn journal_line(
    number: u64,
    debt: Uuid,
    kind: DebtEntryKind,
    amount: i64,
    date: Option<&str>,
    transaction_id: Option<Uuid>,
) -> DebtEntry {
    DebtRules::make_entry(NewDebtEntry {
        id: id(number),
        date: date.map(day),
        transaction_id,
        ..NewDebtEntry::new(debt, kind, money(amount))
    })
}

/// «Телефон» 60,000 ₽ bought on credit, three payments of 5,000 ₽ from the card.
fn phone(categories: &StartingCategories) -> (Debt, Vec<TransactionEntry>, Vec<DebtEntry>) {
    let debt = Debt {
        id: phone_debt(),
        direction: DebtDirection::IOwe,
        type_: DebtType::Installment,
        name: "Phone".into(),
        payments_are_expenses: false,
        origin: DebtOrigin::Purchase,
        ..Default::default()
    };
    let mut entries = vec![TransactionEntry {
        transaction: transaction(
            10,
            TransactionKind::Expense,
            "2026-06-01",
            60_000,
            Some("Phone"),
            Some(phone_debt()),
            None,
        ),
        parts: vec![TransactionPart {
            id: id(100),
            category_id: Some(categories.other),
            ..TransactionPart::new(id(10), money(60_000))
        }],
    }];
    let mut journal =
        vec![journal_line(50, phone_debt(), DebtEntryKind::Borrowed, 60_000, Some("2026-06-01"), Some(id(10)))];
    for month in 7..=9u64 {
        let payment_id = id(10 + month);
        let date = format!("2026-0{month}-05");
        entries.push(TransactionEntry {
            transaction: Transaction {
                id: payment_id,
                ..transaction(10 + month, TransactionKind::Expense, &date, 5000, None, None, Some(phone_debt()))
            },
            parts: vec![TransactionPart {
                id: id(100 + month),
                category_id: Some(categories.other),
                ..TransactionPart::new(payment_id, money(5000))
            }],
        });
        journal.push(journal_line(
            50 + month,
            phone_debt(),
            DebtEntryKind::Payment,
            5000,
            Some(&date),
            Some(payment_id),
        ));
    }
    (debt, entries, journal)
}

fn balances(
    entries: &[TransactionEntry],
    journal: &[DebtEntry],
    debt: &Debt,
    categories: &StartingCategories,
) -> Option<AmountE4> {
    AccountBalances::build(
        entries,
        &[],
        journal,
        &HashMap::from([(debt.id, debt.clone())]),
        &[],
        &[],
        &accounts(),
        &categories.tree,
        now(),
        &CalendarContext::utc(),
    )
    .balance(&BalanceKey::new(card(), CurrencyCode::rub()), now())
}

fn delete(debt: &Debt, journal: &[DebtEntry], entries: &[TransactionEntry], tree: &CategoryTree) -> DebtDeletion {
    DebtRules::deletion(debt, journal, entries, tree, Some(card()), &CalendarContext::utc(), now())
}

/// Spending stays 60,000 ₽ — the purchase — and the card stays −75,000 ₽.
#[test]
fn aDeletedDebtKeepsEveryFigureOfItsOperations() {
    let categories = StartingCategories::new();
    let (debt, entries, journal) = phone(&categories);
    let deletion = delete(&debt, &journal, &entries, &categories.tree);
    assert_eq!(deletion.debt.deleted_at, Some(now()));
    assert!(deletion.debt.is_deleted());
    let before = MyExpensesRule::total(&entries, &HashMap::from([(debt.id, debt.clone())]));
    let after = MyExpensesRule::total(&entries, &HashMap::from([(debt.id, deletion.debt.clone())]));
    assert_eq!(before, money(60_000));
    assert_eq!(after, before);
    assert_eq!(
        balances(&entries, &journal, &deletion.debt, &categories),
        balances(&entries, &journal, &debt, &categories)
    );
}

#[test]
fn deletionSaysWhatStaysForEachKindOfDebt() {
    let categories = StartingCategories::new();
    let (debt, entries, journal) = phone(&categories);
    let phone = delete(&debt, &journal, &entries, &categories.tree);
    assert_eq!(phone.meaning, PaymentMeaning::NotSpending);
    assert_eq!(phone.journal_lines, 4);
    assert_eq!(phone.operations, 3);
    assert_eq!(phone.credit_purchases.iter().map(|e| e.id()).collect::<Vec<_>>(), vec![id(10)]);
    assert_eq!(phone.balance, money(45_000));
    assert_eq!(phone.moves_money_lines, 0);
    assert!(!phone.warns_of_income_later());

    let mortgage = existing_debt(id(202), Some(categories.loans_car));
    assert_eq!(delete(&mortgage, &[], &[], &categories.tree).meaning, PaymentMeaning::LoansExpense);

    // Маша: 5,000 ₽ lent through the journal alone, money moved; 2,000 ₽ given back.
    let masha = Debt {
        id: id(203),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Masha".into(),
        payments_are_expenses: false,
        ..Default::default()
    };
    let mut lent = journal_line(60, masha.id, DebtEntryKind::Borrowed, 5000, Some("2026-08-01"), None);
    lent.payment_method_id = Some(card());
    lent.occurred_at = Some(moment("2026-08-01"));
    let repaid = journal_line(61, masha.id, DebtEntryKind::Payment, 2000, Some("2026-09-01"), Some(id(30)));
    let back = TransactionEntry {
        transaction: transaction(30, TransactionKind::Reimbursement, "2026-09-01", 2000, None, None, Some(masha.id)),
        parts: vec![TransactionPart::new(id(30), money(2000)).with_id(id(300))],
    };
    let owed = delete(&masha, &[lent, repaid], &[back], &categories.tree);
    assert_eq!(owed.meaning, PaymentMeaning::MoneyBack);
    assert_eq!(owed.operations, 1);
    assert_eq!(owed.moves_money_lines, 1);
    assert_eq!(owed.balance, money(3000));
}

trait WithId {
    fn with_id(self, id: Uuid) -> Self;
}
impl WithId for TransactionPart {
    fn with_id(mut self, id: Uuid) -> Self {
        self.id = id;
        self
    }
}

/// Deleting a debt owed to me with money still on it says a later repayment is income.
#[test]
fn anOwedToMeDebtWithABalanceWarnsOfIncome() {
    let categories = StartingCategories::new();
    let masha = Debt {
        id: id(203),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Masha".into(),
        payments_are_expenses: false,
        ..Default::default()
    };
    let lent = journal_line(60, masha.id, DebtEntryKind::Borrowed, 5000, None, None);
    let deletion = |journal: &[DebtEntry]| delete(&masha, journal, &[], &categories.tree);
    assert!(deletion(std::slice::from_ref(&lent)).warns_of_income_later());
    let repaid = journal_line(61, masha.id, DebtEntryKind::Payment, 5000, None, None);
    assert!(!deletion(&[lent, repaid]).warns_of_income_later());
}

#[test]
fn theLiveLoansSubcategoryGoesToTheArchive() {
    let categories = StartingCategories::new();
    let debt = existing_debt(id(200), Some(categories.loans_car));
    let deletion = delete(&debt, &[], &[], &categories.tree);
    let archived = deletion.archived_subcategory.as_ref();
    assert_eq!(archived.map(|c| c.id), Some(categories.loans_car));
    assert_eq!(archived.map(|c| c.archived), Some(true));
    assert_eq!(archived.map(|c| c.name.as_str()), Some("Car loan"));
}

#[test]
fn anArchivedOrMissingSubcategoryIsLeftAlone() {
    let categories = StartingCategories::new();
    let missing = delete(&existing_debt(id(200), Some(id(999))), &[], &[], &categories.tree);
    assert!(missing.archived_subcategory.is_none());
    let none = delete(&existing_debt(id(200), None), &[], &[], &categories.tree);
    assert!(none.archived_subcategory.is_none());
    let loan = Category {
        id: categories.loans_car,
        parent_id: Some(categories.loans),
        kind: CategoryKind::Expense,
        name: "Car loan".into(),
        archived: true,
        ..Default::default()
    };
    let archived = delete(&existing_debt(id(200), Some(categories.loans_car)), &[], &[], &CategoryTree::new(&[loan]));
    assert!(archived.archived_subcategory.is_none());
}

/// Paid: a live operation that paid the debt, or a payment line of its journal; money lent more
/// and offsets are not payments.
#[test]
fn thePaidDebtsAreTheOnesSomethingPaid() {
    let categories = StartingCategories::new();
    let (_, entries, journal) = phone(&categories);
    assert_eq!(DebtRules::paid_debts(&entries, &journal), [phone_debt()].into_iter().collect());
    let opening: Vec<DebtEntry> = journal.iter().filter(|e| e.kind == DebtEntryKind::Borrowed).cloned().collect();
    assert!(DebtRules::paid_debts(&entries[..1], &opening).is_empty());
    let by_hand = DebtRules::make_entry(NewDebtEntry::new(id(204), DebtEntryKind::Payment, money(100)));
    assert_eq!(DebtRules::paid_debts(&[], &[by_hand]), [id(204)].into_iter().collect());
    let mut deleted = entries[1].clone();
    deleted.transaction.deleted_at = Some(now());
    assert!(DebtRules::paid_debts(&[deleted], &opening).is_empty());
}
