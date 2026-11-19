//! What the model may say, when it may say it, and what a correction does to it.
#![allow(non_snake_case)]

use core_kit::model::CategoryKind;
use core_kit::{CalendarContext, DateOnly, Instant, Uuid};
use core_model::category_model_file;
use core_model::category_model_options::recency;
use core_model::{
    CategoryExample, CategoryModel, CategoryModelOptions, CategoryModelReadiness, CategoryPrediction, CategoryQuery,
    Reason,
};

const STANDARD: CategoryModelOptions = CategoryModelOptions::STANDARD;

fn anchor() -> DateOnly {
    DateOnly::new(2026, 9, 20)
}

fn id(text: &str) -> Uuid {
    Uuid::parse(text).unwrap()
}

fn groceries() -> Uuid {
    id("11111111-1111-1111-1111-111111111111")
}

fn transport() -> Uuid {
    id("22222222-2222-2222-2222-222222222222")
}

fn books() -> Uuid {
    id("33333333-3333-3333-3333-333333333333")
}

fn query_ago(text: &str, days_ago: i64) -> CategoryQuery {
    CategoryQuery::new(CalendarContext::utc().adding_days(-days_ago, anchor()), 1, CategoryKind::Expense, text, 500)
}

fn query(text: &str) -> CategoryQuery {
    query_ago(text, 0)
}

fn example_ago(text: &str, category: Uuid, days_ago: i64) -> CategoryExample {
    CategoryExample { query: query_ago(text, days_ago), part_id: Uuid::new_v4(), category_id: category }
}

fn example(text: &str, category: Uuid) -> CategoryExample {
    example_ago(text, category, 0)
}

fn history(count: i64) -> Vec<CategoryExample> {
    (0..count)
        .map(|index| {
            if index % 2 == 0 {
                example_ago(&format!("продукты в магазине {}", index % 5), groceries(), index % 20)
            } else {
                example_ago(&format!("такси домой {}", index % 5), transport(), index % 20)
            }
        })
        .collect()
}

fn train(examples: &[CategoryExample]) -> CategoryModel {
    CategoryModel::train(examples, anchor(), STANDARD)
}

fn first(prediction: &CategoryPrediction) -> Option<Uuid> {
    prediction.suggestions.first().map(|s| s.category_id)
}

// MARK: The threshold

#[test]
fn theModelSaysNothingBelowFiftyExamples() {
    let model = train(&history(49));
    assert_eq!(model.readiness(), CategoryModelReadiness::TooFewExamples { have: 49, needed: 50 });
    let prediction = model.predict(&query("продукты в магазине 0"), &[groceries(), transport()]);
    assert!(prediction.suggestions.is_empty(), "below the threshold nothing is offered");
    assert!(!prediction.applies_top);
}

#[test]
fn atFiftyTheModelStartsToAnswer() {
    let model = train(&history(50));
    assert!(model.readiness().is_on());
    let prediction = model.predict(&query("продукты в магазине 0"), &[groceries(), transport()]);
    assert_eq!(first(&prediction), Some(groceries()));
}

/// A category needs five examples. One with four shapes the counts but is never offered.
#[test]
fn aCategoryUnderFiveExamplesIsNeverOffered() {
    let mut examples = history(60);
    examples.extend((0..4).map(|_| example("букинист на канале", books())));
    let model = train(&examples);
    let prediction = model.predict(&query("букинист на канале"), &[groceries(), transport(), books()]);
    assert!(
        !prediction.suggestions.iter().any(|s| s.category_id == books()),
        "a category with four examples was offered"
    );

    // A fifth makes it offerable, and then it wins its own words outright.
    let mut richer = examples.clone();
    richer.push(example("букинист на канале", books()));
    let after = train(&richer);
    assert_eq!(
        first(&after.predict(&query("букинист на канале"), &[groceries(), transport(), books()])),
        Some(books())
    );
}

#[test]
fn withNoCategoryReadyTheModelStaysQuiet() {
    let examples: Vec<_> = (0..60).map(|index| example(&format!("операция {index}"), Uuid::new_v4())).collect();
    let model = train(&examples);
    assert_eq!(model.readiness(), CategoryModelReadiness::NoClassReady { needed: 5 });
}

// MARK: Corrections

/// Taking one example back and putting another in leaves exactly the model a full retraining
/// would have built.
#[test]
fn aCorrectionLeavesTheSameModelAsAFullRetraining() {
    let base = history(60);
    let wrong = example("книга по архитектуре", transport());
    let right = CategoryExample { query: wrong.query.clone(), part_id: wrong.part_id, category_id: books() };

    let mut with_wrong = base.clone();
    with_wrong.push(wrong.clone());
    let mut corrected = train(&with_wrong);
    corrected.unlearn(&wrong);
    corrected.learn(&right);

    let mut with_right = base.clone();
    with_right.push(right);
    assert_eq!(corrected, train(&with_right));
}

