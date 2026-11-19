//! The category model: an exact dictionary over a multinomial naive Bayes, both of them nothing
//! but counts.
//!
//! Counting is what makes it fit what this application needs. It learns from one correction
//! without being retrained; it gives the same answer twice; and it can say why — the features that
//! moved it are the words of the operation. A gradient would have given none of the three.
//!
//! Everything stored is an integer, so the file means exactly the same thing on every platform.
//! Floating point appears only while a prediction is being weighed and never leaves: what comes
//! out is a category and a number of basis points.

use std::collections::{BTreeMap, HashMap};

use core_kit::{DateOnly, Uuid};

use crate::category_example::{
    CategoryExample, CategoryModelReadiness, CategoryPrediction, CategoryQuery, CategorySuggestion, Reason,
};
use crate::category_model_options::{CategoryModelOptions, recency};

/// 2: an exact entry keeps its count of sightings. 3: an exact entry no longer keeps the day of
/// its latest sighting.
pub const FORMAT_VERSION: i64 = 3;

/// Nothing but counts, so taking an example back undoes it exactly.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Exact {
    pub by_class: BTreeMap<Uuid, i64>,
    /// How many times this very text or place was filed, whenever it was: a count of sightings,
    /// not of weight. The pipeline trains with today as the anchor, so every sighting weighs less
    /// than a whole one, and two of them by weight would be one.
    pub documents: i64,
}

impl Exact {
    pub fn total(&self) -> i64 {
        self.by_class.values().sum()
    }
}

/// The maps are ordered by key — a `Uuid` orders as its `uuidString` does — so every walk over
/// them is the one fixed walk the Swift core takes by sorting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryModel {
    pub(crate) options: CategoryModelOptions,
    /// The day the weights were worked out from. Reset by a full training.
    pub(crate) anchor_day: DateOnly,
    pub(crate) documents: i64,
    pub(crate) class_documents: BTreeMap<Uuid, i64>,
    pub(crate) class_weight: BTreeMap<Uuid, i64>,
    pub(crate) feature_weight: BTreeMap<String, BTreeMap<Uuid, i64>>,
    pub(crate) feature_total: BTreeMap<Uuid, i64>,
    pub(crate) exact: BTreeMap<String, Exact>,
}

/// What a write took out of the model and put into it: the examples to take back and the ones to
/// learn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub gone: Vec<CategoryExample>,
    pub came: Vec<CategoryExample>,
}

/// What the model is made of, for «Качество модели» and for the row in `ml_models`. Counts only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Summary {
    pub examples: i64,
    pub classes: i64,
    pub classes_ready: i64,
    pub features: i64,
    pub exact_keys: i64,
    pub anchor_day: DateOnly,
}

impl CategoryModel {
    pub fn new(options: CategoryModelOptions, anchor_day: DateOnly) -> Self {
        CategoryModel {
            options,
            anchor_day,
            documents: 0,
            class_documents: BTreeMap::new(),
            class_weight: BTreeMap::new(),
            feature_weight: BTreeMap::new(),
            feature_total: BTreeMap::new(),
            exact: BTreeMap::new(),
        }
    }

    pub fn with_anchor(anchor_day: DateOnly) -> Self {
        Self::new(CategoryModelOptions::STANDARD, anchor_day)
    }

    pub fn options(&self) -> CategoryModelOptions {
        self.options
    }

    pub fn anchor_day(&self) -> DateOnly {
        self.anchor_day
    }

    pub fn documents(&self) -> i64 {
        self.documents
    }

    // MARK: Learning

