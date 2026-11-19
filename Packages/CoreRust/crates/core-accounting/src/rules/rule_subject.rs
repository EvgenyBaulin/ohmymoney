//! Port of CoreAccounting/Rules/RuleSubject.swift.

use std::collections::{HashMap, HashSet};

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::name_key::NameKey;
use core_kit::model::{Place, TransactionEntry, TransactionKind};
use core_kit::{AmountE4, CalendarContext, Instant, Uuid};

use crate::category_tree::CategoryTree;

/// A part with the facts a condition about a category or a description may need.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PartFacts {
    /// `None` for the part of an entry line that is not saved yet.
    pub part_id: Option<Uuid>,
    /// The category and the category it hangs on.
    pub category_scope: HashSet<Uuid>,
    /// The part's own description, folded.
    pub text: String,
}

/// What a rule looks at: an operation reduced to the facts the conditions speak of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSubject {
    pub kind: TransactionKind,
    pub place_id: Option<Uuid>,
    pub account_id: Option<Uuid>,
    pub card_id: Option<Uuid>,
    pub amount_rub_e4: Option<AmountE4>,
    /// 1 = Monday … 7 = Sunday, in the zone the operation was recorded in.
    pub weekday: Option<i64>,
    /// `None` when nobody named the time.
    pub minute_of_day: Option<i64>,
    /// The place's name and aliases and the operation's description, folded.
    pub texts: Vec<String>,
    pub parts: Vec<PartFacts>,
}

impl RuleSubject {
    pub fn new(kind: TransactionKind) -> Self {
        RuleSubject {
            kind,
            place_id: None,
            account_id: None,
            card_id: None,
            amount_rub_e4: None,
            weekday: None,
            minute_of_day: None,
            texts: Vec::new(),
            parts: Vec::new(),
        }
    }

    /// The subject with its texts folded, the empty ones dropped.
    pub fn with_texts(mut self, texts: &[String]) -> Self {
        self.texts = texts.iter().map(|t| NameKey::fold(t)).filter(|t| !t.is_empty()).collect();
        self
    }

    /// A stored operation.
    pub fn from_entry(
        entry: &TransactionEntry,
        places: &HashMap<Uuid, Place>,
        tree: &CategoryTree,
        calendar: &CalendarContext,
    ) -> Self {
        let t = &entry.transaction;
        let zone_id = t.time_zone_id.as_deref();
        let day = calendar.day_of_recorded(t.occurred_at, zone_id);
        let clock = calendar.time_of_day_recorded(t.occurred_at, zone_id);
        let mut texts: Vec<String> = Vec::new();
        if let Some(place) = t.place_id.and_then(|p| places.get(&p)) {
            texts.push(place.name.clone());
            texts.extend(place.aliases.iter().cloned());
        }
        if let Some(note) = &t.note {
            texts.push(note.clone());
        }
        RuleSubject {
            kind: t.kind,
            place_id: t.place_id,
            account_id: t.payment_method_id,
            card_id: t.card_id,
            amount_rub_e4: Some(t.amount_rub_e4),
            weekday: Some(calendar.weekday_index(day)),
            minute_of_day: Self::named_minute(clock, t.occurred_at),
            texts: Vec::new(),
            parts: entry
                .parts
                .iter()
                .map(|p| PartFacts {
                    part_id: Some(p.id),
                    category_scope: Self::scope(p.category_id, tree),
                    text: NameKey::fold(p.note.as_deref().unwrap_or("")),
                })
                .collect(),
        }
        .with_texts(&texts)
    }

    /// The minute of the day of `instant`, or `None` for noon sharp to the second.
    pub fn named_minute(clock: TimeOfDay, instant: Instant) -> Option<i64> {
        let unnamed = clock.hour == 12 && clock.minute == 0 && instant.millis.rem_euclid(60_000) == 0;
        if unnamed { None } else { Some(clock.hour * 60 + clock.minute) }
    }

    pub(crate) fn scope(category_id: Option<Uuid>, tree: &CategoryTree) -> HashSet<Uuid> {
        let Some(category) = tree.category(category_id) else { return category_id.into_iter().collect() };
        let mut scope = HashSet::from([category.id]);
        if let Some(parent) = category.parent_id {
            scope.insert(parent);
        }
        scope
    }
}
