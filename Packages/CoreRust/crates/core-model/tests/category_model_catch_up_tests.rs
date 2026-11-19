//! «A model brought up to date by what changed is the model a training on everything gives»: the
//! counts add and take back exactly, so after any few writes the two are equal to the last count.
#![allow(non_snake_case)]

use std::collections::HashMap;

use core_kit::model::CategoryKind;
use core_kit::{CalendarContext, DateOnly, Uuid};
use core_model::{CategoryExample, CategoryModel, CategoryModelOptions, CategoryQuery};

const WORDS: [&str; 8] = ["milk", "bread", "taxi", "metro", "book", "coffee", "gym", "cinema"];

fn anchor() -> DateOnly {
    DateOnly::new(2026, 9, 20)
}

fn categories() -> Vec<Uuid> {
    (1..=6).map(|i| Uuid::parse(&format!("0000000{i}-0000-4000-8000-000000000000")).unwrap()).collect()
}

fn example_with(number: i64, category: Option<usize>, word: Option<usize>) -> CategoryExample {
    let mut query = CategoryQuery::new(
        CalendarContext::utc().adding_days(-(number % 400), anchor()),
        1 + number % 7,
        CategoryKind::Expense,
        &format!("{} {}", WORDS[word.unwrap_or(number as usize % WORDS.len())], number % 17),
        50 + number % 900,
    );
    if number % 5 == 0 {
        query.place_id = Uuid::parse(&format!("00000000-0000-4000-8000-00000000000{}", number % 5));
    }
    CategoryExample {
        query,
        part_id: Uuid::parse(&format!("00000000-0000-4000-9000-{number:012}")).unwrap(),
        category_id: categories()[category.unwrap_or(number as usize % 6)],
    }
}

fn example(number: i64) -> CategoryExample {
    example_with(number, None, None)
}

fn by_part(examples: &[CategoryExample]) -> HashMap<Uuid, CategoryExample> {
    examples.iter().map(|e| (e.part_id, e.clone())).collect()
}

fn train(examples: &[CategoryExample]) -> CategoryModel {
    CategoryModel::train(examples, anchor(), CategoryModelOptions::STANDARD)
}

#[test]
fn aCorrectionAnAdditionAndARemovalGiveTheModelOfAFullTraining() {
    let before: Vec<_> = (0..600).map(example).collect();
    let mut model = train(&before);

    let mut after = before.clone();
    after[10] = example_with(10, Some(3), Some(2)); // refiled and reworded
    after[250] = example_with(250, Some(0), None); // refiled
    after.remove(77); // deleted
    after.push(example(1000)); // written
    after.push(example_with(1001, Some(4), None));

    assert!(model.catch_up(&by_part(&before), &by_part(&after), 16));
    assert_eq!(model, train(&after));
}

#[test]
fn successiveWritesDoNotDrift() {
    let mut examples: Vec<_> = (0..300).map(example).collect();
    let mut model = train(&examples);
    let mut next = 300;
    for step in 0..60usize {
        let mut changed = examples.clone();
        match step % 3 {
            0 => {
                changed.push(example(next));
                next += 1;
            }
            1 => {
                // Refiled and reworded: the same part, another category and other words.
                let index = step * 3 % changed.len();
                changed[index].category_id = categories()[step % 6];
                changed[index].query.text = format!("{} {step}", WORDS[step % WORDS.len()]);
            }
            _ => {
                let index = step * 7 % changed.len();
                changed.remove(index);
            }
        }
        assert!(model.catch_up(&by_part(&examples), &by_part(&changed), 8));
        examples = changed;
    }
    assert_eq!(model, train(&examples));
}

#[test]
fn nothingChangedLeavesTheModelAlone() {
    let examples: Vec<_> = (0..100).map(example).collect();
    let mut model = train(&examples);
    let before = model.clone();
    assert!(model.catch_up(&by_part(&examples), &by_part(&examples), 0));
    assert_eq!(model, before);
}

#[test]
fn moreChangesThanTheLimitLeaveTheModelUntouched() {
    let before: Vec<_> = (0..100).map(example).collect();
    let mut model = train(&before);
    let untouched = model.clone();
    let mut after = before.clone();
    after.extend((200..230).map(example));
    assert!(!model.catch_up(&by_part(&before), &by_part(&after), 10));
    assert_eq!(model, untouched);
}
