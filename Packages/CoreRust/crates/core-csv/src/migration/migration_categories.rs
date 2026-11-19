//! Where the categories of another application go: an existing category of the same name or
//! meaning, a new one, or the category for things to sort later.

use std::collections::BTreeMap;

use core_kit::Uuid;
use core_kit::kit::name_key::NameKey;
use core_kit::model::{Category, CategoryKind};

use super::migration_rows::MigrationCategoryKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MigrationCategoryTarget {
    Existing(Uuid),
    Create,
    Unsorted,
}

/// The first guess for every category of the file: what was chosen last time, else the category
/// of the same name (the subcategory's first, under a parent of the same name when two share it),
/// else one of the same meaning, else «sort later».
pub fn suggest(
    keys: &[MigrationCategoryKey],
    categories: &[Category],
    remembered: &BTreeMap<String, Uuid>,
) -> BTreeMap<String, MigrationCategoryTarget> {
    let open: Vec<&Category> = categories.iter().filter(|c| !c.archived && c.system_role.is_none()).collect();
    let mut by_id: BTreeMap<Uuid, &Category> = BTreeMap::new();
    for category in &open {
        by_id.entry(category.id).or_insert(category);
    }
    let mut result = BTreeMap::new();
    for key in keys {
        let id_key = key.id();
        if let Some(id) = remembered.get(&id_key)
            && let Some(category) = by_id.get(id)
            && category.kind == key.kind
        {
            result.insert(id_key, MigrationCategoryTarget::Existing(*id));
            continue;
        }
        let mine: Vec<&&Category> = open.iter().filter(|c| c.kind == key.kind).collect();
        let names: Vec<&str> = [key.child.as_deref(), Some(key.parent.as_str())].into_iter().flatten().collect();
        let mut found: Option<Uuid> = None;
        for name in names {
            if found.is_some() {
                break;
            }
            let folded = NameKey::fold(name);
            let same: Vec<&&&Category> = mine.iter().filter(|c| NameKey::fold(&c.name) == folded).collect();
            let parent_folded = NameKey::fold(&key.parent);
            found = same
                .iter()
                .find(|c| {
                    c.parent_id.and_then(|p| by_id.get(&p)).map(|p| NameKey::fold(&p.name)).as_deref()
                        == Some(parent_folded.as_str())
                })
                .or(same.first())
                .map(|c| c.id);
            if found.is_none()
                && let Some(group) = synonym_group(name)
            {
                found = mine.iter().find(|c| synonym_group(&c.name) == Some(group)).map(|c| c.id);
            }
        }
        result
            .insert(id_key, found.map(MigrationCategoryTarget::Existing).unwrap_or(MigrationCategoryTarget::Unsorted));
    }
    result
}

/// Names that mean one thing, folded.
pub const SYNONYMS: &[&[&str]] = &[
    &[
        "кафе",
        "еда вне дома",
        "рестораны",
        "кафе и рестораны",
        "рестораны и кафе",
        "фастфуд",
        "фаст-фуд",
        "кофе",
        "eating out",
        "restaurants",
        "restaurant",
        "cafe",
        "dining out",
        "cafes",
        "coffee",
    ],
    &["продукты", "супермаркеты", "еда", "groceries", "food", "продукты питания", "supermarket"],
    &["транспорт", "общественный транспорт", "проезд", "метро", "transport", "public transport"],
    &["такси", "taxi"],
    &["авто", "автомобиль", "машина", "бензин", "топливо", "car", "fuel", "gas", "автомобиль и бензин"],
    &["связь", "мобильная связь", "телефон", "интернет", "интернет и связь", "phone", "internet"],
    &["здоровье", "медицина", "аптека", "лекарства", "health", "pharmacy", "medicine"],
    &["развлечения", "досуг", "entertainment", "leisure", "fun"],
    &["одежда", "одежда и обувь", "clothes", "clothing", "apparel"],
    &["дом", "жилье", "квартира", "аренда", "home", "housing", "rent"],
    &["коммунальные", "коммунальные услуги", "жкх", "коммуналка", "квартплата", "utilities"],
    &["подписки", "сервисы", "subscriptions", "services"],
    &["подарки", "gifts", "presents"],
    &["путешествия", "отпуск", "travel", "vacation", "trips"],
    &["образование", "учеба", "курсы", "education", "learning"],
    &["спорт", "фитнес", "sport", "fitness", "gym"],
    &["красота", "уход", "beauty", "personal care"],
    &["дети", "children", "kids"],
    &["животные", "питомцы", "pets"],
    &["зарплата", "заработная плата", "оклад", "salary", "wage", "wages", "payroll"],
    &["подработка", "фриланс", "freelance", "side job"],
    &["проценты", "проценты по вкладам", "interest"],
    &["кэшбэк", "кешбэк", "кэшбек", "cashback"],
];

pub fn synonym_group(name: &str) -> Option<usize> {
    let folded = NameKey::fold(name);
    SYNONYMS.iter().position(|group| group.contains(&folded.as_str()))
}

/// The category of every key of the file, and the categories the move makes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MigrationCategoryPlan {
    pub ids: BTreeMap<String, Uuid>,
    pub made: Vec<Category>,
}

impl MigrationCategoryPlan {
    pub fn resolve(
        keys: &[MigrationCategoryKey],
        targets: &BTreeMap<String, MigrationCategoryTarget>,
        categories: &[Category],
        unsorted: &dyn Fn(CategoryKind) -> Uuid,
    ) -> MigrationCategoryPlan {
        let mut plan = MigrationCategoryPlan::default();
        let mut sort = categories.iter().map(|c| c.sort).max().unwrap_or(0) + 1;
        for key in keys {
            let id_key = key.id();
            match targets.get(&id_key).copied().unwrap_or(MigrationCategoryTarget::Unsorted) {
                MigrationCategoryTarget::Existing(id) => {
                    plan.ids.insert(id_key, id);
                }
                MigrationCategoryTarget::Unsorted => {
                    plan.ids.insert(id_key, unsorted(key.kind));
                }
                MigrationCategoryTarget::Create => {
                    let parent = plan.top_level(categories, &key.parent, key.kind, &mut sort);
                    let Some(child) = &key.child else {
                        plan.ids.insert(id_key, parent);
                        continue;
                    };
                    let folded = NameKey::fold(child);
                    let mine = categories
                        .iter()
                        .chain(plan.made.iter())
                        .find(|c| c.parent_id == Some(parent) && !c.archived && NameKey::fold(&c.name) == folded)
                        .map(|c| c.id);
                    if let Some(mine) = mine {
                        plan.ids.insert(id_key, mine);
                    } else {
                        let made = Category {
                            kind: key.kind,
                            name: child.clone(),
                            sort,
                            parent_id: Some(parent),
                            ..Category::default()
                        };
                        sort += 1;
                        plan.ids.insert(id_key, made.id);
                        plan.made.push(made);
                    }
                }
            }
        }
        plan
    }

    fn top_level(&mut self, categories: &[Category], name: &str, kind: CategoryKind, sort: &mut i64) -> Uuid {
        let folded = NameKey::fold(name);
        if let Some(mine) = categories.iter().chain(self.made.iter()).find(|c| {
            c.parent_id.is_none()
                && c.kind == kind
                && !c.archived
                && c.system_role.is_none()
                && NameKey::fold(&c.name) == folded
        }) {
            return mine.id;
        }
        let made = Category { kind, name: name.to_string(), sort: *sort, ..Category::default() };
        *sort += 1;
        let id = made.id;
        self.made.push(made);
        id
    }
}
