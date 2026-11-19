//! The command palette: commands, screens and the owner's own accounts, debts, goals,
//! categories and people, found by any words of their Russian or English title.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use core_kit::Uuid;
use core_kit::kit::text;

use crate::questions::{QuestionResolver, QuestionWords};

core_kit::string_enum! {
    pub enum PaletteKind {
        Command = "command",
        Screen = "screen",
        Account = "account",
        Debt = "debt",
        Goal = "goal",
        Category = "category",
        Person = "person",
    }
}

impl PaletteKind {
    pub(crate) fn weight(self) -> i64 {
        match self {
            Self::Command => 30,
            Self::Screen => 20,
            Self::Account => 14,
            Self::Debt | Self::Goal => 12,
            Self::Category | Self::Person => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteEntry {
    pub id: String,
    pub kind: PaletteKind,
    pub title_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argument: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<Uuid>,
    pub search_titles: Vec<String>,
}

impl PaletteEntry {
    pub fn new(id: &str, kind: PaletteKind, title_key: &str, search_titles: Vec<String>) -> Self {
        PaletteEntry {
            id: id.into(),
            kind,
            title_key: title_key.into(),
            argument: None,
            subject_id: None,
            search_titles,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PaletteNamed {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct PaletteSource {
    pub accounts: Vec<PaletteNamed>,
    pub debts: Vec<PaletteNamed>,
    pub goals: Vec<PaletteNamed>,
    pub categories: Vec<PaletteNamed>,
    pub people: Vec<PaletteNamed>,
}

struct Fixed {
    id: &'static str,
    kind: PaletteKind,
    russian: &'static str,
    english: &'static str,
}

const FIXED: &[Fixed] = &[
    Fixed {
        id: "command.newOperation",
        kind: PaletteKind::Command,
        russian: "Новая операция",
        english: "New operation",
    },
    Fixed { id: "command.newDebt", kind: PaletteKind::Command, russian: "Новый долг", english: "New debt" },
    Fixed { id: "command.newGoal", kind: PaletteKind::Command, russian: "Новая цель", english: "New goal" },
    Fixed {
        id: "command.newTransfer",
        kind: PaletteKind::Command,
        russian: "Перевод между счетами",
        english: "Transfer between accounts",
    },
    Fixed {
        id: "command.reconcile",
        kind: PaletteKind::Command,
        russian: "Сверка счёта",
        english: "Reconcile an account",
    },
    Fixed {
        id: "command.askQuestion",
        kind: PaletteKind::Command,
        russian: "Задать вопрос о своих данных",
        english: "Ask about my data",
    },
    Fixed {
        id: "command.recompute", kind: PaletteKind::Command, russian: "Пересчитать", english: "Recompute"
    },
    Fixed { id: "command.export", kind: PaletteKind::Command, russian: "Экспорт", english: "Export" },
    Fixed {
        id: "command.checkForUpdates",
        kind: PaletteKind::Command,
        russian: "Проверить обновления",
        english: "Check for updates",
    },
    Fixed {
        id: "command.openSettings",
        kind: PaletteKind::Command,
        russian: "Открыть настройки",
        english: "Open settings",
    },
    Fixed { id: "screen.overview", kind: PaletteKind::Screen, russian: "Обзор", english: "Overview" },
    Fixed { id: "screen.operations", kind: PaletteKind::Screen, russian: "Операции", english: "Operations" },
    Fixed { id: "screen.calendar", kind: PaletteKind::Screen, russian: "Календарь", english: "Calendar" },
    Fixed { id: "screen.capital", kind: PaletteKind::Screen, russian: "Капитал", english: "Capital" },
    Fixed {
        id: "screen.planning", kind: PaletteKind::Screen, russian: "Планирование", english: "Planning"
    },
    Fixed { id: "screen.debts", kind: PaletteKind::Screen, russian: "Долги", english: "Debts" },
    Fixed { id: "screen.analytics", kind: PaletteKind::Screen, russian: "Аналитика", english: "Analytics" },
    Fixed { id: "screen.reports", kind: PaletteKind::Screen, russian: "Отчёты", english: "Reports" },
];

pub struct PaletteCatalog;

impl PaletteCatalog {
    pub fn fixed_entries() -> Vec<PaletteEntry> {
        FIXED
            .iter()
            .map(|f| {
                PaletteEntry::new(
                    f.id,
                    f.kind,
                    &format!("palette.{}", f.id),
                    vec![f.russian.to_string(), f.english.to_string()],
                )
            })
            .collect()
    }

    /// The commands the app menu also has.
    pub fn menu_command_ids() -> Vec<String> {
        FIXED.iter().filter(|f| f.kind == PaletteKind::Command).map(|f| f.id.to_string()).collect()
    }

    pub fn entries(source: &PaletteSource) -> Vec<PaletteEntry> {
        let mut entries = Self::fixed_entries();
        let mut add = |items: &[PaletteNamed], kind: PaletteKind, verb: &str, russian: &str, english: &str| {
            for item in items {
                entries.push(PaletteEntry {
                    id: format!("{}.{verb}.{}", kind.raw_value(), item.id.uuid_string()),
                    kind,
                    title_key: format!("palette.{}.{verb}", kind.raw_value()),
                    argument: Some(item.name.clone()),
                    subject_id: Some(item.id),
                    search_titles: vec![russian.replace("%@", &item.name), english.replace("%@", &item.name)],
                });
            }
        };
        add(&source.accounts, PaletteKind::Account, "open", "Открыть счёт %@", "Open account %@");
        add(&source.accounts, PaletteKind::Account, "reconcile", "Сверить %@…", "Reconcile %@…");
        add(&source.accounts, PaletteKind::Account, "transfer", "Перевод со счёта %@…", "Transfer from %@…");
        add(&source.debts, PaletteKind::Debt, "open", "Открыть долг %@", "Open debt %@");
        add(&source.goals, PaletteKind::Goal, "open", "Открыть цель %@", "Open goal %@");
        add(&source.categories, PaletteKind::Category, "open", "Открыть категорию %@", "Open category %@");
        add(&source.people, PaletteKind::Person, "open", "Открыть человека %@", "Open person %@");
        entries
    }
}

/// The last entries chosen, newest first, each once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PaletteRecents {
    ids: Vec<String>,
}

impl PaletteRecents {
    pub const LIMIT: usize = 5;
    pub const SETTINGS_KEY: &'static str = "palette.recent";

    pub fn new(ids: Vec<String>) -> Self {
        let mut seen = HashSet::new();
        PaletteRecents { ids: ids.into_iter().filter(|id| seen.insert(id.clone())).take(Self::LIMIT).collect() }
    }

    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    pub fn recording(&self, id: &str) -> PaletteRecents {
        let mut ids = vec![id.to_string()];
        ids.extend(self.ids.iter().cloned());
        Self::new(ids)
    }

    pub fn keeping(&self, entries: &[PaletteEntry]) -> PaletteRecents {
        let known: HashSet<&str> = entries.iter().map(|e| e.id.as_str()).collect();
        Self::new(self.ids.iter().filter(|id| known.contains(id.as_str())).cloned().collect())
    }

    pub fn json(&self) -> String {
        core_kit::kit::swift_json::sorted_text(self).unwrap_or_default()
    }

    pub fn from_json(json: Option<&str>) -> PaletteRecents {
        json.and_then(core_kit::kit::swift_json::read::<PaletteRecents>).map(|r| Self::new(r.ids)).unwrap_or_default()
    }
}

/// The entries with the words of their titles taken apart once.
#[derive(Debug, Clone)]
pub struct PaletteIndex {
    pub entries: Vec<PaletteEntry>,
    words: Vec<Vec<Vec<String>>>,
    positions: HashMap<String, usize>,
}

impl PaletteIndex {
    pub fn new(entries: Vec<PaletteEntry>) -> Self {
        let words =
            entries.iter().map(|e| e.search_titles.iter().map(|t| QuestionWords::tokens(t)).collect()).collect();
        let mut positions = HashMap::new();
        for (index, entry) in entries.iter().enumerate() {
            positions.entry(entry.id.clone()).or_insert(index);
        }
        PaletteIndex { entries, words, positions }
    }

    fn entry(&self, id: &str) -> Option<&PaletteEntry> {
        self.positions.get(id).map(|i| &self.entries[*i])
    }
}

pub struct CommandPalette;

impl CommandPalette {
    pub const DEFAULT_LIMIT: usize = 30;

    pub fn search(query: &str, entries: &[PaletteEntry], recents: &PaletteRecents, limit: usize) -> Vec<PaletteEntry> {
        Self::search_index(query, &PaletteIndex::new(entries.to_vec()), recents, limit)
    }

    /// Without words: the recent entries, then the commands and screens. With words: every
    /// entry that has them all, by how well they fit, its kind and how recently it was chosen.
    pub fn search_index(
        query: &str,
        index: &PaletteIndex,
        recents: &PaletteRecents,
        limit: usize,
    ) -> Vec<PaletteEntry> {
        let tokens = QuestionWords::tokens(query);
        if tokens.is_empty() {
            let recent: Vec<&PaletteEntry> = recents.ids.iter().filter_map(|id| index.entry(id)).collect();
            let seen: HashSet<&str> = recent.iter().map(|e| e.id.as_str()).collect();
            let rest = index.entries.iter().filter(|e| {
                (e.kind == PaletteKind::Command || e.kind == PaletteKind::Screen) && !seen.contains(e.id.as_str())
            });
            return recent.into_iter().chain(rest).take(limit).cloned().collect();
        }
        let mut scored: Vec<(i64, &PaletteEntry)> = Vec::new();
        for (position, entry) in index.entries.iter().enumerate() {
            let Some(score) = Self::score(&tokens, &index.words[position]) else { continue };
            let mut total = score + entry.kind.weight();
            if let Some(recent) = recents.ids.iter().position(|id| *id == entry.id) {
                total += 25 - 3 * recent as i64;
            }
            scored.push((total, entry));
        }
        scored.sort_by(|left, right| {
            let title = |e: &PaletteEntry| e.search_titles.first().cloned().unwrap_or_default();
            right
                .0
                .cmp(&left.0)
                .then_with(|| title(left.1).cmp(&title(right.1)))
                .then_with(|| left.1.id.cmp(&right.1.id))
        });
        scored.into_iter().take(limit).map(|(_, e)| e.clone()).collect()
    }

    pub(crate) fn score(tokens: &[String], titles: &[Vec<String>]) -> Option<i64> {
        let mut best: Option<i64> = None;
        for words in titles {
            let mut total = 0;
            let mut last_position: isize = -1;
            let mut in_order = true;
            let mut matched_all = true;
            for token in tokens {
                let mut best_word: Option<(i64, isize)> = None;
                // Another form of a word begins with the same letter: only then is the costlier
                // comparison worth making.
                let long_token = text::count(token) >= 4;
                let first_scalar = token.chars().next();
                for (position, word) in words.iter().enumerate() {
                    let points = if word == token {
                        30
                    } else if word.as_bytes().starts_with(token.as_bytes()) {
                        20
                    } else if long_token
                        && word.chars().next() == first_scalar
                        && QuestionResolver::words_match(token, word)
                    {
                        15
                    } else {
                        continue;
                    };
                    if best_word.is_none_or(|b| points > b.0) {
                        best_word = Some((points, position as isize));
                    }
                }
                let Some((points, position)) = best_word else {
                    matched_all = false;
                    break;
                };
                total += points;
                if position < last_position {
                    in_order = false;
                }
                last_position = position;
            }
            if !matched_all {
                continue;
            }
            if in_order {
                total += 10;
            }
            // A title that is only what was typed beats a longer one that contains it.
            total -= (words.len() as i64 - tokens.len() as i64).max(0);
            if best.is_none_or(|b| total > b) {
                best = Some(total);
            }
        }
        best
    }
}
