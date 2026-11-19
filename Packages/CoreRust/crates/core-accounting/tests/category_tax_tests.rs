//! Port of CoreAccountingTests/CategoryTaxTests.swift: the tax an income owes follows its
//! category.
#![allow(non_snake_case)]

use core_accounting::category_tree::CategoryTree;
use core_kit::Decimal;
use core_kit::model::{Category, CategoryKind, IncomeTax};

fn cat(parent: Option<&Category>, kind: CategoryKind, name: &str, tax: Option<IncomeTax>) -> Category {
    Category { parent_id: parent.map(|p| p.id), kind, name: name.into(), tax, ..Default::default() }
}

fn tax(rate: i64, npd: bool) -> IncomeTax {
    IncomeTax { rate: Decimal::from(rate), npd }
}

#[test]
fn aSubcategoryTakesItsParentsTax() {
    let earnings = cat(None, CategoryKind::Income, "Заработок", None);
    let self_employed = cat(Some(&earnings), CategoryKind::Income, "Самозанятость", Some(tax(4, true)));
    let individuals = cat(Some(&self_employed), CategoryKind::Income, "От физлиц", None);
    let organisations = cat(Some(&self_employed), CategoryKind::Income, "От организаций", Some(tax(6, true)));
    let salary = cat(Some(&earnings), CategoryKind::Income, "Зарплата", None);
    let food = cat(None, CategoryKind::Expense, "Еда", Some(tax(13, false)));
    let tree = CategoryTree::new(&[
        earnings.clone(),
        self_employed.clone(),
        individuals.clone(),
        organisations.clone(),
        salary.clone(),
        food.clone(),
    ]);
    assert_eq!(tree.tax(Some(self_employed.id)), Some(tax(4, true)));
    assert_eq!(tree.tax(Some(individuals.id)), Some(tax(4, true)));
    assert_eq!(tree.tax(Some(organisations.id)), Some(tax(6, true)));
    assert_eq!(tree.tax(Some(salary.id)), None);
    assert_eq!(tree.tax(Some(earnings.id)), None);
    assert_eq!(tree.tax(Some(food.id)), None, "spending owes no tax");
    assert_eq!(tree.tax(None), None);
}

/// «Нет» on a subcategory of a taxed category is a rate of zero: it owes nothing, and so does a
/// category at the top with a rate of zero.
#[test]
fn aRateOfZeroIsNoTax() {
    let freelance = cat(None, CategoryKind::Income, "Фриланс", Some(tax(4, true)));
    let gifts = cat(Some(&freelance), CategoryKind::Income, "Подарки", Some(tax(0, false)));
    let zero = cat(None, CategoryKind::Income, "Прочее", Some(tax(0, false)));
    let tree = CategoryTree::new(&[freelance.clone(), gifts.clone(), zero.clone()]);
    assert_eq!(tree.tax(Some(freelance.id)), Some(tax(4, true)));
    assert_eq!(tree.tax(Some(gifts.id)), None);
    assert_eq!(tree.tax(Some(zero.id)), None);
}
