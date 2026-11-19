//! How good the model is, measured the only honest way: in the order the operations happened,
//! predicting each one before learning it — a split by time.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::model::CategoryKind;
use core_kit::{DateOnly, MonthKey, Uuid};

use crate::category_example::CategoryExample;
use crate::category_model::{CategoryModel, swift_int};
use crate::category_model_options::CategoryModelOptions;

/// Everything in basis points, so the numbers that reach a screen or a report are integers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Metrics {
    pub examples: i64,
    /// Of those, the ones asked after the model had turned on.
    pub asked: i64,
    pub classes: i64,
    pub classes_ready: i64,
    pub top1_bp: i64,
    pub top3_bp: i64,
    /// How often the model was sure enough to fill the category in.
    pub coverage_bp: i64,
    /// And how often it was right when it was.
    pub precision_bp: i64,
    pub macro_f1_bp: i64,
    /// Always answer with the commonest category of the question's kind so far.
    pub baseline_most_frequent_bp: i64,
    /// Answer with the last category used for the very same words, of the same kind.
    pub baseline_last_same_text_bp: i64,
    pub recall_by_class: BTreeMap<Uuid, i64>,
    pub support_by_class: BTreeMap<Uuid, i64>,
}

/// Accuracy of the questions actually answered in a month, with the very same questions put to the
/// last-same-text baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Month {
    pub month: MonthKey,
    pub asked: i64,
    pub accuracy_bp: i64,
    pub history_bp: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Report {
    pub metrics: Metrics,
    pub months: Vec<Month>,
}

/// `anchor` is the day the recency weights are counted from; by default the day of the last
/// example.
pub fn run(examples: &[CategoryExample], options: CategoryModelOptions, anchor: Option<DateOnly>) -> Metrics {
    report(examples, options, anchor).metrics
}

#[derive(Default, Clone, Copy)]
struct Point {
    asked: i64,
    right: i64,
    history_right: i64,
}

