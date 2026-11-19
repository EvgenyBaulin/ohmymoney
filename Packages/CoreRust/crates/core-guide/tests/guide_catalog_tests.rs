//! Port of CoreGuideTests/GuideCatalogTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_guide::*;
use core_kit::CurrencyCode;
use core_kit::model::TransactionKind;

fn all_cards() -> Vec<GuideCard> {
    GuideCatalog::scenarios().into_iter().flat_map(|s| s.cards).collect()
}

fn all_tasks() -> Vec<GuideTask> {
    GuideCatalog::scenarios().into_iter().flat_map(|s| s.tasks).collect()
}

fn due(progress: &GuideProgress, current: &str) -> Vec<String> {
    progress.whats_new_due(current, GuideCatalog::whats_new()).iter().map(GuideScenario::id).collect()
}

fn seen(version: &str) -> GuideProgress {
    GuideProgress { first_launch_shown: true, whats_new_seen: Some(version.into()), ..Default::default() }
}

fn card_ids(scenario: &GuideScenario) -> Vec<&str> {
    scenario.cards.iter().map(|c| c.id.as_str()).collect()
}

#[test]
fn everyTextHasBothLanguages() {
    for card in all_cards() {
        assert!(card.title.is_complete() && card.body.is_complete(), "{}", card.id);
    }
    for task in all_tasks() {
        assert!(task.title.is_complete(), "{}", task.id);
        for hint in &task.hints {
            assert!(hint.text.is_complete(), "{}", task.id);
            assert!(hint.gesture.as_ref().is_none_or(GuideText::is_complete), "{}", task.id);
        }
    }
}

#[test]
fn everyTaskSaysWhereToPress() {
    for task in all_tasks() {
        assert!(!task.hints.is_empty(), "{}", task.id);
        assert!(task.hints.iter().all(|h| !h.target.is_empty()), "{}", task.id);
    }
}

#[test]
fn idsAreUnique() {
    let ids: Vec<String> = all_cards().into_iter().map(|c| c.id).chain(all_tasks().into_iter().map(|t| t.id)).collect();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
    let scenarios = GuideCatalog::scenarios();
    assert_eq!(scenarios.iter().map(GuideScenario::id).collect::<BTreeSet<_>>().len(), scenarios.len());
}

#[test]
fn theFirstLaunchIsFiveToSevenShortCards() {
    let cards = &GuideCatalog::first_launch().cards;
    assert!((5..=7).contains(&cards.len()));
    assert!(cards.iter().all(|c| (10..=15).contains(&c.seconds) && !c.symbol.is_empty()));
}

/// Every version from 1.4 on has at least one card of «Что нового».
#[test]
fn everyVersionFromOnePointFourHasWhatsNew() {
    let versions: Vec<GuideVersion> = GuideCatalog::whats_new()
        .iter()
        .filter_map(|s| match s.kind {
            GuideScenarioKind::WhatsNew(version) => Some(version),
            _ => None,
        })
        .collect();
    assert!(versions.contains(&GuideVersion::new(1, 4)));
    assert!(GuideCatalog::whats_new().iter().all(|s| !s.cards.is_empty()));
}

/// «Что нового в 1.6»: the education loan with its grace period and tranches, deposits and
/// savings accounts with their interest, and the interest in the account forecast.
#[test]
fn whatsNewOfOnePointSixTellsOfLoansAndDeposits() {
    let scenario = GuideCatalog::whats_new_16();
    assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(1, 6)));
    assert_eq!(scenario.id(), "whatsNew.1.6");
    assert!((3..=4).contains(&scenario.cards.len()));
    assert_eq!(card_ids(scenario), ["new16.educationLoan", "new16.tranche", "new16.deposits", "new16.forecast"]);
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.id.starts_with("new16.")));
    assert_eq!(due(&seen("1.5.0"), "1.6.0"), ["whatsNew.1.6"]);
}

/// «Что нового в 1.7»: the capital on its own screen (⌘5), the safety cushion and the cushion
/// goal with the switch of the free sum.
#[test]
fn whatsNewOfOnePointSevenTellsOfTheCapitalAndTheCushion() {
    let scenario = GuideCatalog::whats_new_17();
    assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(1, 7)));
    assert_eq!(scenario.id(), "whatsNew.1.7");
    assert!((3..=4).contains(&scenario.cards.len()));
    assert_eq!(card_ids(scenario), ["new17.capital", "new17.assets", "new17.cushion", "new17.cushionGoal"]);
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.id.starts_with("new17.")));
    let capital = scenario.cards.first().unwrap();
    assert!(capital.body.russian.contains("⌘5") && capital.body.english.contains("⌘5"));
    let goal = scenario.cards.last().unwrap();
    assert!(goal.body.russian.contains("Не считать подушку в свободной сумме"));
    assert_eq!(due(&seen("1.6.0"), "1.7.0"), ["whatsNew.1.7"]);
    assert_eq!(due(&seen("1.5.2"), "1.7.0"), ["whatsNew.1.6", "whatsNew.1.7"]);
}