    /// A model from nothing, which is what the pipeline does when the data has changed.
    pub fn train<'a>(
        examples: impl IntoIterator<Item = &'a CategoryExample>,
        anchor: DateOnly,
        options: CategoryModelOptions,
    ) -> Self {
        let mut model = CategoryModel::new(options, anchor);
        for example in examples {
            model.learn(example);
        }
        model
    }

    /// One more example. A correction is `unlearn` of what was there and `learn` of what the owner
    /// chose — the same model as a full retraining, to the last count.
    pub fn learn(&mut self, example: &CategoryExample) {
        self.apply_example(example, 1);
    }

    pub fn unlearn(&mut self, example: &CategoryExample) {
        self.apply_example(example, -1);
    }

    /// The difference between what a model learned — `old`, by part — and `new`; `None` when more
    /// than `limit` parts differ on either side, since a training on all of them is no slower than
    /// finding which. The order within each list is the order of the parts.
    pub fn changes(
        old: &HashMap<Uuid, CategoryExample>,
        new: &HashMap<Uuid, CategoryExample>,
        limit: i64,
    ) -> Option<Changes> {
        let mut changes = Changes::default();
        let mut old_parts: Vec<&Uuid> = old.keys().collect();
        old_parts.sort();
        for part in old_parts {
            let example = &old[part];
            if new.get(part) != Some(example) {
                changes.gone.push(example.clone());
                if changes.gone.len() as i64 > limit {
                    return None;
                }
            }
        }
        let mut new_parts: Vec<&Uuid> = new.keys().collect();
        new_parts.sort();
        for part in new_parts {
            let example = &new[part];
            if old.get(part) != Some(example) {
                changes.came.push(example.clone());
                if changes.came.len() as i64 > limit {
                    return None;
                }
            }
        }
        Some(changes)
    }

    /// Takes back what changed or went and learns what changed or came. Counts add and take back
    /// exactly, so the order does not matter and nothing drifts.
    pub fn apply(&mut self, changes: &Changes) {
        for example in &changes.gone {
            self.unlearn(example);
        }
        for example in &changes.came {
            self.learn(example);
        }
    }

    /// `changes` and `apply` in one; `false`, with the model untouched, when there are too many.
    pub fn catch_up(
        &mut self,
        old: &HashMap<Uuid, CategoryExample>,
        new: &HashMap<Uuid, CategoryExample>,
        limit: i64,
    ) -> bool {
        match Self::changes(old, new, limit) {
            Some(changes) => {
                self.apply(&changes);
                true
            }
            None => false,
        }
    }

    fn apply_example(&mut self, example: &CategoryExample, sign: i64) {
        let weight =
            sign * recency::weight(recency::days(self.anchor_day, example.query.day), self.options.half_life_days);
        let category = example.category_id;

        self.documents += sign;
        *self.class_documents.entry(category).or_insert(0) += sign;
        *self.class_weight.entry(category).or_insert(0) += weight;
        if self.class_documents.get(&category) == Some(&0) {
            self.class_documents.remove(&category);
            self.class_weight.remove(&category);
        }

        for key in example.query.feature_keys() {
            let by_class = self.feature_weight.entry(key.clone()).or_default();
            *by_class.entry(category).or_insert(0) += weight;
            if by_class.get(&category) == Some(&0) {
                by_class.remove(&category);
            }
            if by_class.is_empty() {
                self.feature_weight.remove(&key);
            }
            *self.feature_total.entry(category).or_insert(0) += weight;
        }
        if self.feature_total.get(&category) == Some(&0) {
            self.feature_total.remove(&category);
        }

        if let Some(key) = example.query.exact_key() {
            let mut entry = self.exact.remove(&key).unwrap_or_default();
            *entry.by_class.entry(category).or_insert(0) += weight;
            if entry.by_class.get(&category) == Some(&0) {
                entry.by_class.remove(&category);
            }
            entry.documents += sign;
            if !entry.by_class.is_empty() && entry.documents > 0 {
                self.exact.insert(key, entry);
            }
        }
    }

    // MARK: What it may say

    pub fn readiness(&self) -> CategoryModelReadiness {
        if self.documents < self.options.minimum_examples {
            return CategoryModelReadiness::TooFewExamples {
                have: self.documents,
                needed: self.options.minimum_examples,
            };
        }
        let ready = self.class_documents.values().filter(|count| **count >= self.options.minimum_per_class).count();
        if ready == 0 {
            return CategoryModelReadiness::NoClassReady { needed: self.options.minimum_per_class };
        }
        CategoryModelReadiness::On { classes: ready as i64 }
    }

    /// Classes with fewer than five examples of their own stay in the counts — they shape the
    /// denominators and the prior — but are never offered.
    fn offered(&self, candidates: &[Uuid]) -> Vec<Uuid> {
        candidates.iter().copied().filter(|id| self.documents_of(*id) >= self.options.minimum_per_class).collect()
    }

    pub(crate) fn documents_of(&self, category: Uuid) -> i64 {
        self.class_documents.get(&category).copied().unwrap_or(0)
    }

    /// Up to three categories, most likely first.
    ///
    /// The exact dictionary goes first when it has seen this very text — or this very place —
    /// often enough and firmly enough. Everything else is weighed. The two are a cascade and not a
    /// blend; the exact answer puts its category first but never makes the model less sure of it
    /// than the weighing was.
    pub fn predict(&self, query: &CategoryQuery, candidates: &[Uuid]) -> CategoryPrediction {
        let readiness = self.readiness();
        if !readiness.is_on() {
            return CategoryPrediction::silent(readiness);
        }
        let classes = self.offered(candidates);
        if classes.is_empty() {
            return CategoryPrediction::silent(readiness);
        }

        let mut ranked = self.weighed(query, &classes);
        let exact_answer = self.exact_suggestion(query, &classes);
        if let Some(mut exact) = exact_answer {
            if let Some(same) = ranked.iter().find(|s| s.category_id == exact.category_id) {
                exact.confidence_bp = exact.confidence_bp.max(same.confidence_bp);
            }
            ranked.retain(|s| s.category_id != exact.category_id);
            ranked.insert(0, exact);
        }

        let shown: Vec<CategorySuggestion> = ranked
            .into_iter()
            .filter(|s| s.confidence_bp >= self.options.suggestion_floor_bp)
            .take(self.options.top_k.max(0) as usize)
            .collect();
        let applies_top = shown.first().map(|s| s.confidence_bp).unwrap_or(0) >= self.options.confidence_threshold_bp
            && (exact_answer.is_some() || self.has_seen_anything_of(query));
        CategoryPrediction { suggestions: shown, applies_top, readiness }
    }

    /// Whether the operation carries a word or a place the model was taught. Without one the
    /// weighing rests on the prior, the weekday and the amount, and it may offer but never fills
    /// anything in.
    fn has_seen_anything_of(&self, query: &CategoryQuery) -> bool {
        query.feature_keys().iter().any(|key| {
            (key.starts_with("w:") || (key.starts_with("p:") && key != "p:none"))
                && self.feature_weight.contains_key(key)
        })
    }

    fn exact_suggestion(&self, query: &CategoryQuery, classes: &[Uuid]) -> Option<CategorySuggestion> {
        let key = query.exact_key()?;
        let entry = self.exact.get(&key)?;
        let total = entry.total();
        let seen = entry.documents;
        if total <= 0 || seen < self.options.exact_minimum_observations {
            return None;
        }
        // The largest weight; a tie goes to the smallest id, the first of equals in id order.
        let mut best: Option<(Uuid, i64)> = None;
        for (id, value) in &entry.by_class {
            if !classes.contains(id) {
                continue;
            }
            if best.is_none_or(|(_, top)| *value > top) {
                best = Some((*id, *value));
            }
        }
        let (id, value) = best?;
        if value * 3 < total * 2 {
            return None;
        }
        // The share of the weight filed here, times (sightings − 1) / sightings: the first
        // sighting is a coincidence and only the ones after it are evidence.
        let unanimity = value * 10_000 / total;
        let share = unanimity * (seen - 1) / seen;
        Some(CategorySuggestion {
            category_id: id,
            confidence_bp: share.min(10_000),
            reason: if key.starts_with("t:") { Reason::ExactText } else { Reason::ExactPlace },
        })
    }

    /// Everything taken together: a multinomial naive Bayes over the features of the operation.
    ///
    /// The one place in the model where a fraction appears: log-probabilities and a share, which
    /// stop at the edge of this function — what leaves is a category and basis points. The sums
    /// are taken in the Swift core's order (classes by id, features sorted) so the last bit agrees.
    #[allow(clippy::float_arithmetic, reason = "stats-only: naive Bayes scores never leave this function")]
    pub(crate) fn weighed(&self, query: &CategoryQuery, classes: &[Uuid]) -> Vec<CategorySuggestion> {
        let keys = query.feature_keys();
        let vocabulary = self.feature_weight.len().max(1) as f64;
        let alpha = self.options.feature_smoothing_milli as f64;
        let pi = self.options.prior_smoothing_milli as f64;
        let total_weight = self.class_weight.values().sum::<i64>() as f64;
        let class_count = classes.len() as f64;

        let mut ordered: Vec<Uuid> = classes.to_vec();
        ordered.sort();
        let mut scored: Vec<(Uuid, f64)> = Vec::with_capacity(ordered.len());
        for id in ordered {
            let prior =
                (self.class_weight.get(&id).copied().unwrap_or(0) as f64 + pi) / (total_weight + pi * class_count);
            let mut score = prior.ln();
            let seen = self.feature_total.get(&id).copied().unwrap_or(0) as f64;
            let denominator = seen + alpha * vocabulary;
            for key in &keys {
                let weight =
                    self.feature_weight.get(key).and_then(|by_class| by_class.get(&id)).copied().unwrap_or(0) as f64;
                score += ((weight + alpha) / denominator).ln();
            }
            scored.push((id, score));
        }
        let Some(best) = scored.iter().map(|(_, score)| *score).reduce(swift_max) else {
            return Vec::new();
        };

        // A softmax over what is close enough to matter: thirty nats behind contributes less than
        // a thousandth of a basis point and is left out rather than underflowing the sum.
        let mut mass = 0.0;
        let mut weights: Vec<(Uuid, f64)> = Vec::new();
        for (id, score) in &scored {
            if best - score < 30.0 {
                let weight = (score - best).exp();
                weights.push((*id, weight));
                mass += weight;
            }
        }
        if mass <= 0.0 || mass.is_nan() {
            return Vec::new();
        }

        let mut suggestions: Vec<CategorySuggestion> = weights
            .into_iter()
            .map(|(id, weight)| CategorySuggestion {
                category_id: id,
                confidence_bp: swift_int((weight / mass * 10_000.0).round()),
                reason: Reason::Weighed,
            })
            .collect();
        suggestions.sort_by(|left, right| {
            right
                .confidence_bp
                .cmp(&left.confidence_bp)
                .then_with(|| self.documents_of(right.category_id).cmp(&self.documents_of(left.category_id)))
                .then_with(|| left.category_id.cmp(&right.category_id))
        });
        suggestions
    }

    /// What the model is made of. Counts only: nothing here says what anything was about.
    pub fn summary(&self) -> Summary {
        Summary {
            examples: self.documents,
            classes: self.class_documents.len() as i64,
            classes_ready: self
                .class_documents
                .values()
                .filter(|count| **count >= self.options.minimum_per_class)
                .count() as i64,
            features: self.feature_weight.len() as i64,
            exact_keys: self.exact.len() as i64,
            anchor_day: self.anchor_day,
        }
    }

    /// Only the file reader uses this: a model read back is not learned, it is restored.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn restore(
        &mut self,
        documents: i64,
        class_documents: BTreeMap<Uuid, i64>,
        class_weight: BTreeMap<Uuid, i64>,
        feature_weight: BTreeMap<String, BTreeMap<Uuid, i64>>,
        feature_total: BTreeMap<Uuid, i64>,
        exact: BTreeMap<String, Exact>,
    ) {
        self.documents = documents;
        self.class_documents = class_documents;
        self.class_weight = class_weight;
        self.feature_weight = feature_weight;
        self.feature_total = feature_total;
        self.exact = exact;
    }
}

/// Swift's `max()` over doubles: a later element replaces the best only when it is greater, so a
/// NaN never wins over a number already held.
#[allow(clippy::float_arithmetic, reason = "stats-only: comparison of scores")]
fn swift_max(best: f64, next: f64) -> f64 {
    if next > best { next } else { best }
}

/// Swift's `Int(_:)` of a rounded double, which traps outside the range of `Int`; here a value
/// out of range or NaN is clamped instead, which no score in basis points ever reaches.
pub(crate) fn swift_int(value: f64) -> i64 {
    if value.is_nan() { 0 } else { value as i64 }
}
