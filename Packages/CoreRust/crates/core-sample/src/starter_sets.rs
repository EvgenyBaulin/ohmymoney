//! Port of CoreSample/StarterSets.swift.

use std::collections::BTreeSet;

use core_kit::model::{Budget, BudgetScope, Category, CategoryKind, OverviewTile, OverviewTiles, Quality};
use core_kit::{AmountE4, MonthKey, Uuid};

use crate::sample_catalog::{CategorySeed, SampleCatalog};
use crate::starter_category_names::StarterCategoryNames;

core_kit::string_enum! {
    /// A way of living the starter set is chosen by; several can be chosen at once.
    pub enum Lifestyle {
        Student = "student",
        Working = "working",
        Freelance = "freelance",
        Family = "family",
        Alone = "alone",
        Partner = "partner",
        Kids = "kids",
    }
}

/// What the owner told the starter set: the ways of living and the questions after them. The
/// currency and the bank are asked by the account questionnaire of the first launch, which the set
/// does not repeat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct StarterChoice {
    pub lifestyles: BTreeSet<Lifestyle>,
    pub has_loans: bool,
    pub has_subscriptions: bool,
    pub tracks_cashback: bool,
    pub wants_a_cushion: bool,
}

/// An example monthly limit of a set, on a category named by its English seed name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StarterLimitSeed {
    pub category_english: &'static str,
    pub parent_english: Option<&'static str>,
    pub rubles: i64,
}

impl StarterLimitSeed {
    const fn new(category_english: &'static str, rubles: i64) -> Self {
        StarterLimitSeed { category_english, parent_english: None, rubles }
    }

    const fn under(category_english: &'static str, parent: &'static str, rubles: i64) -> Self {
        StarterLimitSeed { category_english, parent_english: Some(parent), rubles }
    }
}

/// What applying a set would add — and nothing else: a set never removes, renames or changes what
/// is there. The app shows this list before it writes, and writes it as one step of ⌘Z.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct StarterAdditions {
    /// New categories, parents before their children.
    pub categories: Vec<Category>,
    /// Example limits on categories that have none.
    pub budgets: Vec<Budget>,
    /// Tiles of Overview to show after the ones chosen, as long as there is room.
    pub tiles: Vec<OverviewTile>,
}

impl StarterAdditions {
    pub fn is_empty(&self) -> bool {
        self.categories.is_empty() && self.budgets.is_empty() && self.tiles.is_empty()
    }
}

use CategoryKind::{Expense as E, Income as I};

/// The categories a new database gets on top of the catalog the samples are made of: «Зарплата»
/// under «Заработок» and «Налоги и сборы» with three taxes. The samples keep the catalog as it
/// was — their digests hold it.
const NEW_DATABASE_SEEDS: &[CategorySeed] = &[
    CategorySeed::child("Salary", "Зарплата", "Work", I),
    CategorySeed::root("Taxes & fees", "Налоги и сборы", E),
    CategorySeed::child("Vehicle tax", "Транспортный налог", "Taxes & fees", E),
    CategorySeed::child("Property tax", "Имущественный налог", "Taxes & fees", E),
    CategorySeed::child("Income tax", "НДФЛ", "Taxes & fees", E),
];

/// The starter sets as data: the categories, the example limits and the tiles each way of living
/// brings, and the categories every new database has since 1.4.
pub struct StarterSets;

impl StarterSets {
    pub fn new_database_seeds() -> Vec<CategorySeed> {
        NEW_DATABASE_SEEDS.to_vec()
    }

    /// Every seed of a new database: the catalog with `new_database_seeds` put in their places —
    /// «Зарплата» first under «Заработок», «Налоги и сборы» before «Прочее».
    pub fn starter_seeds() -> Vec<CategorySeed> {
        let mut seeds = SampleCatalog::category_seeds();
        let salary = NEW_DATABASE_SEEDS[0].clone();
        if let Some(work) = seeds.iter().position(|s| s.kind == I && s.english == "Work") {
            seeds.insert(work + 1, salary);
        }
        let other = seeds
            .iter()
            .position(|s| s.kind == E && s.english == "Other" && s.parent_english.is_none())
            .unwrap_or(seeds.len());
        let taxes: Vec<CategorySeed> = NEW_DATABASE_SEEDS[1..].to_vec();
        seeds.splice(other..other, taxes);
        seeds
    }

