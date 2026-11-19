//! Port of CoreAccountingTests/CategoryTreeTests.swift: reading the category list.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::dice::MoneyDice;
use common::*;
use core_accounting::category_tree::CategoryTree;
use core_kit::Uuid;
use core_kit::model::{Category, CategoryKind, CategoryTone, Quality, SystemRole};

#[test]
fn systemCategoriesTakeNoLimit() {
    let c = StartingCategories::new();
    assert!(!c.tree.accepts_limit(Some(c.goals)));
    assert!(!c.tree.accepts_limit(Some(c.loans)));
    assert!(!c.tree.accepts_limit(Some(c.unknown)));
    assert!(!c.tree.accepts_limit(Some(c.surcharges)));
    assert_eq!(c.tree.get(c.goals).map(|g| g.accepts_limit()), Some(false));
}

#[test]
fn theSubcategoriesOfASystemCategoryTakeNoLimitEither() {
    let c = StartingCategories::new();
    assert!(!c.tree.accepts_limit(Some(c.goals_trip)));
    assert!(!c.tree.accepts_limit(Some(c.loans_car)));
}

#[test]
fn ordinaryCategoriesTakeLimits() {
    let c = StartingCategories::new();
    assert!(c.tree.accepts_limit(Some(c.groceries)));
    assert!(c.tree.accepts_limit(Some(c.fuel)));
    assert!(!c.tree.accepts_limit(None));
    assert!(!c.tree.accepts_limit(Some(id(999))));
}

#[test]
fn aSystemRoleReachesTheSubcategories() {
    let c = StartingCategories::new();
    assert_eq!(c.tree.system_role(Some(c.goals_trip)), Some(SystemRole::Goals));
    assert_eq!(c.tree.system_role(Some(c.loans_car)), Some(SystemRole::Loans));
    assert_eq!(c.tree.system_role(Some(c.fuel)), None);
    assert!(c.tree.is_goal_category(Some(c.goals_trip)));
    assert!(c.tree.is_loan_category(Some(c.loans_car)));
    assert!(!c.tree.is_goal_category(Some(c.groceries)));
}

#[test]
fn rootAndParentWalkOneLevelUp() {
    let c = StartingCategories::new();
    assert_eq!(c.tree.root(Some(c.fuel)).map(|x| x.id), Some(c.car));
    assert_eq!(c.tree.root(Some(c.car)).map(|x| x.id), Some(c.car));
    assert_eq!(c.tree.parent(Some(c.fuel)).map(|x| x.id), Some(c.car));
    assert!(c.tree.parent(Some(c.car)).is_none());
    assert_eq!(
        c.tree.children(c.car).iter().map(|x| x.name.clone()).collect::<Vec<_>>(),
        vec!["Fines".to_string(), "Fuel".to_string()]
    );
}

#[test]
fn qualityIsInheritedOnlyWhenTheSubcategoryHasNone() {
    let c = StartingCategories::new();
    assert_eq!(c.tree.effective_quality(Some(c.fuel)), Some(Quality::Neutral));
    assert_eq!(c.tree.effective_quality(Some(c.fines)), Some(Quality::Bad));
    assert!(c.tree.inherits_quality(Some(c.fuel)));
    assert!(!c.tree.inherits_quality(Some(c.fines)));
    assert!(!c.tree.inherits_quality(Some(c.car)));
    assert_eq!(c.tree.effective_quality(Some(id(999))), None);
}

#[test]
fn theSystemCategoriesCanBeFoundByRole() {
    let c = StartingCategories::new();
    assert_eq!(c.tree.system_category(SystemRole::Goals, None).map(|x| x.id), Some(c.goals));
    assert_eq!(c.tree.system_category(SystemRole::Surcharges, None).map(|x| x.id), Some(c.surcharges));
    assert!(CategoryTree::new(&[]).system_category(SystemRole::Goals, None).is_none());
    assert!(CategoryTree::new(&[]).is_empty());
    assert_eq!(c.tree.count(), 17);
}

fn filler(count: u64) -> Vec<Category> {
    (0..count)
        .map(|n| Category {
            id: id(400 + n),
            kind: CategoryKind::Expense,
            name: format!("Filler {n}"),
            ..Default::default()
        })
        .collect()
}

