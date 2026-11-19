//! Port of CoreAccountingTests/CategoryEssentialInheritTests.swift: «Необходимая трата», a
//! category's own mark, else its parent's, else no; only an expense category, never one that
//! belongs to the app.
#![allow(non_snake_case)]

use core_accounting::category_tree::CategoryTree;
use core_kit::Uuid;
use core_kit::model::{Category, CategoryKind, SystemRole};

fn cat(parent: Option<&Category>, kind: CategoryKind, name: &str, essential: Option<bool>) -> Category {
    Category { parent_id: parent.map(|p| p.id), kind, name: name.into(), essential, ..Default::default() }
}

#[test]
fn aSubcategoryFollowsItsParentUnlessItSaysOtherwise() {
    let food = cat(None, CategoryKind::Expense, "Продукты", Some(true));
    let cafe = cat(None, CategoryKind::Expense, "Кафе", None);
    let market = cat(Some(&food), CategoryKind::Expense, "Рынок", None);
    let sweets = cat(Some(&food), CategoryKind::Expense, "Сладкое", Some(false));
    let lunch = cat(Some(&cafe), CategoryKind::Expense, "Обеды", Some(true));
    let tree = CategoryTree::new(&[food.clone(), cafe.clone(), market.clone(), sweets.clone(), lunch.clone()]);
    assert!(tree.is_essential(Some(food.id)));
    assert!(tree.is_essential(Some(market.id)));
    assert!(!tree.is_essential(Some(sweets.id)));
    assert!(!tree.is_essential(Some(cafe.id)));
    assert!(tree.is_essential(Some(lunch.id)));
}

#[test]
fn onlySpendingTheOwnerChoseIsEssential() {
    let goals = Category {
        system_role: Some(SystemRole::Goals),
        essential: Some(true),
        ..cat(None, CategoryKind::Expense, "Цели", None)
    };
    let trip = cat(Some(&goals), CategoryKind::Expense, "Отпуск", Some(true));
    let salary = cat(None, CategoryKind::Income, "Зарплата", Some(true));
    let tree = CategoryTree::new(&[goals.clone(), trip.clone(), salary.clone()]);
    assert!(!tree.is_essential(Some(goals.id)));
    assert!(!tree.is_essential(Some(trip.id)));
    assert!(!tree.is_essential(Some(salary.id)));
    assert!(!tree.is_essential(None));
    assert!(!tree.is_essential(Some(Uuid::new_v4())));
}
