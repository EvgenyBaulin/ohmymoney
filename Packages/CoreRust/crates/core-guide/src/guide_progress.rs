//! What the app tells the guide, and the guide's memory on the device.

use std::collections::BTreeSet;

use core_archive::json::{self, JsonValue};

use crate::guide_catalog::GuideCatalog;
use crate::guide_model::{GuideFacts, GuideScenario, GuideScenarioKind, GuideTask, GuideVersion};
use crate::guide_profile::{GuideLifestyle, GuideProfile};

/// What the app tells the guide happened: tokens, as in the log — no amounts, no names.
pub struct GuideEvent;

impl GuideEvent {
    /// The category of a saved operation was changed by hand.
    pub const CATEGORY_CHANGED: &'static str = "category.changed";
    /// The search of «Операции» was used.
    pub const SEARCHED: &'static str = "transactions.searched";
    /// «Свободная сумма» of Planning was on the screen.
    pub const FREE_TO_SPEND_SEEN: &'static str = "planning.freeToSpend.seen";
    /// «Операции» of the sidebar was opened. The value is the one it had when the screen was
    /// called «Траты»: progress kept on the device already holds it.
    pub const OPERATIONS_OPENED: &'static str = "spending.opened";
    /// The tile «График валюты» was on the screen.
    pub const CURRENCY_CHART_SEEN: &'static str = "overview.currencyChart.seen";
    /// A transfer was written from the entry line («перевод 5000 сбер т-банк»).
    pub const TRANSFER_FROM_LINE: &'static str = "entry.transferFromLine";

    pub const ALL: [&'static str; 6] = [
        Self::CATEGORY_CHANGED,
        Self::SEARCHED,
        Self::FREE_TO_SPEND_SEEN,
        Self::OPERATIONS_OPENED,
        Self::CURRENCY_CHART_SEEN,
        Self::TRANSFER_FROM_LINE,
    ];
}

/// The guide's memory on the device: never in the database, never in the archive, never sent
/// anywhere. The app keeps it as one JSON value in its settings.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct GuideProgress {
    /// The cards of the first launch were shown — or skipped, which counts the same.
    pub first_launch_shown: bool,
    /// The last version whose «Что нового» was shown; `None` before the first.
    pub whats_new_seen: Option<String>,
    /// Tasks of the tutorial found done.
    pub tasks_done: BTreeSet<String>,
    /// Events the app reported while the tutorial was on.
    pub events: BTreeSet<String>,
    /// «Больше не показывать подсказки».
    pub tips_off: bool,
    /// What the owner told the starter set last, for the tasks of the tutorial; `None` before he
    /// applied one. A memory written before the set was remembered reads as `None`.
    pub profile: Option<GuideProfile>,
}

impl GuideProgress {
    /// The tasks of the tutorial for the starter set remembered.
    pub fn tutorial_tasks(&self) -> Vec<GuideTask> {
        GuideCatalog::tutorial_tasks(self.profile.as_ref())
    }

    /// The memory of a device that has none yet. A database already in use means the app was
    /// there before the guide (1.3 or older): its owner gets «Что нового» from 1.4 on, not the
    /// first-launch cards. An empty one is a first launch.
    pub fn starting(on_a_database_in_use: bool) -> GuideProgress {
        if on_a_database_in_use {
            GuideProgress { first_launch_shown: true, whats_new_seen: Some("1.3".into()), ..Default::default() }
        } else {
            GuideProgress::default()
        }
    }

    /// The first-launch cards were shown in `version`: its «Что нового» is not due after them.
    pub fn first_launch_was_shown(&mut self, version: &str) {
        self.first_launch_shown = true;
        self.whats_new_seen = Some(version.to_string());
    }

    /// Marks every task the facts show done. Done stays done: a task is never taken back. Returns
    /// the ids found done just now.
    pub fn record(&mut self, facts: &GuideFacts, tasks: &[GuideTask]) -> Vec<String> {
        let mut merged = facts.clone();
        merged.events.extend(self.events.iter().cloned());
        let mut fresh = Vec::new();
        for task in tasks {
            if !self.tasks_done.contains(&task.id) && task.done.is_met(&merged) {
                self.tasks_done.insert(task.id.clone());
                fresh.push(task.id.clone());
            }
        }
        fresh
    }

    /// «3 из 8».
    pub fn progress(&self, tasks: &[GuideTask]) -> (usize, usize) {
        (tasks.iter().filter(|task| self.tasks_done.contains(&task.id)).count(), tasks.len())
    }

    /// «Начать заново»: the tasks and their events go, the rest — the starter set too — stays.
    pub fn restart_tutorial(&mut self) {
        self.tasks_done.clear();
        self.events.clear();
    }

    /// Whether the first-launch cards are due: once, on a new database of a new install.
    pub fn first_launch_due(&self) -> bool {
        !self.first_launch_shown
    }

    /// The «Что нового» due after an update to `current`: every scenario of a version above the
    /// one seen last, up to `current`, oldest first. Nothing on a fresh install — the first launch
    /// tells the whole story there — and nothing twice.
    pub fn whats_new_due(&self, current: &str, catalog: &[GuideScenario]) -> Vec<GuideScenario> {
        let Some(now) = GuideVersion::parse(current) else { return Vec::new() };
        let Some(seen_text) = self.whats_new_seen.as_ref().filter(|_| self.first_launch_shown) else {
            return Vec::new();
        };
        let seen = GuideVersion::parse(seen_text).unwrap_or(GuideVersion::new(0, 0));
        let mut due: Vec<(GuideVersion, &GuideScenario)> = catalog
            .iter()
            .filter_map(|scenario| match scenario.kind {
                GuideScenarioKind::WhatsNew(version) if version > seen && version <= now => Some((version, scenario)),
                _ => None,
            })
            .collect();
        due.sort_by_key(|(version, _)| *version);
        due.into_iter().map(|(_, scenario)| scenario.clone()).collect()
    }