/// «Не помню» есть и у расходов, и у доходов: схема держит одну роль на вид, а не одну на всё.
/// Корень ищется по роли и виду; без вида и на испорченных данных, где у двух корней одна роль,
/// ответ всё равно один — он не зависит от того, как лёг словарь.
#[test]
fn aSystemRoleIsFoundByItsKindAndNeverByHashOrder() {
    let (expense_unknown, income_unknown) = (id(301), id(302));
    let rows = vec![
        Category {
            id: expense_unknown,
            kind: CategoryKind::Expense,
            name: "Unknown".into(),
            sort: 5,
            system_role: Some(SystemRole::Unknown),
            ..Default::default()
        },
        Category {
            id: income_unknown,
            kind: CategoryKind::Income,
            name: "Unknown".into(),
            sort: 1,
            system_role: Some(SystemRole::Unknown),
            ..Default::default()
        },
    ];
    let mut dice = MoneyDice::new(7);
    // Other rows change the size of the index and with it the order a dictionary walks in.
    for count in 0..50u64 {
        let mut all = dice.shuffled(&rows);
        all.extend(filler(count));
        let tree = CategoryTree::new(&all);
        assert_eq!(
            tree.system_category(SystemRole::Unknown, Some(CategoryKind::Income)).map(|x| x.id),
            Some(income_unknown)
        );
        assert_eq!(
            tree.system_category(SystemRole::Unknown, Some(CategoryKind::Expense)).map(|x| x.id),
            Some(expense_unknown)
        );
        assert_eq!(tree.system_category(SystemRole::Unknown, None).map(|x| x.id), Some(expense_unknown));
        assert_eq!(
            tree.system_category(SystemRole::Unknown, Some(CategoryKind::Income)).map(|x| x.kind),
            Some(CategoryKind::Income)
        );
    }

    let (first, second) = (id(303), id(304));
    let broken = vec![
        Category {
            id: second,
            kind: CategoryKind::Expense,
            name: "Goals".into(),
            system_role: Some(SystemRole::Goals),
            ..Default::default()
        },
        Category {
            id: first,
            kind: CategoryKind::Expense,
            name: "Goals".into(),
            system_role: Some(SystemRole::Goals),
            ..Default::default()
        },
    ];
    let answers: HashSet<Option<Uuid>> = (0..50u64)
        .map(|n| {
            let mut all = dice.shuffled(&broken);
            all.extend(filler(n));
            CategoryTree::new(&all).system_category(SystemRole::Goals, None).map(|x| x.id)
        })
        .collect();
    assert_eq!(answers, HashSet::from([Some(first)]));
}

// MARK: the mark a category is drawn with

struct Marked {
    tree: CategoryTree,
    parent: Uuid,
    child: Uuid,
    bare: Uuid,
}

fn marked() -> Marked {
    let cat = |n: u64, parent: Option<Uuid>, name: &str, icon: Option<&str>, color: Option<&str>| Category {
        id: id(n),
        parent_id: parent,
        kind: CategoryKind::Expense,
        name: name.into(),
        icon: icon.map(String::from),
        color: color.map(String::from),
        ..Default::default()
    };
    let parent = cat(701, None, "Еда", Some("cart"), Some("tone1"));
    let child = cat(702, Some(parent.id), "Кофе", None, None);
    let own = cat(703, Some(parent.id), "Рестораны", Some("fork.knife"), None);
    let bare = cat(704, None, "Прочее", None, None);
    Marked { parent: parent.id, child: child.id, bare: bare.id, tree: CategoryTree::new(&[parent, child, own, bare]) }
}

#[test]
fn aCategoryIsDrawnWithItsOwnSymbolAndTone() {
    let made = marked();
    let drawn = made.tree.appearance(Some(made.parent));
    assert!(drawn.0.as_deref() == Some("cart") && drawn.1 == Some(CategoryTone::Tone1));
}

#[test]
fn aSubcategoryWithoutAMarkFollowsItsParentAndOneWithItsOwnKeepsIt() {
    let made = marked();
    let child = made.tree.appearance(Some(made.child));
    assert!(child.0.as_deref() == Some("cart") && child.1 == Some(CategoryTone::Tone1));
    let own = made.tree.appearance(Some(id(703)));
    assert_eq!(own.0.as_deref(), Some("fork.knife"), "its own symbol wins");
    assert_eq!(own.1, Some(CategoryTone::Tone1), "the colour it left empty follows the parent");
}

#[test]
fn aCategoryWithoutAMarkDrawsNoneSoItsRowKeepsTheMarkOfItsKind() {
    let made = marked();
    let drawn = made.tree.appearance(Some(made.bare));
    assert!(drawn.0.is_none() && drawn.1.is_none());
    assert!(made.tree.appearance(None).0.is_none());
    assert!(made.tree.appearance(Some(id(999))).0.is_none());
}

#[test]
fn aValueTheBuildDoesNotKnowIsNoMarkAndDoesNotFallToTheParent() {
    let parent = Category {
        id: id(711),
        kind: CategoryKind::Expense,
        name: "Еда".into(),
        icon: Some("cart".into()),
        color: Some("tone1".into()),
        ..Default::default()
    };
    let child = Category {
        id: id(712),
        parent_id: Some(parent.id),
        kind: CategoryKind::Expense,
        name: "Из будущего".into(),
        icon: Some("future.symbol".into()),
        color: Some("tone42".into()),
        ..Default::default()
    };
    let drawn = CategoryTree::new(&[parent, child.clone()]).appearance(Some(child.id));
    assert!(drawn.0.is_none() && drawn.1.is_none());
}
