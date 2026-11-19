//! Port of CoreSample/StarterAppearance.swift.

use core_kit::model::{Category, CategoryAppearance, CategoryTone};

use crate::sample_catalog::CategorySeed;
use crate::starter_sets::{Lifestyle, StarterSets};
use crate::text_fold::same_ignoring_case;

/// The symbol and colour a starter category is made with. They are keyed by the English seed name
/// and the kind, so every language gets them with the names; only top-level categories have one,
/// a subcategory is drawn like its parent until the owner picks another. A category the table
/// does not name — a system one made later, the owner's own — has none.
pub struct StarterAppearance;

impl StarterAppearance {
    /// Only roots without their own icon are eligible. Names are matched against every starter set
    /// in both languages; a stale translation of a renamed category is never used.
    pub fn suggestions(categories: &[Category]) -> Vec<Category> {
        let seeds: Vec<CategorySeed> = StarterSets::starter_seeds()
            .into_iter()
            .chain(Lifestyle::ALL.iter().flat_map(|l| StarterSets::categories(*l)))
            .collect();
        let roots: Vec<&CategorySeed> =
            seeds.iter().filter(|s| s.parent_english.is_none() && !Self::of(s).is_empty()).collect();
        categories
            .iter()
            .filter_map(|category| {
                if category.parent_id.is_some() || category.icon.is_some() {
                    return None;
                }
                let names: Vec<String> =
                    [Some(category.name.clone()), category.english_name()].into_iter().flatten().collect();
                let seed = roots.iter().find(|seed| {
                    seed.kind == category.kind
                        && names.iter().any(|name| {
                            same_ignoring_case(name, seed.english) || same_ignoring_case(name, seed.russian)
                        })
                })?;
                let mut updated = category.clone();
                updated.set_appearance(Self::of(seed));
                Some(updated)
            })
            .collect()
    }

    pub fn of(seed: &CategorySeed) -> CategoryAppearance {
        if seed.parent_english.is_some() {
            return CategoryAppearance::none();
        }
        let key = format!("{}/{}", seed.kind.raw_value(), seed.english);
        match TABLE.iter().find(|(name, _, _)| *name == key) {
            Some((_, icon, tone)) => {
                CategoryAppearance { icon: Some(icon.to_string()), color: Some(tone.key().to_string()) }
            }
            None => CategoryAppearance::none(),
        }
    }
}

use CategoryTone::{Accent, Neutral, Tone1, Tone2, Tone3, Tone4, Tone5};

const TABLE: &[(&str, &str, CategoryTone)] = &[
    ("expense/Groceries", "cart", Tone1),
    ("expense/Food out", "fork.knife", Tone2),
    ("expense/Transport", "bus", Tone3),
    ("expense/Car", "car", Tone4),
    ("expense/Home", "house", Tone5),
    ("expense/Subscriptions & services", "cloud", Accent),
    ("expense/Health", "cross.case", Tone2),
    ("expense/Beauty", "scissors", Tone5),
    ("expense/Clothing", "tshirt", Tone3),
    ("expense/Electronics", "laptopcomputer", Tone4),
    ("expense/Entertainment", "film", Tone5),
    ("expense/Gifts", "gift", Tone2),
    ("expense/Travel", "airplane", Tone1),
    ("expense/Education", "graduationcap", Tone3),
    ("expense/Other", "ellipsis.circle", Neutral),
    ("expense/Goals", "target", Tone4),
    ("expense/Loans", "building.columns", Neutral),
    ("expense/Unknown", "ellipsis.circle", Neutral),
    ("expense/Taxes & fees", "percent", Neutral),
    ("expense/Kids", "figure.2.and.child.holdinghands", Tone2),
    ("income/Work", "briefcase", Tone1),
    ("income/Family", "heart", Tone5),
    ("income/Passive", "banknote", Tone4),
    ("income/Gifts", "gift", Tone2),
    ("income/Sales", "creditcard", Tone3),
    ("income/Other", "ellipsis.circle", Neutral),
    ("income/Surcharges", "percent", Neutral),
    ("income/Unknown", "ellipsis.circle", Neutral),
    ("income/Child benefit", "figure.2.and.child.holdinghands", Tone2),
];
