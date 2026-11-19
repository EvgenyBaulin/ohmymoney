//! A dictionary that looks like a small but realistic database: Russian and English names,
//! aliases, one multi-word name in every list. Tests never touch the real database.
#![allow(dead_code)]

pub mod bank_samples;
pub mod bench;
pub mod line_tables;
pub mod question_corpus;
pub mod receipts;

use core_kit::kit::currency_catalog::CurrencyCatalog;
use core_kit::model::{Entry, ForWhom, ParsedInput, ParserVocabulary, TransactionKind};
use core_kit::{CalendarContext, DateOnly, Decimal, Uuid};
use core_parse::InputLineParser;

pub fn id(tail: &str) -> Uuid {
    Uuid::parse(&format!("00000000-0000-0000-0000-0000000000{tail}")).expect("an id")
}

pub fn anya() -> Uuid {
    id("01")
}
pub fn masha() -> Uuid {
    id("02")
}
pub fn john() -> Uuid {
    id("03")
}
pub fn anna_petrova() -> Uuid {
    id("04")
}
pub fn pyaterochka() -> Uuid {
    id("11")
}
pub fn starbucks() -> Uuid {
    id("12")
}
pub fn azbuka() -> Uuid {
    id("13")
}
pub fn tinkoff() -> Uuid {
    id("21")
}
pub fn cash() -> Uuid {
    id("22")
}
pub fn birthday() -> Uuid {
    id("31")
}
pub fn georgia_trip() -> Uuid {
    id("32")
}
pub fn flat_goal() -> Uuid {
    id("41")
}
pub fn macbook_goal() -> Uuid {
    id("42")
}
pub fn mortgage() -> Uuid {
    id("51")
}
pub fn car_loan() -> Uuid {
    id("52")
}

pub fn entry(id: Uuid, name: &str, aliases: &[&str]) -> Entry {
    Entry { id, name: name.to_string(), aliases: aliases.iter().map(|a| a.to_string()).collect() }
}

pub fn vocabulary() -> ParserVocabulary {
    ParserVocabulary {
        people: vec![
            entry(anya(), "Аня", &["Anya"]),
            entry(masha(), "Маша", &[]),
            entry(john(), "John", &["Johnny"]),
            entry(anna_petrova(), "Анна Петрова", &[]),
        ],
        places: vec![
            entry(pyaterochka(), "Пятёрочка", &["пятёрка"]),
            entry(starbucks(), "Starbucks", &["Старбакс"]),
            entry(azbuka(), "Азбука вкуса", &[]),
        ],
        payment_methods: vec![entry(tinkoff(), "Тинькофф", &["тинек"]), entry(cash(), "Cash", &["наличные"])],
        events: vec![entry(birthday(), "День рождения", &["birthday"]), entry(georgia_trip(), "Trip to Georgia", &[])],
        goals: vec![entry(flat_goal(), "Квартира", &[]), entry(macbook_goal(), "MacBook", &["мак"])],
        debts: vec![entry(mortgage(), "Ипотека", &[]), entry(car_loan(), "Car loan", &["car"])],
        ..ParserVocabulary::default()
    }
}

/// Fixed so no test depends on the current date, and UTC so none depends on the zone.
pub fn today() -> DateOnly {
    DateOnly::new(2026, 9, 18)
}

pub fn parser() -> InputLineParser {
    InputLineParser::bilingual(vocabulary(), CalendarContext::utc())
}

pub fn parse(line: &str) -> ParsedInput {
    parser().parse(line, today(), None)
}

/// A parser over any vocabulary, the bilingual line, UTC.
pub fn parser_with(vocabulary: ParserVocabulary) -> InputLineParser {
    InputLineParser::new(vocabulary, CalendarContext::utc(), CurrencyCatalog::empty(), "en")
}

/// `Decimal(string:)` of a literal the test knows is a number.
pub fn dec(text: &str) -> Decimal {
    core_kit::kit::decimal_math::foundation_decimal(text).unwrap_or_else(|| panic!("not a decimal: {text}"))
}

pub fn day(iso: &str) -> DateOnly {
    DateOnly::from_iso(iso).unwrap_or_else(|| panic!("not a day: {iso}"))
}

