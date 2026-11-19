//! Port of CoreKit/Model/ParsedInput.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Known names the parser can recognise in the entry line. The app fills it from the
/// database; the parser itself stays free of storage.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParserVocabulary {
    pub people: Vec<Entry>,
    pub places: Vec<Entry>,
    pub payment_methods: Vec<Entry>,
    pub events: Vec<Entry>,
    pub goals: Vec<Entry>,
    pub debts: Vec<Entry>,
    pub enabled_currencies: Vec<CurrencyCode>,
    /// The live cards of the live accounts: a card read in the line names its account too.
    pub cards: Vec<CardEntry>,
}

impl Default for ParserVocabulary {
    fn default() -> Self {
        ParserVocabulary {
            people: Vec::new(),
            places: Vec::new(),
            payment_methods: Vec::new(),
            events: Vec::new(),
            goals: Vec::new(),
            debts: Vec::new(),
            enabled_currencies: CurrencyCode::default_enabled(),
            cards: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: Uuid,
    pub name: String,
    pub aliases: Vec<String>,
}

impl Default for Entry {
    fn default() -> Self {
        Entry { id: Default::default(), name: Default::default(), aliases: Vec::new() }
    }
}

/// A card the line may name, with the account it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardEntry {
    pub entry: Entry,
    pub account_id: Uuid,
}

impl Default for CardEntry {
    fn default() -> Self {
        CardEntry { entry: Default::default(), account_id: Default::default() }
    }
}

string_enum! {
    /// What a recognised piece of the entry line means. Used for highlighting and for tests.
    pub enum ParsedRole {
        Amount = "amount",
        Currency = "currency",
        Date = "date",
        Kind = "kind",
        ForWhom = "forWhom",
        Person = "person",
        Place = "place",
        Event = "event",
        PaymentMethod = "paymentMethod",
        Goal = "goal",
        Debt = "debt",
        Note = "note",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedToken {
    pub role: ParsedRole,
    pub text: String,
}

impl Default for ParsedToken {
    fn default() -> Self {
        ParsedToken { role: Default::default(), text: Default::default() }
    }
}

/// A transfer the line names: the transfer word and the accounts it found. A side the line
/// names with a word no account answers to is nil, with that word in `unknownName`: nothing is
/// written then without the transfer sheet.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferReading {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_account_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_card_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_account_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_card_id: Option<Uuid>,
    /// The word that stood where an account was expected and named none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_name: Option<String>,
}

impl Default for TransferReading {
    fn default() -> Self {
        TransferReading {
            from_account_id: None,
            from_card_id: None,
            to_account_id: None,
            to_card_id: None,
            unknown_name: None,
        }
    }
}

/// Whom the line says an expense was paid for: «за машу» — for her, to be given back;
/// «угостил машу» — a gift; «пополам с машей» — half each; «поровну с машей и петей» — equal
/// shares for all. A name the dictionary does not know
/// is `unknownName`; the app offers to add the person.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PayingForReading {
    pub way: Way,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_name: Option<String>,
    /// Everybody named after «поровну с», in the order said; only for `.evenly`.
    pub people: Vec<Uuid>,
}

impl Default for PayingForReading {
    fn default() -> Self {
        PayingForReading { way: Default::default(), person_id: None, unknown_name: None, people: Vec::new() }
    }
}

/// How the owner paid for somebody: for them, as a gift, half each, or evenly among several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Way {
    #[default]
    ForSomebody,
    Gift,
    Half,
    Evenly,
}

