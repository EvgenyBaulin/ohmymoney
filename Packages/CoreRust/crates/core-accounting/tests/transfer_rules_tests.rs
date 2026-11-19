//! Port of CoreAccountingTests/TransferRulesTests.swift: transfers between accounts.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::*;
use core_accounting::accounts::archived_money::{ArchivedLeftover, ArchivedMoney};
use core_accounting::operation_link::OperationLink;
use core_accounting::transfer_rules::{FeeCategoryChoice, TransferIssue, TransferRules, TransferSide};
use core_kit::model::{BalanceKey, Category, CategoryKind, PaymentMethod, Quality, TransactionKind, Transfer};
use core_kit::{CurrencyCode, Uuid};

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}
fn rub() -> CurrencyCode {
    CurrencyCode::rub()
}
fn usd() -> CurrencyCode {
    CurrencyCode::usd()
}
fn card() -> PaymentMethod {
    PaymentMethod { id: id(1), name: "Card".into(), currency: Some(rub()), ..Default::default() }
}
fn multi() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "Multi".into(),
        currency: Some(CurrencyCode::eur()),
        other_currencies: vec![usd(), rub(), kzt()],
        ..Default::default()
    }
}
fn archived_multi() -> PaymentMethod {
    PaymentMethod { archived: true, ..multi() }
}
fn transfer(from: (Uuid, CurrencyCode, i64), to: (Uuid, CurrencyCode, i64)) -> Transfer {
    Transfer {
        id: id(70),
        occurred_at: moment("2026-03-02"),
        from_account_id: from.0,
        from_currency: from.1,
        from_amount_e4: money(from.2),
        to_account_id: to.0,
        to_currency: to.1,
        to_amount_e4: money(to.2),
        ..Default::default()
    }
}
fn validate(t: &Transfer, accounts: &[PaymentMethod]) -> Option<TransferIssue> {
    TransferRules::validate(t, accounts, &HashSet::new())
}
fn allowing(t: &Transfer, accounts: &[PaymentMethod], ids: &[Uuid]) -> Option<TransferIssue> {
    TransferRules::validate(t, accounts, &ids.iter().copied().collect())
}

#[test]
fn aTransferBetweenHeldCurrenciesIsFine() {
    let accounts = [card(), multi()];
    assert_eq!(validate(&transfer((id(1), rub(), 1000), (id(2), rub(), 1000)), &accounts), None);
    assert_eq!(validate(&transfer((id(2), rub(), 10_000), (id(2), kzt(), 55_000)), &accounts), None);
}

#[test]
fn whatIsWrongIsSaid() {
    let accounts = [card(), multi()];
    assert_eq!(validate(&transfer((id(1), rub(), 0), (id(2), rub(), 0)), &accounts), Some(TransferIssue::NotPositive));
    assert_eq!(validate(&transfer((id(2), rub(), 10), (id(2), rub(), 10)), &accounts), Some(TransferIssue::SameKey));
    assert_eq!(
        validate(&transfer((id(1), usd(), 10), (id(2), usd(), 10)), &accounts),
        Some(TransferIssue::CurrencyNotHeld(TransferSide::From))
    );
    assert_eq!(
        validate(&transfer((id(2), usd(), 10), (id(1), usd(), 10)), &accounts),
        Some(TransferIssue::CurrencyNotHeld(TransferSide::To))
    );
    assert_eq!(
        validate(&transfer((id(1), rub(), 1000), (id(2), rub(), 990)), &accounts),
        Some(TransferIssue::AmountsDiffer)
    );
    assert_eq!(
        validate(&transfer((id(1), rub(), 10), (id(2), rub(), 10)), &[card(), archived_multi()]),
        Some(TransferIssue::ArchivedAccount)
    );
    assert_eq!(
        validate(&transfer((id(1), rub(), 10), (id(9), rub(), 10)), &[card()]),
        Some(TransferIssue::ArchivedAccount)
    );
}

#[test]
fn anArchivedSideNamedInTheSetIsAllowed() {
    let accounts = [card(), archived_multi()];
    let out = transfer((id(2), rub(), 1000), (id(1), rub(), 1000));
    let back = transfer((id(1), rub(), 1000), (id(2), rub(), 1000));
    assert_eq!(validate(&out, &accounts), Some(TransferIssue::ArchivedAccount));
    assert_eq!(allowing(&out, &accounts, &[id(2)]), None);
    assert_eq!(allowing(&back, &accounts, &[id(2)]), None);
    assert_eq!(allowing(&out, &accounts, &[id(1)]), Some(TransferIssue::ArchivedAccount));
    let both_archived = PaymentMethod { archived: true, ..card() };
    assert_eq!(allowing(&out, &[both_archived, archived_multi()], &[id(2)]), Some(TransferIssue::ArchivedAccount));
    assert_eq!(
        allowing(&transfer((id(9), rub(), 10), (id(1), rub(), 10)), &accounts, &[id(9)]),
        Some(TransferIssue::ArchivedAccount)
    );
    assert_eq!(
        allowing(&transfer((id(2), rub(), 1000), (id(1), rub(), 990)), &accounts, &[id(2)]),
        Some(TransferIssue::AmountsDiffer)
    );
}