/// One row of the parser table, written with a builder so a case reads like a sentence and
/// everything left out is expected to be `None`.
#[derive(Debug, Clone, Default)]
pub struct LineCase {
    pub line: String,
    pub amount: Option<Decimal>,
    pub expression: Option<String>,
    pub kind: TransactionKind,
    pub currency: Option<String>,
    pub date: Option<String>,
    pub for_whom: Option<ForWhom>,
    pub person_id: Option<Uuid>,
    pub place_id: Option<Uuid>,
    pub event_id: Option<Uuid>,
    pub payment_method_id: Option<Uuid>,
    pub goal_id: Option<Uuid>,
    pub debt_id: Option<Uuid>,
    pub unknown_person: Option<String>,
    pub unknown_place: Option<String>,
    pub note: String,
}

impl LineCase {
    pub fn new(line: &str) -> Self {
        LineCase { line: line.to_string(), ..Default::default() }
    }
    pub fn amount(mut self, value: &str) -> Self {
        self.amount = Some(dec(value));
        self
    }
    pub fn expression(mut self, value: &str) -> Self {
        self.expression = Some(value.into());
        self
    }
    pub fn kind(mut self, value: TransactionKind) -> Self {
        self.kind = value;
        self
    }
    pub fn currency(mut self, value: &str) -> Self {
        self.currency = Some(value.into());
        self
    }
    pub fn date(mut self, value: &str) -> Self {
        self.date = Some(value.into());
        self
    }
    pub fn for_whom(mut self, value: ForWhom) -> Self {
        self.for_whom = Some(value);
        self
    }
    pub fn person(mut self, value: Uuid) -> Self {
        self.person_id = Some(value);
        self
    }
    pub fn place(mut self, value: Uuid) -> Self {
        self.place_id = Some(value);
        self
    }
    pub fn event(mut self, value: Uuid) -> Self {
        self.event_id = Some(value);
        self
    }
    pub fn payment(mut self, value: Uuid) -> Self {
        self.payment_method_id = Some(value);
        self
    }
    pub fn goal(mut self, value: Uuid) -> Self {
        self.goal_id = Some(value);
        self
    }
    pub fn debt(mut self, value: Uuid) -> Self {
        self.debt_id = Some(value);
        self
    }
    pub fn unknown_person(mut self, value: &str) -> Self {
        self.unknown_person = Some(value.into());
        self
    }
    pub fn unknown_place(mut self, value: &str) -> Self {
        self.unknown_place = Some(value.into());
        self
    }
    pub fn note(mut self, value: &str) -> Self {
        self.note = value.into();
        self
    }

    /// Every field of the reading against the case; the first difference fails with the line.
    pub fn check(&self, result: &ParsedInput) {
        let line = &self.line;
        assert_eq!(result.amount, self.amount, "amount of «{line}»");
        assert_eq!(result.amount_expression, self.expression, "amountExpression of «{line}»");
        assert_eq!(result.kind, self.kind, "kind of «{line}»");
        assert_eq!(result.currency.as_ref().map(|c| c.code.clone()), self.currency, "currency of «{line}»");
        assert_eq!(result.date.map(|d| d.iso()), self.date, "date of «{line}»");
        assert_eq!(result.for_whom, self.for_whom, "forWhom of «{line}»");
        assert_eq!(result.person_id, self.person_id, "personId of «{line}»");
        assert_eq!(result.place_id, self.place_id, "placeId of «{line}»");
        assert_eq!(result.event_id, self.event_id, "eventId of «{line}»");
        assert_eq!(result.payment_method_id, self.payment_method_id, "paymentMethodId of «{line}»");
        assert_eq!(result.goal_id, self.goal_id, "goalId of «{line}»");
        assert_eq!(result.debt_id, self.debt_id, "debtId of «{line}»");
        assert_eq!(result.unknown_person_name, self.unknown_person, "unknownPersonName of «{line}»");
        assert_eq!(result.unknown_place_name, self.unknown_place, "unknownPlaceName of «{line}»");
        assert_eq!(result.note, self.note, "note of «{line}»");
    }
}
