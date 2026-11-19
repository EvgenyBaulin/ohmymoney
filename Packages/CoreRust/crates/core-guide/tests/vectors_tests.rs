//! The shared vectors of CoreGuide (`Fixtures/vectors/CoreGuide/*.json`, written by the Swift
//! core): the catalog as data, which tasks synthetic facts make done, the tutorial of a starter
//! set, «Что нового» due after an update, the quiet sections of a beginner, the first month, walks
//! of «Показать, где» and the memory read back from stored texts — worked out by the Rust guide and
//! compared byte for byte.
//!
//! A topic file this reader has no handler for fails, so a vector is never taken for checked when
//! it was not.
#![allow(non_snake_case)]

#[path = "../../../shared-tests/vectors.rs"]
mod vectors;

use std::collections::BTreeSet;

use core_guide::*;
use core_kit::model::TransactionKind;
use core_kit::{CurrencyCode, DateOnly};
use serde_json::{Value, json};

const HANDLERS: &[(&str, vectors::Handler)] = &[
    ("beginner", beginner),
    ("catalog", catalog),
    ("conditions", conditions),
    ("first_month", first_month),
    ("memory", memory),
    ("tutorial", tutorial),
    ("versions", versions),
    ("walkthrough", walkthrough),
];

#[test]
fn theCoreGuideVectorsAgreeByteForByte() {
    let folder = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CoreGuide");
    match vectors::check_folder(folder, HANDLERS) {
        Ok(count) => println!("CoreGuide vectors: {count} topics, byte for byte"),
        Err(problems) => panic!("{problems}"),
    }
}

// MARK: - Reading the inputs

fn text_of(value: &Value) -> Result<String, String> {
    value.as_str().map(str::to_string).ok_or_else(|| format!("not a text: {value}"))
}

fn int_of(value: &Value) -> Result<i64, String> {
    value.as_i64().ok_or_else(|| format!("not a number: {value}"))
}

fn bool_of(value: &Value) -> Result<bool, String> {
    value.as_bool().ok_or_else(|| format!("not a flag: {value}"))
}

fn list_of(value: &Value) -> Result<&Vec<Value>, String> {
    value.as_array().ok_or_else(|| format!("not a list: {value}"))
}

fn texts_of(value: &Value) -> Result<Vec<String>, String> {
    list_of(value)?.iter().map(text_of).collect()
}

fn date_of(value: &Value) -> Result<Option<DateOnly>, String> {
    if value.is_null() {
        return Ok(None);
    }
    DateOnly::from_iso(&text_of(value)?).map(Some).ok_or_else(|| format!("not a day: {value}"))
}

fn condition_of(value: &Value) -> Result<GuideCondition, String> {
    let object = value.as_object().ok_or("a condition is an object")?;
    let (name, inner) = object.iter().next().ok_or("an empty condition")?;
    Ok(match name.as_str() {
        "event" => GuideCondition::Event(text_of(inner)?),
        "operation" => GuideCondition::Operation {
            words: text_of(&inner["words"])?,
            amount_e4: if inner["amount_e4"].is_null() { None } else { Some(int_of(&inner["amount_e4"])?) },
        },
        "income" => GuideCondition::Income { words: text_of(inner)? },
        "any" => GuideCondition::Any(list_of(inner)?.iter().map(condition_of).collect::<Result<_, _>>()?),
        "count" => match inner.as_str() {
            Some("operationForSomebodyElse") => GuideCondition::OperationForSomebodyElse,
            Some("scheduledPaymentAdded") => GuideCondition::ScheduledPaymentAdded,
            Some("countMade") => GuideCondition::CountMade,
            Some("transferAdded") => GuideCondition::TransferAdded,
            Some("debtAdded") => GuideCondition::DebtAdded,
            Some("goalAdded") => GuideCondition::GoalAdded,
            Some("cashbackRuleAdded") => GuideCondition::CashbackRuleAdded,
            _ => return Err(format!("an unknown count: {inner}")),
        },
        other => return Err(format!("an unknown condition: {other}")),
    })
}