#[test]
fn aSettlingTransferMayTouchAnArchivedAccount() {
    let accounts = [card(), archived_multi()];
    for amount in [money(1_000), money(-1_000)] {
        let leftover = ArchivedLeftover::new(BalanceKey::new(id(2), rub()), amount, moment("2026-03-02"));
        let settling = ArchivedMoney::settling_transfer(&leftover, id(1), None, moment("2026-03-05"), None, id(71));
        assert_eq!(validate(&settling, &accounts), Some(TransferIssue::ArchivedAccount));
        assert_eq!(allowing(&settling, &accounts, &[id(2)]), None);
        assert!(settling.from_amount_e4 == money(1_000) && settling.to_amount_e4 == money(1_000));
        assert_eq!(settling.occurred_at, moment("2026-03-05"));
    }
}

#[test]
fn aNewTransferToAnArchivedAccountIsRefused() {
    let accounts = [card(), archived_multi()];
    assert_eq!(
        validate(&transfer((id(1), rub(), 500), (id(2), rub(), 500)), &accounts),
        Some(TransferIssue::ArchivedAccount)
    );
    assert_eq!(
        validate(&transfer((id(2), CurrencyCode::eur(), 5), (id(1), rub(), 500)), &accounts),
        Some(TransferIssue::ArchivedAccount)
    );
}

#[test]
fn theFeeIsAnExpenseFromTheAccountTheMoneyLeft() {
    let c = StartingCategories::new();
    let movement = transfer((id(2), usd(), 100), (id(1), rub(), 9000));
    let draft = TransferRules::fee_draft(&movement, money(2), c.fees, &c.tree);
    assert_eq!(draft.kind, TransactionKind::Expense);
    assert_eq!(draft.payment_method_id, Some(id(2)));
    assert_eq!(draft.currency, usd());
    assert_eq!(draft.amount, money(2));
    assert_eq!(draft.occurred_at, movement.occurred_at);
    assert_eq!(draft.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![Some(c.fees)]);
    assert_eq!(draft.parts.first().and_then(|p| p.quality), Some(Quality::Bad));
    assert_eq!(
        OperationLink::from_external_id(Some(&TransferRules::fee_key(id(70)))),
        Some(OperationLink::TransferFee(id(70)))
    );
    assert!(!OperationLink::TransferFee(id(70)).is_bookkeeping());
}

fn starting_list() -> Vec<Category> {
    let c = StartingCategories::new();
    [
        c.goals,
        c.goals_trip,
        c.loans,
        c.loans_car,
        c.surcharges,
        c.unknown,
        c.groceries,
        c.education,
        c.health,
        c.pharmacy,
        c.car,
        c.fines,
        c.fuel,
        c.other,
        c.fees,
        c.salary,
        c.bonus,
    ]
    .iter()
    .filter_map(|i| c.tree.category(Some(*i)).cloned())
    .collect()
}

fn archiving(ids: &[Uuid], list: Vec<Category>) -> Vec<Category> {
    list.into_iter().map(|c| Category { archived: c.archived || ids.contains(&c.id), ..c }).collect()
}

fn without(list: &[Category], ids: &[Uuid]) -> Vec<Category> {
    list.iter().filter(|c| !ids.contains(&c.id)).cloned().collect()
}

fn plus(list: &[Category], more: &[Category]) -> Vec<Category> {
    list.iter().chain(more).cloned().collect()
}

fn create(parent: Option<Uuid>) -> FeeCategoryChoice {
    FeeCategoryChoice::Create { name_key: "category.fees".into(), parent, quality: Quality::Bad }
}

fn named(category_id: Uuid, parent: Option<Uuid>, kind: CategoryKind, name: &str, archived: bool) -> Category {
    Category { archived, ..category(category_id, parent, kind, name, None, None) }
}

#[test]
fn theRememberedCategoryComesFirstWhileItIsLive() {
    let c = StartingCategories::new();
    let all = starting_list();
    assert_eq!(TransferRules::fee_category(&all, Some(c.car)), FeeCategoryChoice::Existing(c.car));
    let archived = archiving(&[c.car], all.clone());
    assert_eq!(TransferRules::fee_category(&archived, Some(c.car)), FeeCategoryChoice::Existing(c.fees));
    assert_eq!(TransferRules::fee_category(&all, Some(c.loans)), FeeCategoryChoice::Existing(c.fees));
}

