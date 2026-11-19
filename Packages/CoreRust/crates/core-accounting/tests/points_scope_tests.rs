//! Port of CoreAccountingTests/PointsScopeTests.swift: points that count only at a place or on a
//! category.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::cashback::{CashbackFixture, Op};
use common::*;
use core_accounting::cards::cashback::{CashbackExpectation, CashbackHolder, CashbackRuleBook, CashbackSource};
use core_accounting::cards::points_scope_rules::{PointsScopeIssue, PointsScopeRules};
use core_accounting::category_tree::CategoryTree;
use core_kit::model::{
    CategoryKind, PartDraft, PaymentMethod, PointsScope, TransactionDraft, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CurrencyCode, Money, Uuid};

fn club() -> Uuid {
    id(60)
}
fn shop() -> Uuid {
    id(70)
}
fn other_shop() -> Uuid {
    id(71)
}
fn rub(text: &str) -> Money {
    Money::new(m(text), CurrencyCode::rub())
}
fn on_category(category: Uuid) -> Option<PointsScope> {
    Some(PointsScope { category_id: Some(category), ..Default::default() })
}
fn at_place(place: Uuid) -> Option<PointsScope> {
    Some(PointsScope { place_id: Some(place), ..Default::default() })
}

fn book(f: &CashbackFixture, scope: Option<PointsScope>) -> CashbackRuleBook {
    let mut accounts: Vec<PaymentMethod> = f
        .accounts
        .iter()
        .map(|a| {
            let mut a = a.clone();
            if a.id == f.alfa {
                a.cashback_points_account_id = Some(club());
            }
            a
        })
        .collect();
    accounts.push(club_account(scope));
    CashbackRuleBook::new(&f.rules, f.tree.clone(), &f.cards, &accounts, &[])
}

fn purchase(f: &CashbackFixture, parts: &[(Option<Uuid>, AmountE4)], place: Option<Uuid>) -> TransactionEntry {
    let mut entry = f.operation("09-12", parts, Some(f.alfa), Op::default());
    entry.transaction.place_id = place;
    entry
}

fn expected(f: &CashbackFixture, entry: &TransactionEntry, book: &CashbackRuleBook) -> Option<CashbackExpectation> {
    f.expected_with(entry, &HashMap::new(), Some(book))
}

fn club_account(scope: Option<PointsScope>) -> PaymentMethod {
    PaymentMethod { id: club(), name: "Coffee club".into(), points_scope: scope, ..Default::default() }
}

#[test]
fn aPurchaseInTheCategoryEarns() {
    let f = CashbackFixture::new();
    let b = book(&f, on_category(f.cafes));
    assert_eq!(expected(&f, &purchase(&f, &[(Some(f.cafes), money(1000))], None), &b).unwrap().money, rub("50"));
}

#[test]
fn aPurchaseInASubcategoryEarnsAsTheCategory() {
    let f = CashbackFixture::new();
    let b = book(&f, on_category(f.cafes));
    assert_eq!(expected(&f, &purchase(&f, &[(Some(f.coffee), money(400))], None), &b).unwrap().money, rub("20"));
}

#[test]
fn aPurchaseInAnotherCategoryEarnsNothing() {
    let f = CashbackFixture::new();
    let b = book(&f, on_category(f.cafes));
    assert!(expected(&f, &purchase(&f, &[(Some(f.supermarkets), money(2000))], None), &b).is_none());
    assert!(expected(&f, &purchase(&f, &[(None, money(2000))], None), &b).is_none());
}

#[test]
fn aScopeOnASubcategoryLeavesTheParentOut() {
    let f = CashbackFixture::new();
    let b = book(&f, on_category(f.coffee));
    assert!(expected(&f, &purchase(&f, &[(Some(f.cafes), money(1000))], None), &b).is_none());
    assert_eq!(expected(&f, &purchase(&f, &[(Some(f.coffee), money(1000))], None), &b).unwrap().money, rub("50"));
}

