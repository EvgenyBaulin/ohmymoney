//! Port of CoreSample/SampleCatalog.swift.

use std::collections::{BTreeSet, HashMap};

use core_kit::Uuid;
use core_kit::kit::starter_language::{StarterLanguage, StarterTranslation};
use core_kit::model::{Category, CategoryAppearance, CategoryKind, Quality, SystemRole};

use crate::starter_appearance::StarterAppearance;
use crate::starter_category_names::StarterCategoryNames;

/// Declarative seed for one starter category: its names in the supported languages, its optional
/// parent (by English name, within the same `kind`), and the defaults the app assigns on first
/// launch.
///
/// `quality` is the override for this entry. Top-level categories that leave it `None` fall back
/// to `neutral` when the tree is built; subcategories that leave it `None` stay `None` so they
/// inherit their parent's quality.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CategorySeed {
    pub english: &'static str,
    pub russian: &'static str,
    pub parent_english: Option<&'static str>,
    pub kind: CategoryKind,
    pub system_role: Option<SystemRole>,
    pub quality: Option<Quality>,
}

impl CategorySeed {
    /// A top-level seed of `kind`.
    pub const fn root(english: &'static str, russian: &'static str, kind: CategoryKind) -> Self {
        CategorySeed { english, russian, parent_english: None, kind, system_role: None, quality: None }
    }

    /// A seed under `parent`.
    pub const fn child(english: &'static str, russian: &'static str, parent: &'static str, kind: CategoryKind) -> Self {
        CategorySeed { english, russian, parent_english: Some(parent), kind, system_role: None, quality: None }
    }

    pub const fn with_quality(mut self, quality: Quality) -> Self {
        self.quality = Some(quality);
        self
    }

    pub const fn with_role(mut self, role: SystemRole) -> Self {
        self.system_role = Some(role);
        self
    }

    /// The symbol and colour the category is made with (`StarterAppearance`); none for a
    /// subcategory and for a seed the table does not name.
    pub fn appearance(&self) -> CategoryAppearance {
        StarterAppearance::of(self)
    }

    pub fn translation(&self, language: &str) -> StarterTranslation {
        let language = StarterLanguage::from_identifier(language);
        let text = match language {
            StarterLanguage::Ru => self.russian,
            StarterLanguage::En => self.english,
            other => StarterCategoryNames::name(self.english, other).unwrap_or(self.english),
        };
        StarterTranslation::new(text, language.translation_verification())
    }

    /// All known names identify the same seed when applying a set after a language change.
    pub fn names(&self) -> BTreeSet<String> {
        StarterLanguage::ALL.iter().map(|language| self.translation(language.raw_value()).text).collect()
    }
}

/// Starter category tree, shared by first-run seeding, the sample data generator and
/// screenshots: one declarative list feeds all three, so they can never drift apart.
pub struct SampleCatalog;

impl SampleCatalog {
    /// One row per category, expenses first then income, every top-level category immediately
    /// followed by its subcategories — the order `make_categories` also uses to number `sort`.
    pub fn category_seeds() -> Vec<CategorySeed> {
        EXPENSE_SEEDS.iter().chain(INCOME_SEEDS.iter()).cloned().collect()
    }

    /// Builds the starter category tree in the language chosen on the first launch, with `id`,
    /// `parentId` and per-parent `sort` filled in; the ids come from `id_generator`, one a seed in
    /// order (a seeded generator keeps the synthetic set reproducible).
    pub fn make_categories(
        language: &str,
        seeds: &[CategorySeed],
        id_generator: &mut dyn FnMut() -> Uuid,
    ) -> Vec<Category> {
        let mut ids_by_key: HashMap<(CategoryKind, &str), Uuid> = HashMap::new();
        let mut next_sort_by_parent: HashMap<(CategoryKind, Option<&str>), i64> = HashMap::new();
        let mut categories = Vec::with_capacity(seeds.len());
        for seed in seeds {
            let id = id_generator();
            ids_by_key.insert((seed.kind, seed.english), id);
            let parent_id = seed.parent_english.and_then(|parent| ids_by_key.get(&(seed.kind, parent)).copied());
            let sort = next_sort_by_parent.entry((seed.kind, seed.parent_english)).or_insert(0);
            let this_sort = *sort;
            *sort += 1;
            let quality = if seed.kind == CategoryKind::Income {
                // Income never carries a quality.
                None
            } else if let Some(explicit) = seed.quality {
                Some(explicit)
            } else if seed.parent_english.is_none() {
                // Every top-level expense category has an explicit quality; unlisted ones default
                // to `neutral`.
                Some(Quality::Neutral)
            } else {
                // Subcategories with no override inherit the parent's quality.
                None
            };
            let mut category = Category {
                id,
                parent_id,
                kind: seed.kind,
                name: seed.translation(language).text,
                sort: this_sort,
                quality,
                system_role: seed.system_role,
                ..Default::default()
            };
            category.set_appearance(seed.appearance());
            categories.push(category);
        }
        categories
    }
}

use CategoryKind::{Expense as E, Income as I};