#[test]
fn aCategoryCalledFeesUnderOtherIsFound() {
    let c = StartingCategories::new();
    let mut all = starting_list();
    all.push(Category { sort: -1, ..named(id(130), None, CategoryKind::Expense, "Комиссии", false) });
    assert_eq!(TransferRules::fee_category(&all, None), FeeCategoryChoice::Existing(c.fees));
}

#[test]
fn withoutOneItIsMadeUnderOther() {
    let c = StartingCategories::new();
    let all = without(&starting_list(), &[c.fees]);
    assert_eq!(TransferRules::fee_category(&all, None), create(Some(c.other)));
    let bare = without(&all, &[c.other]);
    assert_eq!(TransferRules::fee_category(&bare, None), create(None));
}

#[test]
fn anArchivedStarterFeesCategoryComesBack() {
    let c = StartingCategories::new();
    let all = archiving(&[c.fees], starting_list());
    assert_eq!(TransferRules::fee_category(&all, None), FeeCategoryChoice::Revive(c.fees, None));
    assert_eq!(TransferRules::fee_category(&all, Some(c.fees)), FeeCategoryChoice::Revive(c.fees, None));
}

#[test]
fn aRememberedFeesUnderAnArchivedParentComesBackWithIt() {
    let c = StartingCategories::new();
    let bank = named(id(140), None, CategoryKind::Expense, "Bank", true);
    let bank_fees = named(id(141), Some(bank.id), CategoryKind::Expense, "Комиссии", true);
    let without_starter = without(&starting_list(), &[c.fees]);
    let revive = FeeCategoryChoice::Revive(bank_fees.id, Some(bank.id));
    assert_eq!(
        TransferRules::fee_category(&plus(&without_starter, &[bank.clone(), bank_fees.clone()]), Some(bank_fees.id)),
        revive
    );
    let live_child = Category { archived: false, ..bank_fees.clone() };
    assert_eq!(
        TransferRules::fee_category(&plus(&without_starter, &[bank.clone(), live_child]), Some(bank_fees.id)),
        revive
    );
    assert_eq!(TransferRules::fee_category(&plus(&without_starter, &[bank.clone(), bank_fees.clone()]), None), revive);
    let charges = named(id(142), Some(bank.id), CategoryKind::Expense, "Bank charges", true);
    assert_eq!(
        TransferRules::fee_category(
            &plus(&without_starter, &[bank.clone(), charges.clone(), bank_fees]),
            Some(charges.id)
        ),
        FeeCategoryChoice::Revive(charges.id, Some(bank.id))
    );
}

#[test]
fn anArchivedFeesUnderAnArchivedOtherComesBackWithIt() {
    let c = StartingCategories::new();
    let all = archiving(&[c.other, c.fees], starting_list());
    assert_eq!(TransferRules::fee_category(&all, None), FeeCategoryChoice::Revive(c.fees, Some(c.other)));
    let top = Category { sort: -5, ..named(id(143), None, CategoryKind::Expense, "Комиссии", true) };
    assert_eq!(
        TransferRules::fee_category(&plus(std::slice::from_ref(&top), &all), None),
        FeeCategoryChoice::Revive(c.fees, Some(c.other))
    );
    let bare = without(&all, &[c.other, c.fees]);
    assert_eq!(
        TransferRules::fee_category(&plus(std::slice::from_ref(&top), &bare), None),
        FeeCategoryChoice::Revive(top.id, None)
    );
}

#[test]
fn aLiveFeesCategoryWinsOverAnArchivedOne() {
    let c = StartingCategories::new();
    let all = archiving(&[c.fees], starting_list());
    let live = named(id(144), None, CategoryKind::Expense, "комиссии ", false);
    let both = plus(&all, std::slice::from_ref(&live));
    assert_eq!(TransferRules::fee_category(&both, None), FeeCategoryChoice::Existing(live.id));
    assert_eq!(TransferRules::fee_category(&both, Some(c.fees)), FeeCategoryChoice::Existing(live.id));
}

#[test]
fn aSystemParentIsNeverRevived() {
    let c = StartingCategories::new();
    let under_loans = named(id(145), Some(c.loans), CategoryKind::Expense, "Fees", true);
    let all = plus(&without(&starting_list(), &[c.fees]), std::slice::from_ref(&under_loans));
    assert_eq!(TransferRules::fee_category(&all, None), create(Some(c.other)));
    assert_eq!(TransferRules::fee_category(&all, Some(under_loans.id)), create(Some(c.other)));
    let income = named(id(146), None, CategoryKind::Income, "Fees", true);
    assert_eq!(
        TransferRules::fee_category(
            &plus(&without(&starting_list(), &[c.fees]), std::slice::from_ref(&income)),
            Some(income.id)
        ),
        create(Some(c.other))
    );
}
