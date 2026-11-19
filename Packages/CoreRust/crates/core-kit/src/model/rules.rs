//! Port of CoreKit/Model/Rules.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// Where a rule came from; one list holds them all, the origin is only a note.
    pub enum RuleOrigin {
        Manual = "manual",
        /// Written by the import's «Запомнить».
        Imported = "import",
        /// Added from an exchange file.
        Exchange = "exchange",
    }
}

/// What an operation must be for a rule to apply. Stored as JSON objects tagged by `type`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RuleCondition {
    #[serde(rename = "textContains")]
    TextContains { text: String },
    #[serde(rename = "place")]
    Place { id: Uuid },
    #[serde(rename = "amountAbove")]
    AmountAbove {
        #[serde(rename = "amountE4")]
        amount_e4: AmountE4,
    },
    #[serde(rename = "amountBelow")]
    AmountBelow {
        #[serde(rename = "amountE4")]
        amount_e4: AmountE4,
    },
    #[serde(rename = "account")]
    Account { id: Uuid },
    #[serde(rename = "card")]
    Card { id: Uuid },
    #[serde(rename = "kind")]
    Kind { kind: TransactionKind },
    #[serde(rename = "category")]
    Category { id: Uuid },
    #[serde(rename = "weekdays")]
    Weekdays { weekdays: Vec<i64> },
    #[serde(rename = "timeBetween")]
    TimeBetween {
        #[serde(rename = "fromMinute")]
        from_minute: i64,
        #[serde(rename = "toMinute")]
        to_minute: i64,
    },
}

impl RuleCondition {
    /// A condition about the owner's own accounts and cards: it does not travel to another
    /// person's copy.
    pub fn is_personal(&self) -> bool {
        matches!(self, Self::Account { .. } | Self::Card { .. })
    }
}

/// What a rule does to an operation it applies to. Stored as JSON objects tagged by `type`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RuleAction {
    #[serde(rename = "setCategory")]
    SetCategory { id: Uuid },
    #[serde(rename = "setQuality")]
    SetQuality { quality: Quality },
    #[serde(rename = "setForWhom")]
    SetForWhom {
        #[serde(rename = "forWhom")]
        for_whom: ForWhom,
    },
    #[serde(rename = "setForPerson")]
    SetForPerson { id: Uuid },
    #[serde(rename = "setPlace")]
    SetPlace { id: Uuid },
    #[serde(rename = "addTag")]
    AddTag { id: Uuid },
}

impl RuleAction {
    pub fn field(&self) -> RuleField {
        match self {
            Self::SetCategory { .. } => RuleField::Category,
            Self::SetQuality { .. } => RuleField::Quality,
            Self::SetForWhom { .. } | Self::SetForPerson { .. } => RuleField::ForWhom,
            Self::SetPlace { .. } => RuleField::Place,
            Self::AddTag { .. } => RuleField::Tag,
        }
    }

    pub fn is_personal(&self) -> bool {
        matches!(self, Self::SetForPerson { .. })
    }
}

string_enum! {
    pub enum RuleField {
        Category = "category",
        Quality = "quality",
        ForWhom = "forWhom",
        Place = "place",
        Tag = "tag",
    }
}

/// A rule of the owner's: conditions, what it does, and where it stands in the list. The list
/// order (`position`, lowest first) is the order of precedence.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: Uuid,
    pub name: String,
    pub position: i64,
    pub enabled: bool,
    pub origin: RuleOrigin,
    pub conditions: Vec<RuleCondition>,
    pub actions: Vec<RuleAction>,
    pub created_at: Instant,
    pub updated_at: Instant,
}

impl Default for Rule {
    fn default() -> Self {
        Rule {
            id: Uuid::new_v4(),
            name: String::new(),
            position: 0,
            enabled: true,
            origin: RuleOrigin::Manual,
            conditions: Default::default(),
            actions: Default::default(),
            created_at: Instant::now(),
            updated_at: Instant::now(),
        }
    }
}

/// Where rules are kept, and their conditions and actions as the JSON of their columns: keys
/// sorted, slashes as they are.
pub struct RuleStorage;

impl RuleStorage {
    pub const TABLE: &'static str = "rules";
    pub const CSV: &'static str = "rules.csv";

    pub fn conditions_json(conditions: &[RuleCondition]) -> String {
        Self::encode(conditions)
    }

    pub fn actions_json(actions: &[RuleAction]) -> String {
        Self::encode(actions)
    }

    pub fn conditions(json: &str) -> Option<Vec<RuleCondition>> {
        serde_json::from_str(json).ok()
    }

    pub fn actions(json: &str) -> Option<Vec<RuleAction>> {
        serde_json::from_str(json).ok()
    }

    fn encode<T: Serialize + ?Sized>(value: &T) -> String {
        serde_json::to_value(value)
            .ok()
            .and_then(|tree| serde_json::to_string(&tree).ok())
            .unwrap_or_else(|| "[]".to_string())
    }
}

impl Rule {
    pub fn new(conditions: Vec<RuleCondition>, actions: Vec<RuleAction>, created_at: Instant) -> Self {
        Rule { conditions, actions, created_at, updated_at: created_at, ..Default::default() }
    }
}
