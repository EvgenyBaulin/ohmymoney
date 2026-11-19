//! The guide is data: cards, scenarios and tasks with the condition that says a task is done.
//! The Mac shows them with SwiftUI; the iPhone, Windows and Android versions show the same data
//! their own way — gestures instead of keys — and nothing here knows how it is drawn.

use std::collections::BTreeSet;
use std::fmt;

use core_kit::CurrencyCode;
use core_kit::model::TransactionKind;

use crate::guide_profile::GuideAudience;
use crate::swift_text;

/// A text of the guide in both languages of the app.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct GuideText {
    pub russian: String,
    pub english: String,
}

impl GuideText {
    pub fn new(russian: &str, english: &str) -> GuideText {
        GuideText { russian: russian.to_string(), english: english.to_string() }
    }

    /// The text in the language of the interface: Russian for Russian, English for the rest.
    pub fn text(&self, russian: bool) -> &str {
        if russian { &self.russian } else { &self.english }
    }

    pub fn is_complete(&self) -> bool {
        !swift_text::trimmed(&self.russian).is_empty() && !swift_text::trimmed(&self.english).is_empty()
    }
}

/// One thought: a title, a sentence or two and a picture — an SF Symbol on the Mac — read in ten
/// to fifteen seconds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct GuideCard {
    pub id: String,
    pub title: GuideText,
    pub body: GuideText,
    /// An SF Symbol name; other platforms map it to their own picture.
    pub symbol: String,
    /// How long the card takes to read, in seconds.
    pub seconds: i64,
    /// The place on the screen the card speaks of, when it speaks of one: «Показать, где» darkens
    /// the window around it.
    pub target: Option<String>,
}

impl GuideCard {
    /// A card read in twelve seconds that points at nothing.
    pub fn new(id: &str, title: GuideText, body: GuideText, symbol: &str) -> GuideCard {
        GuideCard { id: id.to_string(), title, body, symbol: symbol.to_string(), seconds: 12, target: None }
    }
}

/// One step of where to press: the element the window is darkened around, what to do there, why,
/// the keys on a Mac and the gesture on a touch screen.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct GuideHint {
    /// The id the element marks itself with in the app. A place the app does not mark, or does
    /// not show now (a toolbar button, another window), gets the words alone, in the middle.
    pub target: String,
    /// What to press or type: one short sentence.
    pub text: GuideText,
    /// Why: what it gives, for someone who would rather not read the rest.
    pub why: Option<GuideText>,
    /// Keys on a Mac, such as «⌘N»; `None` when the step is a click.
    pub keys: Option<String>,
    /// The same step on a touch screen.
    pub gesture: Option<GuideText>,
    /// A click on the element moves to the next step. Off where the step is typed, not clicked: a
    /// click into a line only puts the cursor there.
    pub advances_on_click: bool,
}

impl GuideHint {
    /// A step that moves on by a click, with no why, keys or gesture.
    pub fn new(target: &str, text: GuideText) -> GuideHint {
        GuideHint { target: target.to_string(), text, why: None, keys: None, gesture: None, advances_on_click: true }
    }
}

/// What has happened since the tutorial began, as the app sees it: events it reported and what
/// is in the data. Counts and words only — the guide never reads more than it checks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuideFacts {
    /// Tokens of what the owner did (`GuideEvent`).
    pub events: BTreeSet<String>,
    /// Operations recorded since the tutorial began.
    pub operations: Vec<GuideOperation>,
    pub scheduled_payments_added: i64,
    pub counts_made: i64,
    pub transfers_added: i64,
    pub debts_added: i64,
    pub goals_added: i64,
    pub cashback_rules_added: i64,
}

/// An operation as the guide checks it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuideOperation {
    pub text: String,
    pub amount_e4: i64,
    pub currency: CurrencyCode,
    pub kind: TransactionKind,
    /// A part of it is paid for somebody else (`reimbursable`) or is shared with somebody.
    pub for_somebody_else: bool,
}

impl GuideOperation {
    /// An expense in rubles, for oneself.
    pub fn new(text: &str, amount_e4: i64) -> GuideOperation {
        GuideOperation {
            text: text.to_string(),
            amount_e4,
            currency: CurrencyCode::rub(),
            kind: TransactionKind::Expense,
            for_somebody_else: false,
        }
    }

    pub fn currency(mut self, currency: CurrencyCode) -> GuideOperation {
        self.currency = currency;
        self
    }

    pub fn kind(mut self, kind: TransactionKind) -> GuideOperation {
        self.kind = kind;
        self
    }

    pub fn for_somebody_else(mut self, flag: bool) -> GuideOperation {
        self.for_somebody_else = flag;
        self
    }
}