/// «Что нового в 1.8»: Overview in groups with «Почему так», the shorter Planning, the lock
/// password, and windows without tabs with the lit-up tutorial.
#[test]
fn whatsNewOfOnePointEightTellsOfTheOverviewThePlanningAndTheLock() {
    let scenario = GuideCatalog::whats_new_18();
    assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(1, 8)));
    assert_eq!(scenario.id(), "whatsNew.1.8");
    assert_eq!(
        card_ids(scenario),
        ["new18.overview", "new18.why", "new18.planning", "new18.password", "new18.windows"]
    );
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.id.starts_with("new18.")));
    assert_eq!(due(&seen("1.7.0"), "1.8.0"), ["whatsNew.1.8"]);
}

/// «Что нового в 1.9»: six cards — instalments, the credit card, early repayment, the allocation
/// of the salary, self-employment and what became easier.
#[test]
fn whatsNewOfOnePointNineTellsOfCreditAllocationAndSelfEmployment() {
    let scenario = GuideCatalog::whats_new_19();
    assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(1, 9)));
    assert_eq!(scenario.id(), "whatsNew.1.9");
    assert_eq!(
        card_ids(scenario),
        [
            "new19.instalments",
            "new19.creditCard",
            "new19.prepay",
            "new19.allocation",
            "new19.selfEmployed",
            "new19.easier",
        ]
    );
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.id.starts_with("new19.")));
    assert!(scenario.cards.iter().all(|c| c.title.is_complete() && c.body.is_complete()));
    let easier = scenario.cards.iter().find(|c| c.id == "new19.easier").unwrap();
    assert!(easier.body.russian.contains("«Операции» вместо «Трат»"));
    assert_eq!(easier.target.as_deref(), Some(guide_targets::SIDEBAR_OPERATIONS));
    let card = scenario.cards.iter().find(|c| c.id == "new19.creditCard").unwrap();
    assert!(card.body.russian.contains("25 дней"));
    assert!(GuideCatalog::whats_new().iter().any(|s| s.id() == scenario.id()));
}

/// «Что нового в 1.10»: the name, the days of «Операции», paying for others and the fixes.
#[test]
fn whatsNewOfOnePointTenTellsOfTheNameAndTheFixes() {
    let scenario = GuideCatalog::whats_new_110();
    assert_eq!(scenario.id(), "whatsNew.1.10");
    assert_eq!(card_ids(scenario), ["new110.name", "new110.byDay", "new110.forOthers", "new110.fixes"]);
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.title.is_complete()));
    assert!(scenario.cards.iter().all(|c| c.body.is_complete()));
    assert!(GuideCatalog::whats_new().iter().any(|s| s.id() == scenario.id()));
}

/// «Что нового в 1.11»: the what-if window, the saved scenarios and the order of the goals.
#[test]
fn whatsNewOfOnePointElevenTellsOfTheWhatIfWindow() {
    let scenario = GuideCatalog::whats_new_111();
    assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(1, 11)));
    assert_eq!(scenario.id(), "whatsNew.1.11");
    assert_eq!(card_ids(scenario), ["new111.whatIf", "new111.scenarios", "new111.goalOrder"]);
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.title.is_complete()));
    assert!(scenario.cards.iter().all(|c| c.body.is_complete()));
    assert!(GuideCatalog::whats_new().iter().any(|s| s.id() == scenario.id()));
}

/// «Что нового в 1.12»: the names of the copies, the copy of the day with a readable version, the
/// thinning and the check of the database.
#[test]
fn whatsNewOfOnePointTwelveTellsOfTheBackups() {
    let scenario = GuideCatalog::whats_new_112();
    assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(1, 12)));
    assert_eq!(scenario.id(), "whatsNew.1.12");
    assert_eq!(card_ids(scenario), ["new112.names", "new112.readable", "new112.thinning", "new112.check"]);
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.id.starts_with("new112.")));
    assert!(scenario.cards.iter().all(|c| c.title.is_complete() && c.body.is_complete()));
    let readable = scenario.cards.iter().find(|c| c.id == "new112.readable").unwrap();
    assert!(readable.body.russian.contains("только база") && readable.body.english.contains("only the database"));
    assert!(GuideCatalog::whats_new().iter().any(|s| s.id() == scenario.id()));
}

