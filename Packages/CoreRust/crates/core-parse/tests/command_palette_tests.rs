//! ⌘K: what a typed word finds, in what order, and the five last commands.
#![allow(non_snake_case)]

use std::collections::HashSet;
use std::sync::LazyLock;

use core_kit::Uuid;
use core_parse::command_palette::*;

struct Ids {
    sber: Uuid,
    tbank: Uuid,
    dark: Uuid,
    latin: Uuid,
    car_loan: Uuid,
    goal: Uuid,
    category: Uuid,
    person: Uuid,
}

static IDS: LazyLock<Ids> = LazyLock::new(|| Ids {
    sber: Uuid::new_v4(),
    tbank: Uuid::new_v4(),
    dark: Uuid::new_v4(),
    latin: Uuid::new_v4(),
    car_loan: Uuid::new_v4(),
    goal: Uuid::new_v4(),
    category: Uuid::new_v4(),
    person: Uuid::new_v4(),
});

fn named(id: Uuid, name: &str) -> PaletteNamed {
    PaletteNamed { id, name: name.into() }
}

static ENTRIES: LazyLock<Vec<PaletteEntry>> = LazyLock::new(|| {
    PaletteCatalog::entries(&PaletteSource {
        accounts: vec![
            named(IDS.sber, "Сбер"),
            named(IDS.tbank, "Т-Банк"),
            named(IDS.dark, "Тёмный счёт"),
            named(IDS.latin, "Sber Cash"),
        ],
        debts: vec![named(IDS.car_loan, "Автокредит")],
        goals: vec![named(IDS.goal, "Отпуск")],
        categories: vec![named(IDS.category, "Такси")],
        people: vec![named(IDS.person, "Маша")],
    })
});

fn ids_with(query: &str, recents: &PaletteRecents) -> Vec<String> {
    CommandPalette::search(query, &ENTRIES, recents, CommandPalette::DEFAULT_LIMIT).into_iter().map(|e| e.id).collect()
}

fn ids(query: &str) -> Vec<String> {
    ids_with(query, &PaletteRecents::default())
}

fn id(prefix: &str, subject: Uuid) -> String {
    format!("{prefix}.{}", subject.uuid_string())
}

#[test]
fn anAccountHasThreeLines() {
    let found = ids("сбер");
    assert!(found.contains(&id("account.open", IDS.sber)));
    assert!(found.contains(&id("account.reconcile", IDS.sber)));
    assert!(found.contains(&id("account.transfer", IDS.sber)));
    assert!(!found.iter().any(|f| f.ends_with(&IDS.tbank.uuid_string())));
}

#[test]
fn theTitlesAreTheOnesTheOwnerSees() {
    let open = ENTRIES.iter().find(|e| e.id == id("account.open", IDS.sber)).unwrap();
    assert_eq!(open.search_titles, vec!["Открыть счёт Сбер", "Open account Сбер"]);
    assert_eq!(open.argument.as_deref(), Some("Сбер"));
    assert_eq!(open.title_key, "palette.account.open");
    let reconcile = ENTRIES.iter().find(|e| e.id == id("account.reconcile", IDS.sber)).unwrap();
    assert_eq!(reconcile.search_titles.first().map(String::as_str), Some("Сверить Сбер…"));
}

#[test]
fn caseDoesNotMatter() {
    assert_eq!(ids("перевод со сбера").first(), Some(&id("account.transfer", IDS.sber)));
}

#[test]
fn englishWords() {
    assert_eq!(ids("reconcile sber").first(), Some(&id("account.reconcile", IDS.latin)));
    assert_eq!(ids("new debt").first().map(String::as_str), Some("command.newDebt"));
    assert_eq!(ids("Новый долг").first().map(String::as_str), Some("command.newDebt"));
}

#[test]
fn caseAndYoDoNotMatter() {
    assert!(ids("ТЕМНЫЙ").contains(&id("account.open", IDS.dark)));
    assert_eq!(ids("тёмный"), ids("темный"));
}

#[test]
fn prefixesAndOrder() {
    assert_eq!(ids("нов дол").first().map(String::as_str), Some("command.newDebt"));
    assert!(ids("долг новый").contains(&"command.newDebt".to_string()));
    assert_eq!(ids("кален").first().map(String::as_str), Some("screen.calendar"));
}

#[test]
fn noMatch() {
    assert!(ids("йцукенгшщзх").is_empty());
}