/// The same promise when the example taken back was the latest sighting of its text.
#[test]
fn takingBackTheLatestSightingLeavesTheSameModelAsAFullRetraining() {
    let base = history(60);
    let older = example_ago("книга по архитектуре", books(), 10);
    let newer = example_ago("книга по архитектуре", transport(), 5);

    let mut both = base.clone();
    both.extend([older.clone(), newer.clone()]);
    let mut corrected = train(&both);
    corrected.unlearn(&newer);

    let mut left = base.clone();
    left.push(older);
    let retrained = train(&left);
    assert_eq!(corrected, retrained);
    let moment = Instant::from_seconds(1_790_000_000);
    assert_eq!(category_model_file::data(&corrected, moment), category_model_file::data(&retrained, moment));
}

/// And a correction is felt at once, without waiting for a retraining.
#[test]
fn aCorrectionChangesTheNextAnswer() {
    let mut model = train(&history(60));
    let examples: Vec<_> = (0..5).map(|_| example("букинист на канале", transport())).collect();
    for example in &examples {
        model.learn(example);
    }
    assert_eq!(
        first(&model.predict(&query("букинист на канале"), &[groceries(), transport(), books()])),
        Some(transport())
    );

    for example in &examples {
        model.unlearn(example);
        model.learn(&CategoryExample { query: example.query.clone(), part_id: example.part_id, category_id: books() });
    }
    assert_eq!(
        first(&model.predict(&query("букинист на канале"), &[groceries(), transport(), books()])),
        Some(books())
    );
}

/// Unlearning everything leaves nothing behind — no empty classes, no stray keys.
#[test]
fn unlearningEverythingEmptiesTheModel() {
    let examples = history(20);
    let mut model = train(&examples);
    for example in &examples {
        model.unlearn(example);
    }
    assert_eq!(model, CategoryModel::with_anchor(anchor()));
}

// MARK: What it answers

fn books_worth_offering() -> Vec<CategoryExample> {
    (0..5).map(|i| example(&format!("книга номер {i}"), books())).collect()
}

/// The same words, filed the same way twice, are worth more than everything else together.
#[test]
fn theSameWordsTwiceBeatTheRest() {
    let mut examples = history(60);
    examples.extend(books_worth_offering());
    examples.extend([example("кофейня на углу", books()), example("кофейня на углу", books())]);
    let prediction = train(&examples).predict(&query("кофейня на углу"), &[groceries(), transport(), books()]);
    assert_eq!(first(&prediction), Some(books()));
    assert_eq!(prediction.suggestions[0].reason, Reason::ExactText);
}

/// Two sightings are two, whenever they were.
#[test]
fn theSameWordsTwiceBeatTheRestEvenWhenTheyWereNotToday() {
    for (one, two) in [(1, 3), (30, 60), (170, 190)] {
        let mut examples = history(60);
        examples.extend(books_worth_offering());
        examples.extend([example_ago("кофейня на углу", books(), one), example_ago("кофейня на углу", books(), two)]);
        let prediction = train(&examples).predict(&query("кофейня на углу"), &[groceries(), transport(), books()]);
        assert_eq!(first(&prediction), Some(books()), "{one}, {two}");
        assert_eq!(prediction.suggestions[0].reason, Reason::ExactText, "{one}, {two}");
    }
}

/// Two sightings are offered and three are filled in, whenever they were.
#[test]
fn twoSightingsAreOfferedAndThreeAreFilledIn() {
    let text = "продукты в магазине";
    let prediction = |days: &[i64], elsewhere: usize| {
        let mut examples = history(60);
        examples.extend(books_worth_offering());
        examples.extend(days.iter().map(|day| example_ago(text, books(), *day)));
        examples.extend((0..elsewhere).map(|_| example(text, transport())));
        train(&examples).predict(&query(text), &[groceries(), transport(), books()])
    };

    for days in [[0, 0], [2, 9], [40, 200]] {
        let two = prediction(&days, 0);
        assert_eq!(first(&two), Some(books()), "{days:?}");
        assert_eq!(two.suggestions[0].reason, Reason::ExactText, "{days:?}");
        assert_eq!(two.suggestions[0].confidence_bp, 5_000, "{days:?}");
        assert!(!two.applies_top, "two sightings are offered, not filled in: {days:?}");
    }
    let three = prediction(&[0, 3, 30], 0);
    assert_eq!(first(&three), Some(books()));
    assert_eq!(three.suggestions[0].confidence_bp, 6_666);
    assert!(three.applies_top);

    // Five for books and one for transport, all today: 5/6 of the weight, 5/6 of the evidence.
    let mixed = prediction(&[0, 0, 0, 0, 0], 1);
    assert_eq!(first(&mixed), Some(books()));
    assert_eq!(mixed.suggestions[0].confidence_bp, 8_333 * 5 / 6);
}

