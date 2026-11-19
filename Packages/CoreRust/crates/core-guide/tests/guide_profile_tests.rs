//! Port of CoreGuideTests/GuideProfileTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_guide::*;
use core_kit::model::TransactionKind;

fn ids(profile: Option<&GuideProfile>) -> Vec<String> {
    GuideCatalog::tutorial_tasks(profile).into_iter().map(|t| t.id).collect()
}

const GENERAL: [&str; 10] = [
    "task.coffee",
    "task.category",
    "task.search",
    "task.subscription",
    "task.count",
    "task.free",
    "task.transfer",
    "task.forSomebody",
    "task.spending",
    "task.currencyChart",
];

fn lifestyles(list: &[GuideLifestyle]) -> GuideProfile {
    GuideProfile { lifestyles: list.iter().copied().collect(), ..Default::default() }
}

/// Without a set the tutorial is the one everybody had: ten tasks, none of a set.
#[test]
fn withoutASetTheTutorialIsTheGeneralOne() {
    assert_eq!(ids(None), GENERAL);
}

/// A set that says nothing — no way of living, no answers — drops only the subscription.
#[test]
fn aSetWithoutSubscriptionsDoesNotAskForOne() {
    assert_eq!(
        ids(Some(&GuideProfile::default())),
        GENERAL.iter().copied().filter(|t| *t != "task.subscription").collect::<Vec<_>>()
    );
    assert_eq!(ids(Some(&GuideProfile { has_subscriptions: true, ..Default::default() })), GENERAL);
}

#[test]
fn aWayOfLivingBringsItsOwnTask() {
    for (lifestyle, task) in [
        (GuideLifestyle::Student, "task.textbook"),
        (GuideLifestyle::Working, "task.lunch"),
        (GuideLifestyle::Freelance, "task.client"),
        (GuideLifestyle::Family, "task.familyHelp"),
        (GuideLifestyle::Partner, "task.date"),
        (GuideLifestyle::Kids, "task.kids"),
    ] {
        assert!(ids(Some(&lifestyles(&[lifestyle]))).contains(&task.to_string()));
        let others: Vec<GuideLifestyle> = GuideLifestyle::ALL_CASES.into_iter().filter(|l| *l != lifestyle).collect();
        assert!(!ids(Some(&lifestyles(&others))).contains(&task.to_string()), "only its own way of living");
        assert!(!ids(None).contains(&task.to_string()), "not without a set");
    }
}

#[test]
fn livingAloneAddsNothing() {
    assert_eq!(ids(Some(&lifestyles(&[GuideLifestyle::Alone]))), ids(Some(&GuideProfile::default())));
}

#[test]
fn theAnswersBringTheirTasks() {
    assert!(ids(Some(&GuideProfile { has_loans: true, ..Default::default() })).contains(&"task.loan".to_string()));
    assert!(
        ids(Some(&GuideProfile { tracks_cashback: true, ..Default::default() })).contains(&"task.cashback".to_string())
    );
    assert!(
        ids(Some(&GuideProfile { wants_a_cushion: true, ..Default::default() })).contains(&"task.cushion".to_string())
    );
    let none = ids(Some(&GuideProfile::default()));
    for task in ["task.loan", "task.cashback", "task.cushion"] {
        assert!(!none.contains(&task.to_string()));
        assert!(!ids(None).contains(&task.to_string()));
    }
}

/// The tasks of a set come right after the first «кофе 300», in the order of the catalog.
#[test]
fn theTasksOfASetKeepTheOrderOfTheCatalog() {
    let everything = GuideProfile {
        lifestyles: GuideLifestyle::ALL_CASES.into_iter().collect(),
        has_loans: true,
        has_subscriptions: true,
        tracks_cashback: true,
        wants_a_cushion: true,
    };
    assert_eq!(ids(Some(&everything)), GuideCatalog::tutorial().tasks.iter().map(|t| t.id.clone()).collect::<Vec<_>>());
    assert_eq!(
        ids(Some(&lifestyles(&[GuideLifestyle::Kids, GuideLifestyle::Student])))[..3],
        ["task.coffee", "task.textbook", "task.kids"]
    );
}