    // MARK: - The stored form

    /// The memory as JSON: keys sorted, the sets in order, slashes escaped as `JSONEncoder` writes
    /// them. Swift writes the sets in the order of its hash table; both read either.
    pub fn encoded(&self) -> String {
        let mut members = vec![
            ("firstLaunchShown", JsonValue::Bool(self.first_launch_shown)),
            ("tasksDone", strings_json(&self.tasks_done)),
            ("events", strings_json(&self.events)),
            ("tipsOff", JsonValue::Bool(self.tips_off)),
        ];
        if let Some(seen) = &self.whats_new_seen {
            members.push(("whatsNewSeen", JsonValue::string(seen)));
        }
        if let Some(profile) = &self.profile {
            members.push((
                "profile",
                JsonValue::object(vec![
                    (
                        "lifestyles",
                        JsonValue::Array(profile.lifestyles.iter().map(|l| JsonValue::string(l.raw_value())).collect()),
                    ),
                    ("hasLoans", JsonValue::Bool(profile.has_loans)),
                    ("hasSubscriptions", JsonValue::Bool(profile.has_subscriptions)),
                    ("tracksCashback", JsonValue::Bool(profile.tracks_cashback)),
                    ("wantsACushion", JsonValue::Bool(profile.wants_a_cushion)),
                ]),
            ));
        }
        json::compact(&JsonValue::object(members)).replace('/', "\\/")
    }

    /// The memory of a stored text, as the Swift core reads it: every field but the version seen
    /// and the starter set must be there; an unknown way of living refuses the whole memory.
    pub fn decoded(bytes: &[u8]) -> Option<GuideProgress> {
        let document = json::parse(bytes)?;
        let read = || -> Decoded<GuideProgress> {
            let profile = optional_member(&document, "profile")?
                .map(|profile| -> Decoded<GuideProfile> {
                    let lifestyles = decode_array(member(profile, "lifestyles")?)?
                        .iter()
                        .map(|name| GuideLifestyle::from_raw(&decode_string(name)?).ok_or(Undecodable))
                        .collect::<Decoded<BTreeSet<_>>>()?;
                    Ok(GuideProfile {
                        lifestyles,
                        has_loans: decode_bool(member(profile, "hasLoans")?)?,
                        has_subscriptions: decode_bool(member(profile, "hasSubscriptions")?)?,
                        tracks_cashback: decode_bool(member(profile, "tracksCashback")?)?,
                        wants_a_cushion: decode_bool(member(profile, "wantsACushion")?)?,
                    })
                })
                .transpose()?;
            Ok(GuideProgress {
                first_launch_shown: decode_bool(member(&document, "firstLaunchShown")?)?,
                whats_new_seen: optional_member(&document, "whatsNewSeen")?.map(decode_string).transpose()?,
                tasks_done: decode_strings(member(&document, "tasksDone")?)?,
                events: decode_strings(member(&document, "events")?)?,
                tips_off: decode_bool(member(&document, "tipsOff")?)?,
                profile,
            })
        };
        read().ok()
    }
}

// MARK: - Reading JSON as `JSONDecoder` does

/// A decoding step that failed.
pub(crate) struct Undecodable;

pub(crate) type Decoded<T> = Result<T, Undecodable>;

pub(crate) fn member<'a>(object: &'a JsonValue, key: &str) -> Decoded<&'a JsonValue> {
    match object {
        JsonValue::Object(_) => object.get(key).ok_or(Undecodable),
        _ => Err(Undecodable),
    }
}

/// An optional member: absent and `null` are both `None`.
pub(crate) fn optional_member<'a>(object: &'a JsonValue, key: &str) -> Decoded<Option<&'a JsonValue>> {
    match object {
        JsonValue::Object(_) => Ok(object.get(key).filter(|value| !matches!(value, JsonValue::Null))),
        _ => Err(Undecodable),
    }
}

pub(crate) fn decode_string(value: &JsonValue) -> Decoded<String> {
    match value {
        JsonValue::String(text) => Ok(text.clone()),
        _ => Err(Undecodable),
    }
}

pub(crate) fn decode_bool(value: &JsonValue) -> Decoded<bool> {
    match value {
        JsonValue::Bool(flag) => Ok(*flag),
        _ => Err(Undecodable),
    }
}

pub(crate) fn decode_array(value: &JsonValue) -> Decoded<&[JsonValue]> {
    match value {
        JsonValue::Array(items) => Ok(items),
        _ => Err(Undecodable),
    }
}

/// A set of texts: an array, repeats collapsing into one. As in a Swift `Set`, a text canonically
/// equal to one already read is the same text, and the first spelling stays.
pub(crate) fn decode_strings(value: &JsonValue) -> Decoded<BTreeSet<String>> {
    let mut set = BTreeSet::new();
    for item in decode_array(value)? {
        let text = decode_string(item)?;
        if !set.iter().any(|known: &String| crate::swift_text::equal(known, &text)) {
            set.insert(text);
        }
    }
    Ok(set)
}

pub(crate) fn strings_json(set: &BTreeSet<String>) -> JsonValue {
    JsonValue::Array(set.iter().map(|text| JsonValue::string(text)).collect())
}