/// What makes a task done. Checked against `GuideFacts`, never against a «Done» button.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GuideCondition {
    /// The app reported this event (`GuideEvent`).
    Event(String),
    /// An expense whose words contain `words` (case and «ё» aside) and, when given, of this amount
    /// in rubles.
    Operation {
        words: String,
        amount_e4: Option<i64>,
    },
    /// An income whose words contain `words` (case and «ё» aside).
    Income {
        words: String,
    },
    OperationForSomebodyElse,
    ScheduledPaymentAdded,
    CountMade,
    TransferAdded,
    DebtAdded,
    GoalAdded,
    CashbackRuleAdded,
    Any(Vec<GuideCondition>),
}

impl GuideCondition {
    pub fn is_met(&self, facts: &GuideFacts) -> bool {
        match self {
            GuideCondition::Event(token) => facts.events.iter().any(|event| swift_text::equal(event, token)),
            GuideCondition::Operation { words, amount_e4 } => {
                let wanted = Self::fold(words);
                facts.operations.iter().any(|operation| {
                    operation.kind == TransactionKind::Expense
                        && swift_text::contains(&Self::fold(&operation.text), &wanted)
                        && amount_e4.is_none_or(|amount| {
                            operation.amount_e4 == amount && operation.currency == CurrencyCode::rub()
                        })
                })
            }
            GuideCondition::Income { words } => {
                let wanted = Self::fold(words);
                facts.operations.iter().any(|operation| {
                    operation.kind == TransactionKind::Income
                        && swift_text::contains(&Self::fold(&operation.text), &wanted)
                })
            }
            GuideCondition::OperationForSomebodyElse => facts.operations.iter().any(|o| o.for_somebody_else),
            GuideCondition::ScheduledPaymentAdded => facts.scheduled_payments_added > 0,
            GuideCondition::CountMade => facts.counts_made > 0,
            GuideCondition::TransferAdded => facts.transfers_added > 0,
            GuideCondition::DebtAdded => facts.debts_added > 0,
            GuideCondition::GoalAdded => facts.goals_added > 0,
            GuideCondition::CashbackRuleAdded => facts.cashback_rules_added > 0,
            GuideCondition::Any(conditions) => conditions.iter().any(|condition| condition.is_met(facts)),
        }
    }

    /// Lower case, «ё» read as «е»: `lowercased()` then `replacingOccurrences(of: "ё", with: "е")`.
    pub fn fold(text: &str) -> String {
        swift_text::replacing(&swift_text::lowercased(text), "ё", "е")
    }
}

/// One task of the tutorial.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuideTask {
    pub id: String,
    pub title: GuideText,
    pub hints: Vec<GuideHint>,
    pub done: GuideCondition,
    /// Whose tutorial has the task: everyone's, or only the one the starter set speaks of.
    pub audience: GuideAudience,
}

/// What a scenario is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GuideScenarioKind {
    FirstLaunch,
    WhatsNew(GuideVersion),
    Tutorial,
    /// A short lesson, by its id (`GuideLessons`).
    Lesson(String),
}

/// A sequence the guide shows: the first launch, what is new in a version, the tutorial.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuideScenario {
    pub kind: GuideScenarioKind,
    /// Grows when the scenario changes enough to be shown again.
    pub revision: i64,
    pub cards: Vec<GuideCard>,
    pub tasks: Vec<GuideTask>,
}

impl GuideScenario {
    pub fn new(kind: GuideScenarioKind) -> GuideScenario {
        GuideScenario { kind, revision: 1, cards: Vec::new(), tasks: Vec::new() }
    }

    pub fn id(&self) -> String {
        match &self.kind {
            GuideScenarioKind::FirstLaunch => "firstLaunch".into(),
            GuideScenarioKind::WhatsNew(version) => format!("whatsNew.{version}"),
            GuideScenarioKind::Tutorial => "tutorial".into(),
            GuideScenarioKind::Lesson(id) => format!("lesson.{id}"),
        }
    }
}

/// A version of the app as «Что нового» counts them: major and minor, the patch aside — a fix
/// release has nothing new to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GuideVersion {
    pub major: i64,
    pub minor: i64,
}

impl GuideVersion {
    pub const fn new(major: i64, minor: i64) -> GuideVersion {
        GuideVersion { major, minor }
    }

    /// «1.4.0», «1.4», «v1.4.2» — `None` for anything else.
    pub fn parse(text: &str) -> Option<GuideVersion> {
        let trimmed = if swift_text::has_prefix(text, "v") { swift_text::drop_first(text) } else { text.to_string() };
        // Empty pieces are kept, so «1..2» or «1.4.» is no version rather than 1.2 or 1.4.
        let pieces = swift_text::split_on(&trimmed, '.');
        if pieces.len() < 2 || pieces.len() > 3 {
            return None;
        }
        let numbers: Option<Vec<i64>> = pieces.iter().map(|piece| swift_text::int(piece)).collect();
        let numbers = numbers?;
        Some(GuideVersion { major: numbers[0], minor: numbers[1] })
    }
}

impl fmt::Display for GuideVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}