fn facts_of(value: &Value) -> Result<GuideFacts, String> {
    let operations = list_of(&value["operations"])?
        .iter()
        .map(|o| -> Result<GuideOperation, String> {
            Ok(GuideOperation {
                text: text_of(&o["text"])?,
                amount_e4: int_of(&o["amount_e4"])?,
                currency: CurrencyCode::new(&text_of(&o["currency"])?),
                kind: TransactionKind::from_raw_value(&text_of(&o["kind"])?).ok_or("an unknown kind")?,
                for_somebody_else: bool_of(&o["for_somebody_else"])?,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(GuideFacts {
        events: texts_of(&value["events"])?.into_iter().collect(),
        operations,
        scheduled_payments_added: int_of(&value["scheduled_payments_added"])?,
        counts_made: int_of(&value["counts_made"])?,
        transfers_added: int_of(&value["transfers_added"])?,
        debts_added: int_of(&value["debts_added"])?,
        goals_added: int_of(&value["goals_added"])?,
        cashback_rules_added: int_of(&value["cashback_rules_added"])?,
    })
}

// MARK: - Writing the catalog as data

fn text(t: &GuideText) -> Value {
    json!({ "russian": t.russian, "english": t.english })
}

fn card(c: &GuideCard) -> Value {
    json!({
        "id": c.id, "title": text(&c.title), "body": text(&c.body), "symbol": c.symbol,
        "seconds": c.seconds, "target": c.target,
    })
}

fn hint(h: &GuideHint) -> Value {
    json!({
        "target": h.target, "text": text(&h.text), "why": h.why.as_ref().map(text),
        "keys": h.keys, "gesture": h.gesture.as_ref().map(text), "advances_on_click": h.advances_on_click,
    })
}

fn condition(c: &GuideCondition) -> Value {
    match c {
        GuideCondition::Event(token) => json!({ "event": token }),
        GuideCondition::Operation { words, amount_e4 } => {
            json!({ "operation": { "words": words, "amount_e4": amount_e4 } })
        }
        GuideCondition::Income { words } => json!({ "income": words }),
        GuideCondition::OperationForSomebodyElse => json!({ "count": "operationForSomebodyElse" }),
        GuideCondition::ScheduledPaymentAdded => json!({ "count": "scheduledPaymentAdded" }),
        GuideCondition::CountMade => json!({ "count": "countMade" }),
        GuideCondition::TransferAdded => json!({ "count": "transferAdded" }),
        GuideCondition::DebtAdded => json!({ "count": "debtAdded" }),
        GuideCondition::GoalAdded => json!({ "count": "goalAdded" }),
        GuideCondition::CashbackRuleAdded => json!({ "count": "cashbackRuleAdded" }),
        GuideCondition::Any(list) => json!({ "any": list.iter().map(condition).collect::<Vec<_>>() }),
    }
}

fn trait_name(t: &GuideTrait) -> String {
    match t {
        GuideTrait::Lifestyle(l) => format!("lifestyle:{}", l.raw_value()),
        GuideTrait::Loans => "loans".into(),
        GuideTrait::Subscriptions => "subscriptions".into(),
        GuideTrait::Cashback => "cashback".into(),
        GuideTrait::Cushion => "cushion".into(),
    }
}

fn audience(a: &GuideAudience) -> Value {
    match a {
        GuideAudience::Everyone => json!("everyone"),
        GuideAudience::Only(t) => json!({ "only": trait_name(t) }),
        GuideAudience::UnlessNot(t) => json!({ "unless_not": trait_name(t) }),
    }
}

fn task(t: &GuideTask) -> Value {
    json!({
        "id": t.id, "title": text(&t.title), "hints": t.hints.iter().map(hint).collect::<Vec<_>>(),
        "done": condition(&t.done), "audience": audience(&t.audience),
    })
}

fn scenario(s: &GuideScenario) -> Value {
    json!({
        "id": s.id(), "revision": s.revision, "cards": s.cards.iter().map(card).collect::<Vec<_>>(),
        "tasks": s.tasks.iter().map(task).collect::<Vec<_>>(),
    })
}

fn month_condition(c: &FirstMonthCondition) -> Value {
    match c {
        FirstMonthCondition::AccountsReady => json!("accountsReady"),
        FirstMonthCondition::Operations(n) => json!({ "operations": n }),
        FirstMonthCondition::EntryDays(n) => json!({ "entry_days": n }),
        FirstMonthCondition::ScheduledPayment => json!("scheduledPayment"),
        FirstMonthCondition::Limit => json!("limit"),
        FirstMonthCondition::Goal => json!("goal"),
        FirstMonthCondition::Counts(n) => json!({ "counts": n }),
    }
}

fn sorted(set: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut list: Vec<String> = set.into_iter().collect();
    list.sort();
    list
}

fn catalog(input: &Value) -> Result<Value, String> {
    if let Some(id) = input["scenario"].as_str() {
        let found = GuideCatalog::scenarios().into_iter().find(|s| s.id() == id).ok_or("no such scenario")?;
        return Ok(scenario(&found));
    }
    if let Some(id) = input["lesson"].as_str() {
        return Ok(match GuideLessons::lesson(id) {
            Some(lesson) => json!({
                "title": text(&lesson.title), "symbol": lesson.symbol, "scenario": scenario(&lesson.scenario()),
            }),
            None => Value::Null,
        });
    }
    if input["first_month"].is_string() {
        return Ok(Value::Array(
            FirstMonth::tasks()
                .iter()
                .map(|t| {
                    json!({
                        "id": t.id, "day": t.day, "title": text(&t.title), "why": text(&t.why),
                        "hints": t.hints.iter().map(hint).collect::<Vec<_>>(), "done": month_condition(&t.done),
                    })
                })
                .collect(),
        ));
    }
    if input["where_to_click"].is_string() {
        return Ok(Value::Array(GuideCatalog::where_to_click().iter().map(hint).collect()));
    }
    if input["events"].is_string() {
        return Ok(json!(sorted(GuideEvent::ALL.iter().map(|e| e.to_string()))));
    }
    if input["targets"].is_string() {
        return Ok(json!(sorted(guide_targets::OUTSIDE_THE_CONTENT.iter().map(|t| t.to_string()))));
    }
    Err(format!("an unknown catalog case: {input}"))
}

// MARK: - Conditions and the tutorial

fn conditions(input: &Value) -> Result<Value, String> {
    let facts = facts_of(&input["facts"])?;
    let probes: Vec<GuideCondition> =
        list_of(&input["conditions"])?.iter().map(condition_of).collect::<Result<_, _>>()?;
    Ok(json!({
        "met": probes.iter().map(|p| p.is_met(&facts)).collect::<Vec<_>>(),
        "tasks_done": GuideCatalog::tutorial().tasks.iter().filter(|t| t.done.is_met(&facts)).map(|t| t.id.clone()).collect::<Vec<_>>(),
    }))
}

fn profile(p: Option<&GuideProfile>) -> Value {
    match p {
        None => Value::Null,
        Some(p) => json!({
            "lifestyles": sorted(p.lifestyles.iter().map(|l| l.raw_value().to_string())),
            "has_loans": p.has_loans, "has_subscriptions": p.has_subscriptions,
            "tracks_cashback": p.tracks_cashback, "wants_a_cushion": p.wants_a_cushion,
        }),
    }
}

fn tutorial(input: &Value) -> Result<Value, String> {
    let flags: Vec<bool> = list_of(&input["flags"])?.iter().map(bool_of).collect::<Result<_, _>>()?;
    let chosen = if input["lifestyle_names"].is_null() { None } else { Some(texts_of(&input["lifestyle_names"])?) };
    let p = chosen.map(|names| {
        GuideProfile::with_names(names.iter().map(String::as_str), flags[0], flags[1], flags[2], flags[3])
    });
    let mut progress = GuideProgress {
        events: texts_of(&input["events"])?.into_iter().collect(),
        profile: p.clone(),
        ..Default::default()
    };
    let tasks = progress.tutorial_tasks();
    let mut played = Vec::new();
    for step in list_of(&input["steps"])? {
        let fresh = progress.record(&facts_of(step)?, &tasks);
        let (done, total) = progress.progress(&tasks);
        played.push(json!({ "fresh": fresh, "done": done, "total": total }));
    }
    progress.restart_tutorial();
    Ok(json!({
        "profile": profile(p.as_ref()), "tasks": tasks.iter().map(|t| t.id.clone()).collect::<Vec<_>>(),
        "steps": played, "after_restart": progress.progress(&tasks).0,
    }))
}

// MARK: - Versions

fn versions(input: &Value) -> Result<Value, String> {
    if let Some(text) = input["parse"].as_str() {
        return Ok(GuideVersion::parse(text).map_or(Value::Null, |v| json!([v.major, v.minor])));
    }
    if let Some(in_use) = input["starting_in_use"].as_bool() {
        let mut progress = GuideProgress::starting(in_use);
        let before = progress.first_launch_due();
        progress.first_launch_was_shown("2.13.0");
        return Ok(json!({
            "due_before": before, "due_after": progress.first_launch_due(),
            "whats_new": progress.whats_new_due("2.13.1", GuideCatalog::whats_new()).iter().map(GuideScenario::id).collect::<Vec<_>>(),
        }));
    }
    let progress = GuideProgress {
        first_launch_shown: bool_of(&input["first_launch_shown"])?,
        whats_new_seen: input["whats_new_seen"].as_str().map(str::to_string),
        ..Default::default()
    };
    let current = text_of(&input["current"])?;
    Ok(json!(
        progress.whats_new_due(&current, GuideCatalog::whats_new()).iter().map(GuideScenario::id).collect::<Vec<_>>()
    ))
}

// MARK: - The beginner mode

fn unlock(u: &BeginnerUnlock) -> Value {
    match u {
        BeginnerUnlock::EntryDays { needed, have } => json!({ "entry_days": [needed, have] }),
        BeginnerUnlock::MonthOfEntries { days_left } => json!({ "month_of_entries": days_left }),
        BeginnerUnlock::FirstCount => json!({ "first_count": true }),
    }
}

fn beginner(input: &Value) -> Result<Value, String> {
    let entry_days = int_of(&input["entry_days"])?;
    let facts = BeginnerFacts::with(
        entry_days,
        date_of(&input["first_entry"])?,
        int_of(&input["counts"])?,
        int_of(&input["debts"])?,
        input["has_loans"].as_bool(),
        date_of(&input["today"])?.ok_or("no today")?,
        input["analysis_entry_days"].as_i64(),
        date_of(&input["analysis_first_entry"])?,
    );
    let quiet = BeginnerMode::quiet(bool_of(&input["enabled"])?, &facts);
    Ok(json!({
        "quiet": BeginnerSection::ALL_CASES
            .iter()
            .filter_map(|section| quiet.get(section).map(|u| json!({ "section": section.raw_value(), "unlock": unlock(u) })))
            .collect::<Vec<_>>(),
        "starts_enabled": BeginnerMode::starts_enabled(entry_days > 0),
    }))
}

// MARK: - The first month

fn first_month(input: &Value) -> Result<Value, String> {
    let start = date_of(&input["start"])?.ok_or("no start")?;
    let today = date_of(&input["today"])?.ok_or("no today")?;
    let f = &input["facts"];
    let facts = FirstMonthFacts {
        accounts_ready: bool_of(&f["accounts_ready"])?,
        operations: int_of(&f["operations"])?,
        entry_days: int_of(&f["entry_days"])?,
        scheduled_payments: int_of(&f["scheduled_payments"])?,
        limits: int_of(&f["limits"])?,
        goals: int_of(&f["goals"])?,
        counts: int_of(&f["counts"])?,
    };
    let done: BTreeSet<String> = texts_of(&input["done"])?.into_iter().collect();
    let mut progress = FirstMonthProgress { start, done: done.clone(), hidden: bool_of(&input["hidden"])? };
    let open = FirstMonth::open(start, today, &facts, &done);
    let (counted, total) = FirstMonth::progress(&facts, &done);
    let shows = progress.shows(today, &facts);
    let fresh = progress.record(&facts);
    Ok(json!({
        "day_index": FirstMonth::day_index(start, today),
        "open": open.iter().map(|t| t.id.clone()).collect::<Vec<_>>(),
        "progress": [counted, total], "shows": shows, "fresh": fresh,
        "done_after": sorted(progress.done),
    }))
}

// MARK: - Walks

fn walkthrough(input: &Value) -> Result<Value, String> {
    let source = text_of(&input["source"])?;
    let built = if source == "where_to_click" {
        GuideWalkthrough::where_to_click()
    } else if let Some(id) = source.strip_prefix("task:") {
        GuideCatalog::tutorial().tasks.iter().find(|t| t.id == id).and_then(GuideWalkthrough::of_task)
    } else if let Some(id) = source.strip_prefix("card:") {
        let mut cards: Vec<GuideCard> = GuideCatalog::scenarios().into_iter().flat_map(|s| s.cards).collect();
        cards.extend(GuideLessons::all().iter().flat_map(|l| l.cards.clone()));
        cards.iter().find(|c| c.id == id).and_then(GuideWalkthrough::of_card)
    } else {
        return Err(format!("an unknown source: {source}"));
    };
    let Some(mut walk) = built else { return Ok(Value::Null) };
    let mut played = Vec::new();
    for step in list_of(&input["moves"])? {
        let step = text_of(step)?;
        let result = match step.strip_prefix("click:") {
            Some(target) => walk.clicked(target),
            None => walk.next(),
        };
        let (number, total) = walk.position();
        played.push(json!({
            "move": match result {
                WalkthroughMove::Moved => "moved",
                WalkthroughMove::Finished => "finished",
                WalkthroughMove::Ignored => "ignored",
            },
            "index": walk.index(), "last": walk.is_last(), "position": [number, total],
        }));
    }
    Ok(json!({ "steps": walk.steps.len(), "played": played }))
}

// MARK: - The memory

fn memory(input: &Value) -> Result<Value, String> {
    if let Some(text) = input["memory"].as_str() {
        return Ok(match GuideProgress::decoded(text.as_bytes()) {
            Some(p) => json!({
                "first_launch_shown": p.first_launch_shown, "whats_new_seen": p.whats_new_seen,
                "tasks_done": sorted(p.tasks_done), "events": sorted(p.events), "tips_off": p.tips_off,
                "profile": profile(p.profile.as_ref()),
            }),
            None => Value::Null,
        });
    }
    let text = text_of(&input["first_month"])?;
    Ok(match FirstMonthProgress::decoded(text.as_bytes()) {
        Some(p) => json!({ "start": p.start.iso(), "done": sorted(p.done), "hidden": p.hidden }),
        None => Value::Null,
    })
}