/// Result of reading one line of input. English and Russian are understood regardless of
/// the interface language. Anything not recognised becomes the note.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedInput {
    pub kind: TransactionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Decimal>,
    /// The expression exactly as typed, kept when the amount was a formula.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_expression: Option<String>,
    /// The amount as typed with every number in it written the way the app writes numbers:
    /// «1500,5» is «1,500.5», «1,500+2,50» is «1,500+2.50». Nil without an amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_canonical_text: Option<String>,
    /// Set only while `amount` is nil: what went wrong with the number that was typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_problem: Option<AmountProblem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<CurrencyCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_whom: Option<ForWhom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_id: Option<Uuid>,
    /// A name that looked like a person but is not in the dictionary yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_person_name: Option<String>,
    /// A place written as "в <место>" / "at <place>" that is not in the dictionary yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_place_name: Option<String>,
    /// The words that named `unknownPersonName`, the marker included, as typed: «для Пети».
    /// They leave the note like every word the parser read; the app gives them back to the
    /// note while nothing is made of the name, so nothing typed is lost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_person_phrase: Option<String>,
    /// The same for `unknownPlaceName`: «в Кофемании».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_place_phrase: Option<String>,
    pub note: String,
    pub tokens: Vec<ParsedToken>,
    /// The card the line named; `paymentMethodId` is then its account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<Uuid>,
    /// Set when the line wrote a day the calendar does not have; `date` is nil then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_problem: Option<DateProblem>,
    /// Set when the line is a transfer between accounts — «перевод 5000 сбер т-банк» — and not
    /// an operation; `paymentMethodId` and `cardId` are then those of the account it leaves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<TransferReading>,
    /// «за машу», «пополам с машей», «угостил машу»: whom the expense was paid for, and how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paying_for: Option<PayingForReading>,
    /// The owner said the account itself paid, not one of its cards.
    pub without_card: bool,
}

impl Default for ParsedInput {
    fn default() -> Self {
        ParsedInput {
            kind: TransactionKind::Expense,
            amount: None,
            amount_expression: None,
            amount_canonical_text: None,
            amount_problem: None,
            currency: None,
            date: None,
            for_whom: None,
            person_id: None,
            place_id: None,
            event_id: None,
            payment_method_id: None,
            goal_id: None,
            debt_id: None,
            unknown_person_name: None,
            unknown_place_name: None,
            unknown_person_phrase: None,
            unknown_place_phrase: None,
            note: String::new(),
            tokens: Vec::new(),
            card_id: None,
            date_problem: None,
            transfer: Default::default(),
            paying_for: Default::default(),
            without_card: false,
        }
    }
}

/// Why the amount of a line does not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AmountProblem {
    DivisionByZero,
    TooLarge,
    Negative,
    Malformed,
}

/// Why the date of a line does not read: no such date at all, or not in that year.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DateProblem {
    NoSuchDate { written: String },
    NotInYear { day: i64, month: i64, year: i64 },
}

impl ParserVocabulary {
    pub fn empty() -> Self {
        Self::default()
    }
}

impl Entry {
    /// The name and the aliases as the line is matched against them: trimmed, lower case,
    /// longest first.
    pub fn spellings(&self) -> Vec<String> {
        let mut all: Vec<String> = std::iter::once(&self.name)
            .chain(self.aliases.iter())
            .map(|v| text::lowercased(text::trimmed_spaces(v)))
            .filter(|v| !v.is_empty())
            .collect();
        all.sort_by_key(|spelling| std::cmp::Reverse(text::count(spelling)));
        all
    }
}

impl TransferReading {
    pub fn is_complete(&self) -> bool {
        self.from_account_id.is_some() && self.to_account_id.is_some() && self.from_account_id != self.to_account_id
    }
}

impl ParsedInput {
    pub fn is_saveable(&self) -> bool {
        self.amount.is_some() && self.date_problem.is_none()
    }

    /// What the amount is shown as before Enter: the expression typed, or the number as typed
    /// when the app would write it differently or it may be taken for thousands.
    pub fn amount_to_preview(&self) -> Option<String> {
        if let Some(expression) = &self.amount_expression {
            return Some(expression.clone());
        }
        self.amount?;
        let written = self.tokens.iter().find(|t| t.role == ParsedRole::Amount)?.text.clone();
        let differs = Some(&written) != self.amount_canonical_text.as_ref();
        (differs || crate::kit::typed_number::TypedNumber::may_be_taken_for_thousands(&written)).then_some(written)
    }
}