#[test]
fn onlyThePartsInsideTheScopeOfAReceiptEarn() {
    let f = CashbackFixture::new();
    let b = book(&f, on_category(f.cafes));
    let receipt = purchase(&f, &[(Some(f.cafes), money(1000)), (Some(f.home), money(3000))], None);
    let e = expected(&f, &receipt, &b).unwrap();
    assert_eq!(e.money, rub("50"));
    assert_eq!(e.source, CashbackSource::Rules(vec![id(341)]));
}

#[test]
fn withoutAScopeEveryPurchaseEarnsAsBefore() {
    let f = CashbackFixture::new();
    let receipt = purchase(&f, &[(Some(f.cafes), money(1000)), (Some(f.home), money(3000))], None);
    let before = f.expected(&receipt).unwrap();
    for b in [book(&f, None), book(&f, Some(PointsScope::default()))] {
        assert_eq!(expected(&f, &receipt, &b), Some(before.clone()));
        assert_eq!(before.money, rub("80"));
    }
}

#[test]
fn aPlaceScopeEarnsOnlyAtThatPlace() {
    let f = CashbackFixture::new();
    let b = book(&f, at_place(shop()));
    let home = [(Some(f.home), money(1000))];
    assert_eq!(expected(&f, &purchase(&f, &home, Some(shop())), &b).unwrap().money, rub("10"));
    assert!(expected(&f, &purchase(&f, &home, Some(other_shop())), &b).is_none());
    assert!(expected(&f, &purchase(&f, &home, None), &b).is_none());
}

#[test]
fn aPlaceAndACategoryMustBothHold() {
    let f = CashbackFixture::new();
    let b = book(&f, Some(PointsScope { place_id: Some(shop()), category_id: Some(f.supermarkets) }));
    let groceries = [(Some(f.supermarkets), money(1000))];
    assert_eq!(expected(&f, &purchase(&f, &groceries, Some(shop())), &b).unwrap().money, rub("30"));
    assert!(expected(&f, &purchase(&f, &[(Some(f.home), money(1000))], Some(shop())), &b).is_none());
    assert!(expected(&f, &purchase(&f, &groceries, Some(other_shop())), &b).is_none());
}

#[test]
fn aTypedCashbackStandsWhateverTheScope() {
    let f = CashbackFixture::new();
    let b = book(&f, on_category(f.cafes));
    let mut groceries = purchase(&f, &[(Some(f.supermarkets), money(2000))], None);
    groceries.transaction.cashback = Some(rub("40"));
    assert_eq!(expected(&f, &groceries, &b).unwrap().money, rub("40"));
}

#[test]
fn theBookTellsWhereAHolderEarns() {
    let f = CashbackFixture::new();
    let b = book(&f, on_category(f.cafes));
    assert_eq!(b.earning_scope(CashbackHolder::Account(f.alfa)), on_category(f.cafes));
    assert_eq!(b.earning_scope(CashbackHolder::Card(f.alfa_card)), on_category(f.cafes));
    assert_eq!(b.earning_scope(CashbackHolder::Account(f.t_bank)), None);
    assert!(b.earns(CashbackHolder::Card(f.alfa_card), Some(f.coffee), None));
    assert!(!b.earns(CashbackHolder::Card(f.alfa_card), Some(f.home), None));
    assert!(b.earns(CashbackHolder::Card(f.black), Some(f.home), None));
}

#[test]
fn spendingInsideTheScopeSaysNothing() {
    let f = CashbackFixture::new();
    let account = club_account(on_category(f.cafes));
    for category in [f.cafes, f.coffee] {
        assert!(
            PointsScopeRules::spending_issues(
                TransactionKind::Expense,
                &[Some(category)],
                None,
                Some(&account),
                &f.tree
            )
            .is_empty()
        );
    }
}