const EXPENSE_SEEDS: &[CategorySeed] = &[
    CategorySeed::root("Groceries", "Продукты", E),
    CategorySeed::root("Food out", "Еда вне дома", E),
    CategorySeed::child("Coffee shops", "Кофейни", "Food out", E),
    CategorySeed::child("Fast food", "Фастфуд", "Food out", E),
    CategorySeed::child("Restaurants", "Рестораны", "Food out", E),
    CategorySeed::child("Food delivery", "Доставка еды", "Food out", E),
    CategorySeed::root("Transport", "Транспорт", E),
    CategorySeed::child("Taxi", "Такси", "Transport", E),
    CategorySeed::child("Public transport", "Общественный транспорт", "Transport", E),
    CategorySeed::child("Carsharing", "Каршеринг", "Transport", E),
    CategorySeed::child("Scooters", "Самокаты", "Transport", E),
    CategorySeed::root("Car", "Машина", E),
    CategorySeed::child("Fuel", "Топливо", "Car", E),
    CategorySeed::child("Parking", "Парковка", "Car", E),
    CategorySeed::child("Car wash", "Мойка", "Car", E),
    CategorySeed::child("Toll roads", "Платные дороги", "Car", E),
    CategorySeed::child("Fines", "Штрафы", "Car", E).with_quality(Quality::Bad),
    CategorySeed::child("Maintenance", "Обслуживание", "Car", E),
    CategorySeed::child("Insurance", "Страховка", "Car", E),
    CategorySeed::child("Tires", "Шины", "Car", E),
    CategorySeed::child("Accessories", "Аксессуары", "Car", E),
    CategorySeed::child("Consumables", "Расходники", "Car", E),
    CategorySeed::root("Home", "Дом", E),
    CategorySeed::child("Rent", "Аренда", "Home", E),
    CategorySeed::child("Utilities", "Коммунальные услуги", "Home", E),
    CategorySeed::child("Household", "Товары для дома", "Home", E),
    CategorySeed::child("Repairs", "Ремонт", "Home", E),
    CategorySeed::root("Subscriptions & services", "Подписки и сервисы", E),
    CategorySeed::child("Mobile", "Мобильная связь", "Subscriptions & services", E),
    CategorySeed::child("Home internet", "Домашний интернет", "Subscriptions & services", E),
    CategorySeed::child("Cloud", "Облако", "Subscriptions & services", E),
    CategorySeed::child("AI services", "ИИ-сервисы", "Subscriptions & services", E),
    CategorySeed::child("Banking", "Банковские подписки", "Subscriptions & services", E),
    CategorySeed::child("Hosting", "Серверы и хостинг", "Subscriptions & services", E),
    CategorySeed::child("Messengers", "Мессенджеры", "Subscriptions & services", E),
    CategorySeed::root("Health", "Здоровье", E).with_quality(Quality::Good),
    CategorySeed::child("Pharmacy", "Аптека", "Health", E),
    CategorySeed::child("Doctors", "Врачи", "Health", E),
    CategorySeed::child("Sport", "Спорт", "Health", E),
    CategorySeed::root("Beauty", "Красота", E),
    CategorySeed::root("Clothing", "Одежда и аксессуары", E),
    CategorySeed::root("Electronics", "Электроника", E),
    CategorySeed::root("Entertainment", "Развлечения", E),
    CategorySeed::child("Bars", "Бары", "Entertainment", E),
    CategorySeed::child("Clubs", "Клубы", "Entertainment", E),
    CategorySeed::child("Cinema", "Кино", "Entertainment", E),
    CategorySeed::child("Games", "Игры", "Entertainment", E),
    CategorySeed::root("Gifts", "Подарки", E),
    CategorySeed::root("Travel", "Путешествия", E),
    CategorySeed::root("Education", "Образование", E).with_quality(Quality::Good),
    CategorySeed::root("Other", "Прочее", E),
    CategorySeed::child("Fees", "Комиссии", "Other", E).with_quality(Quality::Bad),
    CategorySeed::root("Goals", "Цели", E).with_role(SystemRole::Goals).with_quality(Quality::Good),
    CategorySeed::root("Loans", "Кредиты", E).with_role(SystemRole::Loans),
    CategorySeed::root("Unknown", "Не помню", E).with_role(SystemRole::Unknown),
];

const INCOME_SEEDS: &[CategorySeed] = &[
    CategorySeed::root("Work", "Заработок", I),
    CategorySeed::child("Projects", "Проекты", "Work", I),
    CategorySeed::child("Teaching & tutoring", "Преподавание и репетиторство", "Work", I),
    CategorySeed::child("Side jobs", "Подработка", "Work", I),
    CategorySeed::root("Family", "Семья", I),
    CategorySeed::root("Passive", "Пассивный доход", I),
    CategorySeed::child("Cashback", "Кэшбэк", "Passive", I),
    CategorySeed::child("Interest", "Проценты по вкладам и счетам", "Passive", I),
    CategorySeed::root("Gifts", "Подарки", I),
    CategorySeed::root("Sales", "Продажа вещей", I),
    CategorySeed::root("Other", "Прочее", I),
    CategorySeed::root("Surcharges", "Доплаты", I).with_role(SystemRole::Surcharges),
    CategorySeed::root("Unknown", "Не помню", I).with_role(SystemRole::Unknown),
];
