//! A question is read on Enter and the palette is searched on every keystroke, so both have to
//! stay far below a frame. Runs only with `OHMYMONEY_BENCH=1`, in release, as on the Swift side.
#![allow(non_snake_case)]

mod common;

use std::time::Duration;

use common::bench;
use common::question_corpus::corpus;
use core_kit::model::CategoryKind;
use core_kit::{DateOnly, Uuid};
use core_parse::command_palette::*;
use core_parse::questions::{QuestionCatalog, QuestionName, QuestionParser, QuestionResolver};

fn today() -> DateOnly {
    DateOnly::new(2026, 10, 22)
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[test]
fn readingAQuestion() {
    if !bench::is_on() {
        return;
    }
    let texts: Vec<String> = corpus().into_iter().map(|e| e.text).collect();
    let times = bench::measure_runs(&format!("question parse, {} phrases", texts.len()), 11, || {
        for text in &texts {
            let _ = QuestionParser::parse(text, today());
        }
    });
    // The whole corpus in a few milliseconds: one phrase well under a tenth of one.
    assert!(times.median < ms(40));
}

#[test]
fn resolvingAgainstALargeCatalog() {
    if !bench::is_on() {
        return;
    }
    let catalog = QuestionCatalog {
        categories: (0..300)
            .map(|i| QuestionName {
                kind: Some(CategoryKind::Expense),
                ..QuestionName::new(Uuid::new_v4(), &format!("Категория номер {i}"))
            })
            .collect(),
        places: (0..2_000).map(|i| QuestionName::new(Uuid::new_v4(), &format!("Место {i}"))).collect(),
        people: (0..100).map(|i| QuestionName::new(Uuid::new_v4(), &format!("Человек {i}"))).collect(),
        ..QuestionCatalog::default()
    };
    let parsed = QuestionParser::parse("сколько на категория номер 77 в месте 1500", today()).unwrap();
    let times = bench::measure_runs("question resolve, 2 400 names", 11, || {
        let _ = QuestionResolver::resolve(&parsed, &catalog);
    });
    assert!(times.median < ms(30));
}

#[test]
fn searchingThePalette() {
    if !bench::is_on() {
        return;
    }
    let named = |count: usize, name: &str| -> Vec<PaletteNamed> {
        (0..count).map(|i| PaletteNamed { id: Uuid::new_v4(), name: name.replace("{}", &i.to_string()) }).collect()
    };
    let source = PaletteSource {
        accounts: named(500, "Счёт {} Сбербанк"),
        debts: named(200, "Долг {}"),
        goals: named(200, "Цель {}"),
        categories: named(300, "Категория {}"),
        people: named(300, "Человек {}"),
    };
    let entries = PaletteCatalog::entries(&source);
    assert!(entries.len() > 2_000);
    let index = PaletteIndex::new(entries.clone());
    let building = bench::measure_runs(&format!("palette index, {} lines", entries.len()), 5, || {
        let _ = PaletteIndex::new(entries.clone());
    });
    assert!(building.median < ms(60));
    for query in ["", "сбер", "сверить сбер", "перевод со счёта 42"] {
        let times = bench::measure_runs(&format!("palette \"{query}\", {} lines", entries.len()), 11, || {
            let _ =
                CommandPalette::search_index(query, &index, &PaletteRecents::default(), CommandPalette::DEFAULT_LIMIT);
        });
        assert!(times.median < ms(8), "«{query}»");
    }
}

/// Work that grows with the square of the question is a frozen window.
#[test]
fn aVeryLongQuestion() {
    if !bench::is_on() {
        return;
    }
    let words = |count: usize| {
        format!(
            "сколько на {} в сентябре",
            (0..count).map(|i| format!("слово{}", i % 50)).collect::<Vec<_>>().join(" ")
        )
    };
    let (five_hundred, two_thousand) = (words(500), words(2_000));
    let short = bench::measure_runs("question, 500 words", 5, || {
        let _ = QuestionParser::parse(&five_hundred, today());
    });
    let long = bench::measure_runs("question, 2 000 words", 5, || {
        let _ = QuestionParser::parse(&two_thousand, today());
    });
    assert!(long.median < ms(100));
    assert!(long.median < short.median * 8);
}