/// The exact answer puts a category first; it never makes the model less sure of it than the
/// weighing already was.
#[test]
fn theExactAnswerNeverLowersWhatTheWeighingSaid() {
    let mut examples = history(60);
    examples.extend(books_worth_offering());
    examples.extend([example_ago("кофейня на углу", books(), 2), example_ago("кофейня на углу", books(), 9)]);
    let weighing_only = CategoryModelOptions { exact_minimum_observations: 1_000, ..STANDARD };
    let classes = [groceries(), transport(), books()];
    let weighed = CategoryModel::train(&examples, anchor(), weighing_only).predict(&query("кофейня на углу"), &classes);
    let both = train(&examples).predict(&query("кофейня на углу"), &classes);

    assert_eq!(first(&weighed), Some(books()));
    assert!(weighed.suggestions[0].confidence_bp > 5_000);
    assert_eq!(both.suggestions[0].reason, Reason::ExactText);
    assert_eq!(both.suggestions[0].confidence_bp, weighed.suggestions[0].confidence_bp);
    assert_eq!(both.applies_top, weighed.applies_top);
}

/// Words the model has never seen fill nothing in, however lopsided the history is.
#[test]
fn wordsTheModelNeverSawFillNothingIn() {
    let mut examples: Vec<_> = (0..90)
        .map(|index| example_ago(&format!("продукты в магазине {}", index % 5), groceries(), index % 20))
        .collect();
    examples.extend((0..10).map(|index| example_ago("такси домой", transport(), index)));
    let model = train(&examples);

    assert!(!model.predict(&query("абв"), &[groceries(), transport()]).applies_top, "an unknown word is not evidence");
    assert!(
        !model.predict(&query(""), &[groceries(), transport()]).applies_top,
        "no words, no place — nothing to go on"
    );
    let known = model.predict(&query("продукты"), &[groceries(), transport()]);
    assert!(known.applies_top && first(&known) == Some(groceries()));
}

/// One sighting is a coincidence: the exact dictionary stays silent and the weighing answers.
#[test]
fn oneSightingIsNotEnoughToFillAnythingIn() {
    let mut examples = history(60);
    examples.extend(books_worth_offering());
    examples.push(example("кофейня на углу", books()));
    let prediction = train(&examples).predict(&query("кофейня на углу"), &[groceries(), transport(), books()]);
    assert_ne!(prediction.suggestions.first().map(|s| s.reason), Some(Reason::ExactText));
}

#[test]
fn noMoreThanThreeSuggestionsEver() {
    let mut examples = history(60);
    examples.extend(books_worth_offering());
    examples.extend((0..6).map(|_| example("разное", books())));
    let model = train(&examples);
    assert!(model.predict(&query("что-то ещё"), &[groceries(), transport(), books()]).suggestions.len() <= 3);
}

/// The order the examples arrive in changes nothing: counts add up the same way.
#[test]
fn theOrderOfLearningDoesNotMatter() {
    let examples = history(60);
    let backwards: Vec<_> = examples.iter().rev().cloned().collect();
    assert_eq!(train(&examples), train(&backwards));
}

/// A day nearer to the anchor counts for more, and the arithmetic is integer.
#[test]
fn anOlderExampleWeighsLess() {
    assert_eq!(recency::weight(0, 180), 1000);
    assert_eq!(recency::weight(-180, 180), 500);
    assert_eq!(recency::weight(-360, 180), 250);
    assert!(recency::weight(-10, 180) > recency::weight(-100, 180));
}

#[test]
fn daysAreCountedOnAPlainGregorianCalendar() {
    assert_eq!(recency::days(DateOnly::new(2026, 2, 28), DateOnly::new(2026, 3, 1)), 1, "2026 is not a leap year");
    assert_eq!(recency::days(DateOnly::new(2024, 2, 28), DateOnly::new(2024, 3, 1)), 2, "2024 is");
    assert_eq!(recency::days(DateOnly::new(2026, 1, 1), DateOnly::new(2027, 1, 1)), 365);
}
