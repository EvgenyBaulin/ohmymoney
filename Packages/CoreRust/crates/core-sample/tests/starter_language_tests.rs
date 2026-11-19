//! Port of CoreSampleTests/StarterLanguageTests.swift: starter data in every language.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::kit::name_key::NameKey;
use core_kit::kit::starter_language::StarterLanguage;
use core_kit::model::{Category, CategoryKind};
use core_kit::{MonthKey, Uuid};
use core_sample::{CategorySeed, Lifestyle, SampleCatalog, StarterCategoryNames, StarterChoice, StarterSets};

fn month() -> MonthKey {
    MonthKey::new(2026, 11)
}

fn every_lifestyle() -> StarterChoice {
    StarterChoice { lifestyles: Lifestyle::ALL.iter().copied().collect(), ..Default::default() }
}

fn new_id() -> Uuid {
    Uuid::new_v4()
}

fn all_seeds() -> Vec<CategorySeed> {
    let mut seeds = StarterSets::starter_seeds();
    for lifestyle in Lifestyle::ALL {
        seeds.extend(StarterSets::categories(*lifestyle));
    }
    seeds
}

#[test]
fn completeNamesAndMetadata() {
    for language in StarterLanguage::ALL.iter().copied() {
        let code = language.raw_value();
        let seeds = all_seeds();
        for seed in &seeds {
            let name = seed.translation(code);
            assert!(!name.text.trim().is_empty(), "{code} {}", seed.english);
            assert_eq!(name.verification, language.translation_verification());
            if language != StarterLanguage::Ru && language != StarterLanguage::En {
                assert_eq!(StarterCategoryNames::name(seed.english, language), Some(name.text.as_str()));
            }
        }
        let tree = SampleCatalog::make_categories(code, &seeds, &mut new_id);
        let keys: Vec<String> = tree
            .iter()
            .map(|c| {
                format!(
                    "{}|{}|{}",
                    c.kind.raw_value(),
                    c.parent_id.map(|p| p.uuid_string()).unwrap_or_else(|| "root".into()),
                    NameKey::fold(&c.name)
                )
            })
            .collect();
        assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len(), "{code}");
        let lifestyles: Vec<_> = Lifestyle::ALL.iter().map(|l| l.translation(code)).collect();
        assert!(lifestyles.iter().all(|l| !l.text.is_empty() && l.verification == language.translation_verification()));
        assert_eq!(lifestyles.iter().map(|l| l.text.clone()).collect::<BTreeSet<_>>().len(), Lifestyle::ALL.len());
        assert_eq!(Lifestyle::translations(language).map(|t| t.len()), Some(Lifestyle::ALL.len()));
        if language != StarterLanguage::Ru && language != StarterLanguage::En {
            let keys = StarterCategoryNames::keys();
            assert!(keys.iter().all(|k| StarterCategoryNames::name(k, language).is_some()));
            assert_eq!(StarterCategoryNames::row(language).map(|r| r.split('|').count()), Some(keys.len()));
        }
    }
}

#[test]
fn findsNamesAcrossLanguageChanges() {
    for language in StarterLanguage::ALL.iter().copied() {
        let code = language.raw_value();
        let original = SampleCatalog::make_categories(code, &SampleCatalog::category_seeds(), &mut new_id);
        let first = StarterSets::additions(&every_lifestyle(), code, &original, &[], &[], month(), &mut new_id);
        assert!(!first.categories.is_empty());
        let all: Vec<Category> = original.iter().chain(first.categories.iter()).cloned().collect();
        let second =
            StarterSets::additions(&every_lifestyle(), "en", &all, &first.budgets, &first.tiles, month(), &mut new_id);
        assert!(second.is_empty(), "{code}");
        let groceries_name = SampleCatalog::category_seeds()[0].translation(code).text;
        let groceries = original.iter().find(|c| c.name == groceries_name);
        assert!(first.budgets.iter().any(|b| b.category_id == groceries.map(|g| g.id)));
        let taxes = StarterSets::new_database_seeds()[1].translation(code).text;
        let mut archived = original.clone();
        archived.push(Category {
            kind: CategoryKind::Expense,
            name: taxes.to_uppercase(),
            archived: true,
            ..Default::default()
        });
        let plan = StarterSets::additions(&StarterChoice::default(), "en", &archived, &[], &[], month(), &mut new_id);
        assert!(!plan.categories.iter().any(|c| c.name == "Taxes & fees" || c.name == "Vehicle tax"), "{code}");
    }
}

#[test]
fn languageTagsAndOriginalNames() {
    for (tag, language) in [
        ("pt_BR", StarterLanguage::PortugueseBrazil),
        ("pt-PT", StarterLanguage::PortuguesePortugal),
        ("zh_TW", StarterLanguage::ChineseTraditional),
        ("zh-Hans-CN", StarterLanguage::ChineseSimplified),
        ("zh-Hant-HK", StarterLanguage::ChineseTraditional),
        ("de_DE", StarterLanguage::De),
        ("unknown", StarterLanguage::En),
    ] {
        assert_eq!(StarterLanguage::from_identifier(tag), language, "{tag}");
    }
    for seed in StarterSets::starter_seeds() {
        assert_eq!(seed.translation("ru-RU").text, seed.russian);
        assert_eq!(seed.translation("en-US").text, seed.english);
        assert_eq!(seed.translation("unknown").text, seed.english);
    }
    let seeds = StarterSets::starter_seeds();
    for language in StarterLanguage::ALL.iter().copied() {
        let tree = SampleCatalog::make_categories(language.raw_value(), &seeds, &mut new_id);
        assert_eq!(
            tree.iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
            seeds.iter().map(|s| s.translation(language.raw_value()).text).collect::<Vec<_>>()
        );
    }
    assert_eq!(StarterLanguage::ALL.len(), 31);
}
