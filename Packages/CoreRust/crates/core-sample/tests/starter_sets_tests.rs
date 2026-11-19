//! Port of CoreSampleTests/StarterSetsTests.swift: starter sets only add, and a new database has
//! «Зарплата» and «Налоги и сборы».
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::kit::name_key::NameKey;
use core_kit::model::{Budget, BudgetScope, Category, CategoryKind, OverviewTile, OverviewTiles, Quality};
use core_kit::{AmountE4, MonthKey, Uuid};
use core_sample::{Lifestyle, SampleCatalog, StarterChoice, StarterSets};

fn month() -> MonthKey {
    MonthKey::new(2026, 10)
}

fn new_id() -> Uuid {
    Uuid::new_v4()
}

fn catalog(language: &str) -> Vec<Category> {
    SampleCatalog::make_categories(language, &SampleCatalog::category_seeds(), &mut new_id)
}

fn lifestyles(list: &[Lifestyle]) -> StarterChoice {
    StarterChoice { lifestyles: list.iter().copied().collect(), ..Default::default() }
}

#[test]
fn aNewDatabaseHasSalaryUnderWorkAndTaxes() {
    let tree = SampleCatalog::make_categories("ru", &StarterSets::starter_seeds(), &mut new_id);
    let work = tree.iter().find(|c| c.kind == CategoryKind::Income && c.name == "Заработок" && c.parent_id.is_none());
    let salary = tree.iter().find(|c| c.name == "Зарплата");
    assert!(
        work.is_some() && salary.and_then(|s| s.parent_id) == work.map(|w| w.id) && salary.map(|s| s.sort) == Some(0)
    );
    let taxes = tree.iter().find(|c| c.kind == CategoryKind::Expense && c.name == "Налоги и сборы").expect("taxes");
    assert!(taxes.parent_id.is_none() && taxes.quality == Some(Quality::Neutral));
    let under: BTreeSet<&str> =
        tree.iter().filter(|c| c.parent_id == Some(taxes.id)).map(|c| c.name.as_str()).collect();
    assert_eq!(under, BTreeSet::from(["Транспортный налог", "Имущественный налог", "НДФЛ"]));
}

/// The samples keep the catalog they had: their digests hold every id.
#[test]
fn theSamplesKeepTheirCatalog() {
    assert!(!SampleCatalog::category_seeds().iter().any(|s| s.english == "Salary"));
    assert_eq!(StarterSets::starter_seeds().len(), SampleCatalog::category_seeds().len() + 5);
}

#[test]
fn onAnOldDatabaseASetAddsOnlyWhatIsMissing() {
    let old = catalog("ru");
    let plan = StarterSets::additions(
        &lifestyles(&[Lifestyle::Kids, Lifestyle::Working]),
        "ru",
        &old,
        &[],
        &OverviewTiles::STANDARD,
        month(),
        &mut new_id,
    );
    let names: Vec<&str> = plan.categories.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"Зарплата") && names.contains(&"Налоги и сборы") && names.contains(&"Дети"));
    assert!(names.contains(&"Обеды") && names.contains(&"Премия"));
    // Nothing that is there comes again.
    assert!(!names.contains(&"Продукты") && !names.contains(&"Заработок"));
    // Children hang under parents that exist or come in the same plan.
    let ids: BTreeSet<Uuid> = old.iter().chain(plan.categories.iter()).map(|c| c.id).collect();
    assert!(plan.categories.iter().all(|c| c.parent_id.is_none_or(|p| ids.contains(&p))));
    let kids = plan.categories.iter().find(|c| c.name == "Дети").map(|c| c.id);
    assert_eq!(plan.categories.iter().filter(|c| c.parent_id == kids).count(), 4);
    // The limits go on categories, the kids' one on the category the plan adds.
    assert!(plan.budgets.iter().any(|b| b.category_id == kids && b.amount_e4 == AmountE4::new(200_000_000)));
}

#[test]
fn applyingTwiceAddsNothingTheSecondTime() {
    let old = catalog("ru");
    let choice = StarterChoice {
        lifestyles: Lifestyle::ALL.iter().copied().collect(),
        has_loans: true,
        has_subscriptions: true,
        tracks_cashback: true,
        wants_a_cushion: true,
    };
    let first = StarterSets::additions(&choice, "ru", &old, &[], &[OverviewTile::MonthToDate], month(), &mut new_id);
    assert!(!first.is_empty());
    let all: Vec<Category> = old.iter().chain(first.categories.iter()).cloned().collect();
    let tiles: Vec<OverviewTile> = [OverviewTile::MonthToDate].into_iter().chain(first.tiles.iter().copied()).collect();
    let second = StarterSets::additions(&choice, "ru", &all, &first.budgets, &tiles, month(), &mut new_id);
    assert!(second.is_empty());
}

/// A name in the other language, another case or with «ё» is the same category.
#[test]
fn aCategoryOfTheSameNameIsNotDoubled() {
    let mut old = catalog("en");
    old.push(Category {
        kind: CategoryKind::Expense,
        name: "налоги и сборы".into(),
        archived: true,
        ..Default::default()
    });
    let plan = StarterSets::additions(&StarterChoice::default(), "ru", &old, &[], &[], month(), &mut new_id);
    assert!(!plan.categories.iter().any(|c| NameKey::fold(&c.name) == "налоги и сборы"));
    assert!(
        !plan.categories.iter().any(|c| c.name == "Транспортный налог"),
        "nothing is added under a category in the archive"
    );
}

#[test]
fn noLimitOnACategoryThatHasOneOrOnTheAppsOwn() {
    let old = catalog("en");
    let groceries = old.iter().find(|c| c.name == "Groceries").expect("groceries");
    let budget = Budget {
        scope: BudgetScope::Category,
        category_id: Some(groceries.id),
        amount_e4: AmountE4::new(1),
        ..Default::default()
    };
    let plan = StarterSets::additions(
        &lifestyles(&[Lifestyle::Family, Lifestyle::Alone, Lifestyle::Partner]),
        "en",
        &old,
        &[budget],
        &[],
        month(),
        &mut new_id,
    );
    assert!(!plan.budgets.iter().any(|b| b.category_id == Some(groceries.id)));
    let system: BTreeSet<Uuid> = old.iter().filter(|c| c.system_role.is_some()).map(|c| c.id).collect();
    assert!(!plan.budgets.iter().any(|b| b.category_id.is_some_and(|id| system.contains(&id))));
}

#[test]
fn tilesAreAddedOnlyWhenNotShownYet() {
    let loans = StarterChoice { has_loans: true, ..Default::default() };
    let full = OverviewTile::ALL.to_vec();
    let plan = StarterSets::additions(&loans, "en", &[], &[], &full, month(), &mut new_id);
    assert!(plan.tiles.is_empty());
    let all_but_the_loan: Vec<_> = OverviewTile::ALL.iter().copied().filter(|t| *t != OverviewTile::IOwe).collect();
    let one = StarterSets::additions(&loans, "en", &[], &[], &all_but_the_loan, month(), &mut new_id);
    assert_eq!(one.tiles, vec![OverviewTile::IOwe], "there is no limit: a hidden tile is always shown again");
    let roomy = StarterSets::additions(&loans, "en", &[], &[], &[OverviewTile::MonthToDate], month(), &mut new_id);
    assert_eq!(roomy.tiles, vec![OverviewTile::IOwe]);
}

#[test]
fn everySetHasBothLanguages() {
    for lifestyle in Lifestyle::ALL {
        for seed in StarterSets::categories(*lifestyle) {
            assert!(!seed.english.is_empty() && !seed.russian.is_empty());
        }
    }
}
