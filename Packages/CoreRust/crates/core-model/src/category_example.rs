//! One operation as the model sees it — asked about, or learned from — and what it answers.

use core_kit::model::CategoryKind;
use core_kit::{DateOnly, Uuid};

use crate::category_features;

/// One operation as the model sees it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CategoryQuery {
    /// The day it happened, which decides how much an example still counts for.
    pub day: DateOnly,
    /// 1 for Monday … 7 for Sunday.
    pub weekday: i64,
    /// Expense or income: only categories of the same kind can ever be the answer.
    pub kind: CategoryKind,
    /// The note, the place's name if there is none — whatever names the operation.
    pub text: String,
    pub place_id: Option<Uuid>,
    pub payment_method_id: Option<Uuid>,
    pub for_whom: String,
    pub for_person_id: Option<Uuid>,
    /// Whole units. The model only ever sees which bucket this falls in.
    pub amount_whole: i64,
}

impl CategoryQuery {
    /// A query with no place, payment method or person, for «me».
    pub fn new(day: DateOnly, weekday: i64, kind: CategoryKind, text: &str, amount_whole: i64) -> Self {
        CategoryQuery {
            day,
            weekday,
            kind,
            text: text.to_string(),
            place_id: None,
            payment_method_id: None,
            for_whom: "me".to_string(),
            for_person_id: None,
            amount_whole,
        }
    }

    pub fn feature_keys(&self) -> Vec<String> {
        category_features::keys(
            &self.text,
            self.place_id,
            self.payment_method_id,
            &self.for_whom,
            self.for_person_id,
            self.weekday,
            self.amount_whole,
        )
    }

    /// What an exact repetition is keyed by: the same words, or — when there are none — the same
    /// place. Most everyday operations carry no note at all, and «the same shop again» is the
    /// strongest signal there is.
    pub fn exact_key(&self) -> Option<String> {
        let normalized = category_features::normalize(&self.text);
        if !normalized.is_empty() {
            return Some(format!("t:{normalized}"));
        }
        self.place_id.map(|place| format!("p:{}", place.uuid_string()))
    }
}

/// A query whose answer is known: what the model learns from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CategoryExample {
    pub query: CategoryQuery,
    /// The part this came from, so a correction can take the old one back.
    pub part_id: Uuid,
    /// The most specific category the owner filed it under.
    pub category_id: Uuid,
}

/// Why a category is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// The very same words, filed the same way before.
    ExactText,
    /// The same place, with nothing written.
    ExactPlace,
    /// Everything else weighed together.
    Weighed,
}

impl Reason {
    pub fn raw_value(self) -> &'static str {
        match self {
            Reason::ExactText => "exactText",
            Reason::ExactPlace => "exactPlace",
            Reason::Weighed => "weighed",
        }
    }
}

/// What the model offers, and how sure it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CategorySuggestion {
    pub category_id: Uuid,
    /// Basis points, 0…10000. Money is never a fraction here and neither is this.
    pub confidence_bp: i64,
    pub reason: Reason,
}

/// Whether the model may say anything at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CategoryModelReadiness {
    On {
        classes: i64,
    },
    /// Fewer than `needed` labelled operations.
    TooFewExamples {
        have: i64,
        needed: i64,
    },
    /// Enough operations, but no category has the five of its own it needs.
    NoClassReady {
        needed: i64,
    },
}

impl CategoryModelReadiness {
    pub fn is_on(&self) -> bool {
        matches!(self, CategoryModelReadiness::On { .. })
    }
}

/// The answer to one question.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CategoryPrediction {
    /// At most three, already past the floor below which nothing is worth showing.
    pub suggestions: Vec<CategorySuggestion>,
    /// The first one is sure enough to be filled in rather than merely offered.
    pub applies_top: bool,
    pub readiness: CategoryModelReadiness,
}

impl CategoryPrediction {
    pub fn silent(readiness: CategoryModelReadiness) -> Self {
        CategoryPrediction { suggestions: Vec::new(), applies_top: false, readiness }
    }
}