#[test]
fn spendingOnAnotherCategoryIsNamedNotRefused() {
    let f = CashbackFixture::new();
    let account = club_account(on_category(f.cafes));
    assert_eq!(
        PointsScopeRules::spending_issues(
            TransactionKind::Expense,
            &[Some(f.coffee), Some(f.home), Some(f.supermarkets), None],
            None,
            Some(&account),
            &f.tree
        ),
        vec![PointsScopeIssue::OtherCategory { parts: 2 }]
    );
}

#[test]
fn spendingAtAnotherPlaceIsNamed() {
    let f = CashbackFixture::new();
    let account = club_account(at_place(shop()));
    let draft = TransactionDraft {
        kind: TransactionKind::Expense,
        amount: money(300),
        place_id: Some(other_shop()),
        payment_method_id: Some(club()),
        parts: vec![PartDraft { category_id: Some(f.home), amount: money(300), ..Default::default() }],
        ..Default::default()
    };
    assert_eq!(
        PointsScopeRules::spending_issues_draft(&draft, Some(&account), &f.tree),
        vec![PointsScopeIssue::OtherPlace]
    );
    let here = TransactionDraft { place_id: Some(shop()), ..draft };
    assert!(PointsScopeRules::spending_issues_draft(&here, Some(&account), &f.tree).is_empty());
}

#[test]
fn onlyAnExpenseFromAScopedAccountIsChecked() {
    let f = CashbackFixture::new();
    let scoped = club_account(on_category(f.cafes));
    for kind in [TransactionKind::Income, TransactionKind::Refund, TransactionKind::Reimbursement] {
        assert!(PointsScopeRules::spending_issues(kind, &[Some(f.home)], None, Some(&scoped), &f.tree).is_empty());
    }
    let plain = club_account(None);
    for account in [Some(&plain), None] {
        assert!(
            PointsScopeRules::spending_issues(TransactionKind::Expense, &[Some(f.home)], None, account, &f.tree)
                .is_empty()
        );
    }
}

#[test]
fn theAccountsAPurchaseMayBePaidFrom() {
    let f = CashbackFixture::new();
    let anywhere = PaymentMethod { id: id(80), name: "Card".into(), ..Default::default() };
    let cafe_club = club_account(on_category(f.cafes));
    let shop_points =
        PaymentMethod { id: id(81), name: "Shop".into(), points_scope: at_place(shop()), ..Default::default() };
    let all = [anywhere, cafe_club, shop_points];
    let ids = |v: Vec<PaymentMethod>| v.iter().map(|a| a.id).collect::<Vec<_>>();
    assert_eq!(ids(PointsScopeRules::spendable(&all, Some(f.coffee), None, &f.tree)), vec![id(80), club()]);
    assert_eq!(ids(PointsScopeRules::spendable(&all, Some(f.home), Some(shop()), &f.tree)), vec![id(80), id(81)]);
}

#[test]
fn anEmptyScopeIsKeptAsNone() {
    // The Swift initializer drops an empty scope; in Rust the account keeps `non_empty()` of it.
    let account =
        PaymentMethod { name: "Points".into(), points_scope: PointsScope::default().non_empty(), ..Default::default() };
    assert_eq!(account.points_scope, None);
    assert_eq!(PointsScope::default().non_empty(), None);
    assert_eq!(at_place(shop()).unwrap().non_empty(), at_place(shop()));
}

#[test]
fn theWalkUpTheTreeIsBounded() {
    let f = CashbackFixture::new();
    let (a, b) = (id(90), id(91));
    let loop_tree = CategoryTree::new(&[
        category(a, Some(b), CategoryKind::Expense, "A", None, None),
        category(b, Some(a), CategoryKind::Expense, "B", None, None),
    ]);
    assert!(PointsScopeRules::is_within(Some(a), b, &loop_tree));
    assert!(!PointsScopeRules::is_within(Some(a), f.cafes, &loop_tree));
    let missing = id(92);
    assert!(PointsScopeRules::is_within(Some(missing), missing, &f.tree));
    assert!(!PointsScopeRules::covers(on_category(missing).as_ref(), Some(f.cafes), None, &f.tree));
}