#[test]
fn commandsBeforeThings() {
    let found = ids("долг");
    let command = found.iter().position(|f| f == "command.newDebt").unwrap();
    let screen = found.iter().position(|f| f == "screen.debts").unwrap();
    let thing = found.iter().position(|f| *f == id("debt.open", IDS.car_loan)).unwrap();
    assert!(command < screen && command < thing);
    assert_eq!(ids("автокредит"), vec![id("debt.open", IDS.car_loan)]);
}

#[test]
fn theThingsToOpen() {
    assert_eq!(ids("отпуск"), vec![id("goal.open", IDS.goal)]);
    assert_eq!(ids("маша"), vec![id("person.open", IDS.person)]);
    assert_eq!(ids("категорию такси"), vec![id("category.open", IDS.category)]);
    // Only accounts, debts, goals, categories and people get lines of their own.
    let kinds: HashSet<PaletteKind> = ENTRIES.iter().map(|e| e.kind).collect();
    assert_eq!(kinds, PaletteKind::ALL.iter().copied().collect());
    assert_eq!(ENTRIES.iter().map(|e| e.id.clone()).collect::<HashSet<_>>().len(), ENTRIES.len());
}

#[test]
fn everyCommandIsAMenuItem() {
    let fixed = PaletteCatalog::fixed_entries();
    let commands: HashSet<String> =
        fixed.iter().filter(|e| e.kind == PaletteKind::Command).map(|e| e.id.clone()).collect();
    assert!(!PaletteCatalog::menu_command_ids().is_empty());
    assert_eq!(PaletteCatalog::menu_command_ids().into_iter().collect::<HashSet<_>>(), commands);
    assert!(fixed.iter().all(|e| e.search_titles.len() == 2));
}

// MARK: Recents

#[test]
fn emptyQueryShowsRecents() {
    let recents = PaletteRecents::default().recording("command.newDebt").recording("screen.capital");
    let found = ids_with("", &recents);
    assert_eq!(found[..2], ["screen.capital".to_string(), "command.newDebt".to_string()]);
    assert_eq!(found.iter().filter(|f| *f == "command.newDebt").count(), 1);
    assert!(found.iter().all(|f| !f.starts_with("account.")));
}

#[test]
fn recentsKeepFive() {
    let mut recents = PaletteRecents::default();
    for index in 1..=7 {
        recents = recents.recording(&format!("command.{index}"));
    }
    assert_eq!(recents.ids(), ["command.7", "command.6", "command.5", "command.4", "command.3"]);
    recents = recents.recording("command.5");
    assert_eq!(recents.ids(), ["command.5", "command.7", "command.6", "command.4", "command.3"]);
}

#[test]
fn recentsForgetWhatIsGone() {
    let gone = id("account.open", Uuid::new_v4());
    let recents = PaletteRecents::new(vec![gone.clone(), "command.newDebt".into()]).keeping(&ENTRIES);
    assert_eq!(recents.ids(), ["command.newDebt"]);
    assert!(!ids_with("", &PaletteRecents::new(vec![gone.clone()])).contains(&gone));
}

#[test]
fn aRecentOneRanksHigher() {
    assert_eq!(ids("нов").first().map(String::as_str), Some("command.newOperation"));
    let recents = PaletteRecents::default().recording("command.newGoal");
    assert_eq!(ids_with("нов", &recents).first().map(String::as_str), Some("command.newGoal"));
}

#[test]
fn recentsRoundTrip() {
    let recents = PaletteRecents::default().recording("a").recording("b");
    assert_eq!(PaletteRecents::from_json(Some(&recents.json())), recents);
    assert_eq!(PaletteRecents::from_json(Some("не json")), PaletteRecents::default());
    assert_eq!(PaletteRecents::from_json(None), PaletteRecents::default());
    assert_eq!(PaletteRecents::SETTINGS_KEY, "palette.recent");
}

#[test]
fn anIndexAgreesWithTheList() {
    let index = PaletteIndex::new(ENTRIES.clone());
    let recents = PaletteRecents::default().recording("screen.capital");
    for query in ["", "сбер", "нов", "долг", "reconcile", "ё", "йцук"] {
        assert_eq!(
            CommandPalette::search_index(query, &index, &recents, CommandPalette::DEFAULT_LIMIT),
            CommandPalette::search(query, &ENTRIES, &recents, CommandPalette::DEFAULT_LIMIT),
            "«{query}»"
        );
    }
}

#[test]
fn theLimit() {
    assert!(CommandPalette::search("о", &ENTRIES, &PaletteRecents::default(), 3).len() <= 3);
}