    /// The categories of each way of living.
    pub fn categories(lifestyle: Lifestyle) -> Vec<CategorySeed> {
        match lifestyle {
            Lifestyle::Student => vec![
                CategorySeed::child("Textbooks", "Учебники", "Education", E),
                CategorySeed::child("Dormitory", "Общежитие", "Home", E),
                CategorySeed::child("Stipend", "Стипендия", "Work", I),
            ],
            Lifestyle::Working => vec![
                CategorySeed::child("Lunches", "Обеды", "Food out", E),
                CategorySeed::child("Bonus", "Премия", "Work", I),
            ],
            Lifestyle::Freelance => vec![
                CategorySeed::child("Self-employed tax", "Налог самозанятого", "Taxes & fees", E),
                CategorySeed::child("Work tools", "Инструменты для работы", "Electronics", E),
                CategorySeed::child("Clients", "Заказчики", "Work", I),
            ],
            Lifestyle::Family => vec![CategorySeed::child("Family help", "Помощь родным", "Gifts", E)],
            Lifestyle::Alone => vec![],
            Lifestyle::Partner => vec![CategorySeed::child("Dates", "Свидания", "Entertainment", E)],
            Lifestyle::Kids => vec![
                CategorySeed::root("Kids", "Дети", E),
                CategorySeed::child("Kindergarten and school", "Сад и школа", "Kids", E),
                CategorySeed::child("Kids' clothes", "Детская одежда", "Kids", E),
                CategorySeed::child("Toys", "Игрушки", "Kids", E),
                CategorySeed::child("Activities", "Кружки", "Kids", E),
                CategorySeed::root("Child benefit", "Детские пособия", I),
            ],
        }
    }

    /// The example limits of each way of living, in rubles a month.
    pub fn limits(lifestyle: Lifestyle) -> Vec<StarterLimitSeed> {
        match lifestyle {
            Lifestyle::Student => {
                vec![StarterLimitSeed::new("Food out", 6_000), StarterLimitSeed::new("Entertainment", 3_000)]
            }
            Lifestyle::Working => {
                vec![StarterLimitSeed::new("Food out", 12_000), StarterLimitSeed::under("Taxi", "Transport", 5_000)]
            }
            Lifestyle::Freelance => vec![StarterLimitSeed::new("Electronics", 10_000)],
            Lifestyle::Family => vec![StarterLimitSeed::new("Groceries", 40_000)],
            Lifestyle::Alone => vec![StarterLimitSeed::new("Groceries", 20_000)],
            Lifestyle::Partner => {
                vec![StarterLimitSeed::new("Groceries", 30_000), StarterLimitSeed::new("Entertainment", 8_000)]
            }
            Lifestyle::Kids => vec![StarterLimitSeed::new("Kids", 20_000)],
        }
    }

    /// The tiles of Overview the answers ask for.
    pub fn tiles(choice: &StarterChoice) -> Vec<OverviewTile> {
        let mut tiles = Vec::new();
        if choice.has_loans {
            tiles.push(OverviewTile::IOwe);
        }
        if choice.has_subscriptions {
            tiles.push(OverviewTile::Upcoming);
        }
        if choice.wants_a_cushion {
            tiles.push(OverviewTile::FreeMoney);
        }
        if choice.lifestyles.contains(&Lifestyle::Freelance) {
            tiles.push(OverviewTile::IncomeForecast);
        }
        if [Lifestyle::Family, Lifestyle::Partner, Lifestyle::Kids].iter().any(|l| choice.lifestyles.contains(l)) {
            tiles.push(OverviewTile::OwedToMe);
        }
        if choice.lifestyles.contains(&Lifestyle::Student) {
            tiles.push(OverviewTile::Limits);
        }
        tiles
    }

    /// The categories the choice brings, in order and without repeats: the new-database
    /// categories first, then each way of living in the order of `Lifestyle`.
    pub fn category_seeds(choice: &StarterChoice) -> Vec<CategorySeed> {
        let mut seeds = Self::new_database_seeds();
        for lifestyle in Lifestyle::ALL.iter().filter(|l| choice.lifestyles.contains(l)) {
            for seed in Self::categories(*lifestyle) {
                if !seeds.iter().any(|s| {
                    s.kind == seed.kind && s.english == seed.english && s.parent_english == seed.parent_english
                }) {
                    seeds.push(seed);
                }
            }
        }
        seeds
    }