/// One chronological replay feeds the summary and the monthly graph. Training continues across
/// month boundaries; no point can see a future label.
pub fn report(examples: &[CategoryExample], options: CategoryModelOptions, anchor: Option<DateOnly>) -> Report {
    let mut ordered: Vec<&CategoryExample> = examples.iter().collect();
    ordered.sort_by(|left, right| left.query.day.cmp(&right.query.day).then_with(|| left.part_id.cmp(&right.part_id)));
    let Some(last) = ordered.last() else {
        return Report::default();
    };
    let mut model = CategoryModel::new(options, anchor.unwrap_or(last.query.day));
    let mut metrics = Metrics { examples: ordered.len() as i64, ..Metrics::default() };

    let (mut asked, mut top1, mut top3, mut applied, mut applied_right) = (0, 0, 0, 0, 0);
    let (mut frequent_right, mut same_text_right) = (0, 0);
    let mut counts: BTreeMap<Uuid, i64> = BTreeMap::new();
    // The kind each category was seen with: the entry line offers an expense only expense
    // categories and an income only income ones, and the question here is the same.
    let mut kinds: BTreeMap<Uuid, CategoryKind> = BTreeMap::new();
    let mut last_for_text: BTreeMap<String, Uuid> = BTreeMap::new();
    let mut hits: BTreeMap<Uuid, i64> = BTreeMap::new();
    let mut support: BTreeMap<Uuid, i64> = BTreeMap::new();
    let mut predicted: BTreeMap<Uuid, i64> = BTreeMap::new();
    let mut monthly: BTreeMap<MonthKey, Point> = BTreeMap::new();

    for example in ordered {
        let kind = example.query.kind;
        let same_kind: Vec<(Uuid, i64)> =
            counts.iter().filter(|(id, _)| kinds.get(id) == Some(&kind)).map(|(id, count)| (*id, *count)).collect();
        let mut candidates: BTreeSet<Uuid> = same_kind.iter().map(|(id, _)| *id).collect();
        candidates.insert(example.category_id);
        let candidates: Vec<Uuid> = candidates.into_iter().collect();
        let prediction = model.predict(&example.query, &candidates);
        if let (true, Some(best)) = (prediction.readiness.is_on(), prediction.suggestions.first()) {
            let month = MonthKey { year: example.query.day.year, month: example.query.day.month };
            let mut point = monthly.get(&month).copied().unwrap_or_default();
            point.asked += 1;
            asked += 1;
            *support.entry(example.category_id).or_insert(0) += 1;
            *predicted.entry(best.category_id).or_insert(0) += 1;
            if best.category_id == example.category_id {
                point.right += 1;
                top1 += 1;
                *hits.entry(example.category_id).or_insert(0) += 1;
            }
            if prediction.suggestions.iter().any(|s| s.category_id == example.category_id) {
                top3 += 1;
            }
            if prediction.applies_top {
                applied += 1;
                if best.category_id == example.category_id {
                    applied_right += 1;
                }
            }
            // A tie of the commonest goes to the smallest id, as in the model's own scoring.
            let mut commonest: Option<(Uuid, i64)> = None;
            for (id, count) in &same_kind {
                if commonest.is_none_or(|(_, top)| *count > top) {
                    commonest = Some((*id, *count));
                }
            }
            if commonest.map(|(id, _)| id) == Some(example.category_id) {
                frequent_right += 1;
            }
            if let Some(key) = example.query.exact_key()
                && last_for_text.get(&format!("{}:{key}", kind.raw_value())) == Some(&example.category_id)
            {
                same_text_right += 1;
                point.history_right += 1;
            }
            monthly.insert(month, point);
        }

        model.learn(example);
        *counts.entry(example.category_id).or_insert(0) += 1;
        kinds.insert(example.category_id, kind);
        if let Some(key) = example.query.exact_key() {
            last_for_text.insert(format!("{}:{key}", kind.raw_value()), example.category_id);
        }
    }

    metrics.asked = asked;
    metrics.classes = counts.len() as i64;
    metrics.classes_ready = counts.values().filter(|count| **count >= options.minimum_per_class).count() as i64;
    metrics.top1_bp = share(top1, asked);
    metrics.top3_bp = share(top3, asked);
    metrics.coverage_bp = share(applied, asked);
    metrics.precision_bp = share(applied_right, applied);
    metrics.baseline_most_frequent_bp = share(frequent_right, asked);
    metrics.baseline_last_same_text_bp = share(same_text_right, asked);
    metrics.recall_by_class =
        support.iter().map(|(id, count)| (*id, share(hits.get(id).copied().unwrap_or(0), *count))).collect();
    metrics.macro_f1_bp = macro_f1(&hits, &support, &predicted);
    metrics.support_by_class = support;
    let months = monthly
        .into_iter()
        .map(|(month, point)| Month {
            month,
            asked: point.asked,
            accuracy_bp: share(point.right, point.asked),
            history_bp: share(point.history_right, point.asked),
        })
        .collect();
    Report { metrics, months }
}

/// `part / whole` in basis points, rounded half away from zero; 0 of nothing.
#[allow(clippy::float_arithmetic, reason = "stats-only: a share in basis points")]
pub fn share(part: i64, whole: i64) -> i64 {
    if whole <= 0 {
        return 0;
    }
    let ratio = part as f64 / whole as f64;
    swift_int((ratio * 10_000.0).round())
}

/// The unweighted mean of the per-class F1, the classes added up in the order of their ids:
/// floating-point addition is not associative.
#[allow(clippy::float_arithmetic, reason = "stats-only: the mean of per-class F1")]
pub fn macro_f1(hits: &BTreeMap<Uuid, i64>, support: &BTreeMap<Uuid, i64>, predicted: &BTreeMap<Uuid, i64>) -> i64 {
    if support.is_empty() {
        return 0;
    }
    let mut total = 0.0;
    for (id, count) in support {
        let right = hits.get(id).copied().unwrap_or(0) as f64;
        let recall = if *count > 0 { right / *count as f64 } else { 0.0 };
        let offered = predicted.get(id).copied().unwrap_or(0) as f64;
        let precision = if offered > 0.0 { right / offered } else { 0.0 };
        let sum = precision + recall;
        total += if sum > 0.0 { 2.0 * precision * recall / sum } else { 0.0 };
    }
    swift_int((total / support.len() as f64 * 10_000.0).round())
}