/// Each task of a set is done by the line its hint suggests, in either language, and not by the
/// line of another set.
#[test]
fn theLineOfTheHintDoesTheTask() {
    let lines = [
        ("task.textbook", "учебник 800", "textbook 800", TransactionKind::Expense),
        ("task.lunch", "обед 450", "lunch 450", TransactionKind::Expense),
        ("task.client", "заказчик", "client", TransactionKind::Income),
        ("task.familyHelp", "помощь маме", "help mum", TransactionKind::Expense),
        ("task.date", "свидание", "date", TransactionKind::Expense),
        ("task.kids", "игрушки", "toys", TransactionKind::Expense),
    ];
    let tasks = &GuideCatalog::tutorial().tasks;
    for (id, russian, english, kind) in lines {
        let task = tasks.iter().find(|t| t.id == id).unwrap();
        for text in [russian, english] {
            let facts = GuideFacts { operations: vec![GuideOperation::new(text, 1).kind(kind)], ..Default::default() };
            assert!(task.done.is_met(&facts), "{id}: «{text}»");
        }
        let coffee =
            GuideFacts { operations: vec![GuideOperation::new("кофе", 1).kind(kind)], ..Default::default() };
        assert!(!task.done.is_met(&coffee), "{id}");
    }
    let client = tasks.iter().find(|t| t.id == "task.client").unwrap();
    assert!(
        !client
            .done
            .is_met(&GuideFacts { operations: vec![GuideOperation::new("заказчик", 1)], ..Default::default() }),
        "a payment from a client is income, not an expense"
    );
}

#[test]
fn theAnswersAreDoneByWhatTheyAdd() {
    let tasks = &GuideCatalog::tutorial().tasks;
    let find = |id: &str| tasks.iter().find(|t| t.id == id).unwrap();
    let (loan, cushion, cashback) = (find("task.loan"), find("task.cushion"), find("task.cashback"));
    assert!(loan.done.is_met(&GuideFacts { debts_added: 1, ..Default::default() }));
    assert!(!loan.done.is_met(&GuideFacts { goals_added: 1, ..Default::default() }));
    assert!(cushion.done.is_met(&GuideFacts { goals_added: 1, ..Default::default() }));
    assert!(cashback.done.is_met(&GuideFacts { cashback_rules_added: 1, ..Default::default() }));
}

#[test]
fn theNamesOfTheStarterSetAreRead() {
    let profile = GuideProfile::with_names(["kids", "student", "pirate"], true, false, false, true);
    assert_eq!(profile.lifestyles, BTreeSet::from([GuideLifestyle::Kids, GuideLifestyle::Student]));
    assert!(profile.has(GuideTrait::Loans) && profile.has(GuideTrait::Cushion) && !profile.has(GuideTrait::Cashback));
}

#[test]
fn theAudienceOfATask() {
    let kids = lifestyles(&[GuideLifestyle::Kids]);
    assert!(GuideAudience::Everyone.includes(None));
    assert!(GuideAudience::Everyone.includes(Some(&kids)));
    assert!(GuideAudience::Only(GuideTrait::Lifestyle(GuideLifestyle::Kids)).includes(Some(&kids)));
    assert!(!GuideAudience::Only(GuideTrait::Lifestyle(GuideLifestyle::Kids)).includes(None));
    assert!(GuideAudience::UnlessNot(GuideTrait::Subscriptions).includes(None));
    assert!(!GuideAudience::UnlessNot(GuideTrait::Subscriptions).includes(Some(&kids)));
}

/// The set is remembered with the rest of the memory and survives «Начать заново»; a memory written
/// before the set was remembered still reads, without one.
#[test]
fn theMemoryKeepsTheSet() {
    let set = GuideProfile { has_loans: true, ..lifestyles(&[GuideLifestyle::Working]) };
    let mut progress = GuideProgress {
        tasks_done: BTreeSet::from(["task.coffee".into()]),
        profile: Some(set.clone()),
        ..Default::default()
    };
    assert_eq!(GuideProgress::decoded(progress.encoded().as_bytes()).as_ref(), Some(&progress));
    progress.restart_tutorial();
    assert_eq!(progress.profile.as_ref(), Some(&set));
    assert!(progress.tutorial_tasks().iter().any(|t| t.id == "task.lunch"));

    let older = br#"{"firstLaunchShown":true,"whatsNewSeen":"1.4","tasksDone":[],"events":[],"tipsOff":false}"#;
    let read = GuideProgress::decoded(older).unwrap();
    assert_eq!(read.profile, None);
    assert_eq!(read.tutorial_tasks().into_iter().map(|t| t.id).collect::<Vec<_>>(), GENERAL);
}

/// A done task of another set does not count towards this one's «N из M».
#[test]
fn theProgressCountsTheTasksOfTheSet() {
    let mut progress = GuideProgress { profile: Some(lifestyles(&[GuideLifestyle::Student])), ..Default::default() };
    let tasks = progress.tutorial_tasks();
    progress.record(
        &GuideFacts {
            operations: vec![GuideOperation::new("учебник", 1), GuideOperation::new("обед", 1)],
            ..Default::default()
        },
        &tasks,
    );
    assert_eq!(progress.tasks_done, BTreeSet::from(["task.textbook".into()]));
    assert_eq!(progress.progress(&progress.tutorial_tasks()), (1, progress.tutorial_tasks().len()));
}