    /// What the choice would add to a database holding `existing` categories (archived ones too),
    /// `budgets` and the Overview `tiles`. A category is there already when one of the same kind
    /// under the same parent has any of its translated names (case and «ё» aside), archived or
    /// not; a missing parent is added too when the set has it, and a category whose parent is
    /// nowhere or in the archive is left out. A limit goes only on a category without one, never
    /// on a category of the app; the first limit of a category wins.
    pub fn additions(
        choice: &StarterChoice,
        language: &str,
        existing: &[Category],
        budgets: &[Budget],
        tiles: &[OverviewTile],
        start_month: MonthKey,
        id_generator: &mut dyn FnMut() -> Uuid,
    ) -> StarterAdditions {
        let mut all: Vec<Category> = existing.to_vec();
        let mut added: Vec<Category> = Vec::new();
        let seeds = Self::category_seeds(choice);
        let catalog: Vec<CategorySeed> =
            SampleCatalog::category_seeds().into_iter().chain(seeds.iter().cloned()).collect();

        let names = |english: &str, kind: CategoryKind| -> BTreeSet<String> {
            let mut result = BTreeSet::from([StarterCategoryNames::search_key(english)]);
            for seed in catalog.iter().filter(|s| s.kind == kind && s.english == english) {
                result.extend(seed.names().iter().map(|n| StarterCategoryNames::search_key(n)));
            }
            result
        };
        let find = |all: &[Category], english: &str, parent: Option<Uuid>, kind: CategoryKind| -> Option<Category> {
            let wanted = names(english, kind);
            all.iter()
                .find(|c| {
                    c.kind == kind
                        && c.parent_id == parent
                        && wanted.contains(&StarterCategoryNames::search_key(&c.name))
                })
                .cloned()
        };
        // `Some(None)`: a top-level seed; `None`: its parent is nowhere or in the archive.
        let parent_id = |all: &[Category], seed: &CategorySeed| -> Option<Option<Uuid>> {
            let Some(parent_english) = seed.parent_english else { return Some(None) };
            match find(all, parent_english, None, seed.kind) {
                Some(parent) if !parent.archived => Some(Some(parent.id)),
                _ => None,
            }
        };

        for seed in &seeds {
            let Some(parent) = parent_id(&all, seed) else { continue };
            if find(&all, seed.english, parent, seed.kind).is_some() {
                continue;
            }
            let sort =
                all.iter().filter(|c| c.kind == seed.kind && c.parent_id == parent).map(|c| c.sort).max().unwrap_or(-1)
                    + 1;
            let quality = if seed.kind == I {
                None
            } else if parent.is_none() {
                Some(seed.quality.unwrap_or(Quality::Neutral))
            } else {
                seed.quality
            };
            let mut category = Category {
                id: id_generator(),
                parent_id: parent,
                kind: seed.kind,
                name: seed.translation(language).text,
                sort,
                quality,
                ..Default::default()
            };
            category.set_appearance(seed.appearance());
            all.push(category.clone());
            added.push(category);
        }

        let mut limited: BTreeSet<Uuid> =
            budgets.iter().filter(|b| b.scope == BudgetScope::Category).filter_map(|b| b.category_id).collect();
        let mut new_budgets = Vec::new();
        for lifestyle in Lifestyle::ALL.iter().filter(|l| choice.lifestyles.contains(l)) {
            for limit in Self::limits(*lifestyle) {
                let parent = match limit.parent_english {
                    Some(parent_english) => match find(&all, parent_english, None, E) {
                        Some(found) => Some(found.id),
                        None => continue,
                    },
                    None => None,
                };
                let Some(category) = find(&all, limit.category_english, parent, E) else { continue };
                if category.system_role.is_some() || category.archived || limited.contains(&category.id) {
                    continue;
                }
                limited.insert(category.id);
                new_budgets.push(Budget {
                    id: id_generator(),
                    scope: BudgetScope::Category,
                    category_id: Some(category.id),
                    amount_e4: AmountE4::new(limit.rubles * AmountE4::UNITS_PER_WHOLE),
                    start_month: Some(start_month),
                    ..Default::default()
                });
            }
        }

        let mut room = OverviewTiles::maximum() as i64 - tiles.len() as i64;
        let mut new_tiles: Vec<OverviewTile> = Vec::new();
        for tile in Self::tiles(choice) {
            if tiles.contains(&tile) || new_tiles.contains(&tile) {
                continue;
            }
            if room <= 0 {
                break;
            }
            new_tiles.push(tile);
            room -= 1;
        }
        StarterAdditions { categories: added, budgets: new_budgets, tiles: new_tiles }
    }
}
