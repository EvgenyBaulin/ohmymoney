//! Port of CoreKit/Model/Challenges.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// What a challenge asks of the owner.
    pub enum ChallengeKind {
        /// Nothing of the chosen kind is bought in the period («неделя без доставки»).
        Avoid = "avoid",
        /// What goes on the chosen kind stays within a limit («кафе не больше 5 000 ₽»).
        Cap = "cap",
        /// No subscription is started in the period («месяц без новых подписок»).
        NoNewSubscriptions = "noNewSubscriptions",
    }
}

/// A challenge the owner took on (kept in the book `ChallengeBook`). It is about his own
/// spending only: nothing compares him with anybody.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub id: Uuid,
    pub title: String,
    /// The kind as stored; `kind` reads it. A kind a newer build writes is kept and shown as nothing.
    pub kind_text: String,
    /// The first and the last day of the challenge, both counted.
    pub start: DateOnly,
    pub end: DateOnly,
    /// Which of my expenses the challenge is about: a part in one of these categories (or under
    /// one) or whose operation mentions one of the keywords. With neither, all of them.
    pub category_ids: Vec<Uuid>,
    pub keywords: Vec<String>,
    /// The most the challenge lets be spent; `nil` for the kinds without a limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<AmountE4>,
    /// What the owner says he would have spent in the whole period; `nil` — take the median of the
    /// periods of the same length before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<AmountE4>,
    /// The subscriptions running when the challenge began; any other one is a new one.
    pub known_subscription_ids: Vec<Uuid>,
    /// The day the owner gave it up; `nil` while it is his to finish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped_on: Option<DateOnly>,
    pub created_on: DateOnly,
}

impl Default for Challenge {
    fn default() -> Self {
        Challenge {
            id: Uuid::new_v4(),
            title: Default::default(),
            kind_text: Default::default(),
            start: Default::default(),
            end: Default::default(),
            category_ids: Vec::new(),
            keywords: Vec::new(),
            limit: None,
            baseline: None,
            known_subscription_ids: Vec::new(),
            stopped_on: None,
            created_on: Default::default(),
        }
    }
}

/// The challenges of the owner, the only thing the feature keeps. It lives as one text under a
/// key of the `settings` table, so it travels with the archive and between devices like the
/// other settings; an unreadable text reads as no challenges.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeBook {
    /// Oldest first.
    pub items: Vec<Challenge>,
}

impl Default for ChallengeBook {
    fn default() -> Self {
        ChallengeBook { items: Vec::new() }
    }
}

impl Challenge {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        title: &str,
        kind: ChallengeKind,
        start: DateOnly,
        end: DateOnly,
        category_ids: Vec<Uuid>,
        keywords: Vec<String>,
        limit: Option<AmountE4>,
        baseline: Option<AmountE4>,
        known_subscription_ids: Vec<Uuid>,
        stopped_on: Option<DateOnly>,
        created_on: Option<DateOnly>,
    ) -> Self {
        Challenge {
            id: Uuid::new_v4(),
            title: title.to_string(),
            kind_text: kind.raw_value().to_string(),
            start,
            end: start.max(end),
            category_ids,
            keywords,
            limit,
            baseline,
            known_subscription_ids,
            stopped_on,
            created_on: created_on.unwrap_or(start),
        }
    }

    pub fn kind(&self) -> Option<ChallengeKind> {
        ChallengeKind::from_raw_value(&self.kind_text)
    }
}

impl ChallengeBook {
    pub const STORAGE_KEY: &'static str = "challenges.items";

    pub fn challenge(&self, id: Uuid) -> Option<&Challenge> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn from_stored_text(stored: Option<&str>) -> Self {
        match stored.and_then(swift_json::read::<Vec<Challenge>>) {
            Some(items) => ChallengeBook { items },
            None => ChallengeBook::default(),
        }
    }

    pub fn stored_text(&self) -> String {
        swift_json::sorted_text(&self.items).unwrap_or_else(|| "[]".to_string())
    }
}