/// «Что нового в 1.13»: the trip strip, the summary of a trip, the cards abroad and the
/// exchange-rate difference — the latest version of 1.x.
#[test]
fn whatsNewOfOnePointThirteenTellsOfTheTrips() {
    let scenario = GuideCatalog::whats_new_113();
    assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(1, 13)));
    assert_eq!(scenario.id(), "whatsNew.1.13");
    assert_eq!(card_ids(scenario), ["new113.trip", "new113.summary", "new113.rate"]);
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.title.is_complete()));
    assert!(scenario.cards.iter().all(|c| c.body.is_complete()));
    let index = GuideCatalog::whats_new().iter().position(|s| s.id() == scenario.id()).unwrap();
    assert!(GuideCatalog::whats_new()[index + 1..].iter().all(|s| match s.kind {
        GuideScenarioKind::WhatsNew(version) => version.major >= 2,
        _ => false,
    }));
    // 1.12 and 1.13 came out as one build, so a database of 1.11 is told of both.
    let mut progress = seen("1.11.0");
    assert_eq!(due(&progress, "1.13.0"), ["whatsNew.1.12", "whatsNew.1.13"]);
    progress.whats_new_seen = Some("1.12.0".into());
    assert_eq!(due(&progress, "1.13.0"), ["whatsNew.1.13"]);
    progress.whats_new_seen = Some("1.13.0".into());
    assert!(due(&progress, "1.13.0").is_empty());
}

/// A database of 1.11 gets «Что нового в 1.12» once, after the card of 1.11.
#[test]
fn whatsNewOfOnePointTwelveIsShownOnceToADatabaseOfOnePointEleven() {
    let mut progress = seen("1.11.0");
    assert_eq!(due(&progress, "1.12.0"), ["whatsNew.1.12"]);
    progress.whats_new_seen = Some("1.12.0".into());
    assert!(due(&progress, "1.12.0").is_empty());
}

/// A database of 1.8 gets «Что нового в 1.9» once.
#[test]
fn whatsNewOfOnePointNineIsShownOnceToADatabaseOfOnePointEight() {
    let mut progress = seen("1.8.1");
    assert_eq!(due(&progress, "1.9.0"), ["whatsNew.1.9"]);
    progress.whats_new_seen = Some("1.9.0".into());
    assert!(due(&progress, "1.9.0").is_empty());
    assert!(due(&progress, "1.9.2").is_empty());
    assert_eq!(due(&seen("1.7.0"), "1.9.0"), ["whatsNew.1.8", "whatsNew.1.9"]);
}

#[test]
fn theTutorialHasTheTasksOfTheRelease() {
    let ids: BTreeSet<&str> = GuideCatalog::tutorial().tasks.iter().map(|t| t.id.as_str()).collect();
    for id in [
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
    ] {
        assert!(ids.contains(id), "{id}");
    }
}

/// No task is done on empty facts — nothing was done yet.
#[test]
fn noTaskIsDoneOnNothing() {
    for task in all_tasks() {
        assert!(!task.done.is_met(&GuideFacts::default()), "{}", task.id);
    }
}

/// Every task is found done by the facts its own action leaves.
#[test]
fn everyTaskIsFoundDoneByItsAction() {
    let facts = GuideFacts {
        events: GuideEvent::ALL.iter().map(|e| e.to_string()).collect(),
        operations: vec![
            GuideOperation::new("Кофе у дома", 3_000_000),
            GuideOperation::new("ужин", 12_000_000).for_somebody_else(true),
            GuideOperation::new("учебник", 8_000_000),
            GuideOperation::new("обед", 4_500_000),
            GuideOperation::new("заказчик", 200_000_000).kind(TransactionKind::Income),
            GuideOperation::new("помощь маме", 30_000_000),
            GuideOperation::new("свидание", 25_000_000),
            GuideOperation::new("игрушки", 15_000_000),
        ],
        scheduled_payments_added: 1,
        counts_made: 1,
        transfers_added: 1,
        debts_added: 1,
        goals_added: 1,
        cashback_rules_added: 1,
    };
    for task in all_tasks() {
        assert!(task.done.is_met(&facts), "{}", task.id);
    }
}

fn operations(list: Vec<GuideOperation>) -> GuideFacts {
    GuideFacts { operations: list, ..Default::default() }
}

#[test]
fn coffeeNeedsTheWordsAndTheAmountInRubles() {
    let coffee = GuideCondition::Operation { words: "кофе".into(), amount_e4: Some(3_000_000) };
    assert!(coffee.is_met(&operations(vec![GuideOperation::new("КОФЕ", 3_000_000)])));
    assert!(!coffee.is_met(&operations(vec![GuideOperation::new("кофе", 2_500_000)])));
    assert!(!coffee.is_met(&operations(vec![GuideOperation::new("чай", 3_000_000)])));
    assert!(!coffee.is_met(&operations(vec![GuideOperation::new("кофе", 3_000_000).currency(CurrencyCode::usd())])));
    assert!(!coffee.is_met(&operations(vec![GuideOperation::new("кофе", 3_000_000).kind(TransactionKind::Income)])));
}

#[test]
fn yoIsReadAsYe() {
    let condition = GuideCondition::Operation { words: "ёлка".into(), amount_e4: None };
    assert!(condition.is_met(&operations(vec![GuideOperation::new("елка", 1)])));
}

#[test]
fn theFirstLaunchIsDueOnceOnAnEmptyDatabase() {
    let mut progress = GuideProgress::starting(false);
    assert!(progress.first_launch_due());
    progress.first_launch_was_shown("1.4.0");
    assert!(!progress.first_launch_due());
    assert!(due(&progress, "1.4.0").is_empty());
}

#[test]
fn anOwnerOfOnePointThreeGetsWhatsNewOnce() {
    let mut progress = GuideProgress::starting(true);
    assert!(!progress.first_launch_due());
    assert_eq!(due(&progress, "1.4.0"), ["whatsNew.1.4"]);
    progress.whats_new_seen = Some("1.4.0".into());
    assert!(due(&progress, "1.4.0").is_empty());
    assert!(due(&progress, "1.4.3").is_empty());
}

#[test]
fn severalVersionsAreShownOldestFirst() {
    let progress = seen("1.3.2");
    assert_eq!(
        due(&progress, "1.10.0"),
        [
            "whatsNew.1.4",
            "whatsNew.1.5",
            "whatsNew.1.6",
            "whatsNew.1.7",
            "whatsNew.1.8",
            "whatsNew.1.9",
            "whatsNew.1.10"
        ]
    );
    assert_eq!(due(&progress, "1.4.1").len(), 1);
}

#[test]
fn tasksStayDoneAndRestartForgetsThem() {
    let mut progress = GuideProgress::default();
    let tasks = &GuideCatalog::tutorial().tasks;
    progress.events.insert(GuideEvent::OPERATIONS_OPENED.into());
    let fresh = progress.record(&operations(vec![GuideOperation::new("кофе", 3_000_000)]), tasks);
    assert_eq!(
        fresh.into_iter().collect::<BTreeSet<_>>(),
        BTreeSet::from(["task.coffee".into(), "task.spending".into()])
    );
    assert!(progress.record(&GuideFacts::default(), tasks).is_empty(), "done stays done, not twice");
    assert_eq!(progress.progress(tasks), (2, tasks.len()));
    progress.restart_tutorial();
    assert_eq!(progress.progress(tasks).0, 0);
}

#[test]
fn versionsAreRead() {
    assert_eq!(GuideVersion::parse("1.4.0"), Some(GuideVersion::new(1, 4)));
    assert_eq!(GuideVersion::parse("v1.10"), Some(GuideVersion::new(1, 10)));
    assert!(GuideVersion::parse("1.10.0").unwrap() > GuideVersion::parse("1.9.9").unwrap());
    assert_eq!(GuideVersion::parse("1"), None);
    assert_eq!(GuideVersion::parse("abc"), None);
}

#[test]
fn progressSurvivesCoding() {
    let progress = GuideProgress {
        first_launch_shown: true,
        whats_new_seen: Some("1.4.0".into()),
        tasks_done: BTreeSet::from(["task.coffee".into()]),
        events: BTreeSet::from([GuideEvent::SEARCHED.into()]),
        tips_off: true,
        profile: None,
    };
    assert_eq!(GuideProgress::decoded(progress.encoded().as_bytes()), Some(progress));
}

/// «Что нового в 2.7»: Shortcuts and AppleScript, the notifications, Spotlight and the Focus, the
/// windows — told to a database that saw 1.13.
#[test]
fn whatsNewOfTwoPointSevenTellsOfTheMac() {
    let scenario = GuideCatalog::whats_new_27();
    assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(2, 7)));
    assert_eq!(scenario.id(), "whatsNew.2.7");
    assert_eq!(card_ids(scenario), ["new27.shortcuts", "new27.notifications", "new27.spotlight", "new27.windows"]);
    assert!(scenario.cards.iter().all(|c| !c.symbol.is_empty() && c.title.is_complete()));
    assert!(scenario.cards.iter().all(|c| c.body.is_complete()));
    let all = GuideCatalog::whats_new();
    assert_eq!(all[all.len() - 5].id(), scenario.id());
    assert_eq!(due(&seen("1.13.0"), "2.7.0"), ["whatsNew.2.7"]);
    assert!(due(&seen("1.13.0"), "2.6.1").is_empty());
}
