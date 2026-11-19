//! Random lines give back what they were made of.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::model::TransactionKind;
use core_kit::{DateOnly, Decimal, Uuid};
use core_parse::ExpressionEvaluator;

struct LineDice {
    state: u64,
}

impl LineDice {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
    fn pick(&mut self, choices: &[&'static str]) -> &'static str {
        choices[self.below(choices.len())]
    }
}

struct RandomLine {
    text: String,
    amount: Decimal,
    currency: Option<&'static str>,
    date: Option<DateOnly>,
    place: Option<Uuid>,
    person: Option<Uuid>,
    kind: TransactionKind,
    note: String,
}

fn grouped(digits: &str, separator: &str) -> String {
    let characters: Vec<char> = digits.chars().collect();
    let mut groups: Vec<String> = Vec::new();
    let mut end = characters.len();
    while end > 3 {
        groups.insert(0, characters[end - 3..end].iter().collect());
        end -= 3;
    }
    groups.insert(0, characters[..end].iter().collect());
    groups.join(separator)
}

fn random_amount(dice: &mut LineDice) -> (Decimal, String) {
    let bound = if dice.below(2) == 0 { 2_000 } else { 5_000_000 };
    let whole = 1 + dice.below(bound) as i64;
    let cents = if dice.below(3) == 0 { dice.below(100) as i64 } else { 0 };
    let value = Decimal::from(whole) + Decimal::new(cents, 2);
    let fraction = if cents == 0 { String::new() } else { format!("{cents:02}") };
    let digits = whole.to_string();
    let with_fraction = |separator: &str| {
        if fraction.is_empty() { String::new() } else { format!("{separator}{fraction}") }
    };
    match dice.below(8) {
        0 => {
            let point = if whole > 31 { "." } else { "," };
            (value, format!("{digits}{}", with_fraction(point)))
        }
        1 => (value, format!("{digits}{}", with_fraction(","))),
        2 => (value, format!("{}{}", grouped(&digits, ","), with_fraction("."))),
        3 => (value, format!("{}{}", grouped(&digits, " "), with_fraction(","))),
        4 => {
            let text = grouped(&digits, ".");
            if text.matches('.').count() < 2 {
                return (value, format!("{digits}{}", with_fraction(",")));
            }
            (value, format!("{text}{}", with_fraction(",")))
        }
        5 => {
            let thousands = 1 + dice.below(500) as i64;
            let tenths = dice.below(10) as i64;
            let text = if tenths == 0 {
                format!("{thousands}{}", dice.pick(&["k", "к", "K"]))
            } else {
                let separator = dice.pick(&[",", "."]);
                format!("{thousands}{separator}{tenths}{}", dice.pick(&["k", "к"]))
            };
            (Decimal::from(thousands * 1_000 + tenths * 100), text)
        }
        6 => {
            let first = 1 + dice.below(10_000) as i64;
            let second = 1 + dice.below(10_000) as i64;
            (Decimal::from(first + second), format!("{first}{}{second}", dice.pick(&["+", " + "])))
        }
        _ => {
            let price = 1 + dice.below(5_000) as i64;
            let count = 2 + dice.below(9) as i64;
            (Decimal::from(price * count), format!("{price}{}{count}", dice.pick(&["x", "х", "*", "×"])))
        }
    }
}

impl RandomLine {
    fn new(dice: &mut LineDice) -> Self {
        let mut pieces: Vec<String> = Vec::new();
        let mut note_words: Vec<&str> = Vec::new();
        for _ in 0..dice.below(3) {
            note_words.push(dice.pick(&["кофе", "такси", "подарок", "книга", "coffee", "groceries", "билеты", "шарф"]));
        }
        let (amount, mut amount_word) = random_amount(dice);
        let mut currency = None;
        let mut currency_word = None;
        match dice.below(9) {
            0 => {
                amount_word.push('₽');
                currency = Some("RUB");
            }
            1 => {
                amount_word = format!("${amount_word}");
                currency = Some("USD");
            }
            2 => {
                amount_word.push('€');
                currency = Some("EUR");
            }
            3 => {
                currency_word = Some(dice.pick(&["руб", "рублей", "р"]));
                currency = Some("RUB");
            }
            4 => {
                currency_word = Some(dice.pick(&["usd", "USD", "долларов", "bucks"]));
                currency = Some("USD");
            }
            5 => {
                currency_word = Some(dice.pick(&["евро", "EUR", "euro"]));
                currency = Some("EUR");
            }
            _ => {}
        }
        let mut kind = TransactionKind::Expense;
        if dice.below(6) == 0 {
            amount_word = format!("+{amount_word}");
            kind = TransactionKind::Income;
        }
        pieces.push(match currency_word {
            Some(word) => format!("{amount_word} {word}"),
            None => amount_word,
        });
        let mut date = None;
        match dice.below(7) {
            0 => {
                pieces.push("вчера".into());
                date = Some(DateOnly::new(2026, 9, 17));
            }
            1 => {
                pieces.push("позавчера".into());
                date = Some(DateOnly::new(2026, 9, 16));
            }
            2 => {
                pieces.push("12.09".into());
                date = Some(DateOnly::new(2026, 9, 12));
            }
            3 => {
                pieces.push("2026-09-10".into());
                date = Some(DateOnly::new(2026, 9, 10));
            }
            4 => {
                pieces.push("31.12.2025".into());
                date = Some(DateOnly::new(2025, 12, 31));
            }
            _ => {}
        }
        let mut place = None;
        match dice.below(5) {
            0 => {
                let piece = dice.pick(&["в Пятёрочке", "в пятерочке", "Пятёрочка", "at Starbucks"]);
                place = Some(if piece == "at Starbucks" { starbucks() } else { pyaterochka() });
                pieces.push(piece.into());
            }
            1 => {
                pieces.push("в Азбуке вкуса".into());
                place = Some(azbuka());
            }
            _ => {}
        }
        let mut person = None;
        if kind != TransactionKind::Income || dice.below(2) == 0 {
            match dice.below(5) {
                0 => {
                    let piece = dice.pick(&["для Ани", "для Маши"]);
                    person = Some(if piece == "для Ани" { anya() } else { masha() });
                    pieces.push(piece.into());
                }
                1 => {
                    pieces.push("for John".into());
                    person = Some(john());
                }
                _ => {}
            }
        }
        let mut slots: Vec<Vec<String>> = vec![Vec::new(); note_words.len() + 1];
        for piece in pieces {
            let slot = dice.below(slots.len());
            slots[slot].push(piece);
        }
        let mut all: Vec<String> = Vec::new();
        for (index, slot) in slots.into_iter().enumerate() {
            all.extend(slot);
            if index < note_words.len() {
                all.push(note_words[index].into());
            }
        }
        RandomLine { text: all.join(" "), amount, currency, date, place, person, kind, note: note_words.join(" ") }
    }
}

#[test]
fn everyPartIsRead() {
    let mut dice = LineDice { state: 20_261_006 };
    let mut failures = Vec::new();
    for _ in 0..20_000 {
        let line = RandomLine::new(&mut dice);
        let parsed = parse(&line.text);
        let mut problems: Vec<String> = Vec::new();
        if parsed.amount != Some(line.amount) {
            problems.push(format!("amount {:?} ≠ {}", parsed.amount, line.amount));
        }
        if parsed.currency.as_ref().map(|c| c.code.as_str()) != line.currency {
            problems.push(format!("currency {:?} ≠ {:?}", parsed.currency, line.currency));
        }
        if parsed.date != line.date {
            problems.push(format!("date {:?}", parsed.date));
        }
        if parsed.place_id != line.place {
            problems.push("place".into());
        }
        if parsed.person_id != line.person {
            problems.push("person".into());
        }
        if parsed.kind != line.kind {
            problems.push(format!("kind {:?}", parsed.kind));
        }
        if parsed.note != line.note {
            problems.push(format!("note «{}» ≠ «{}»", parsed.note, line.note));
        }
        if let (Some(canonical), Some(amount)) = (&parsed.amount_canonical_text, parsed.amount)
            && ExpressionEvaluator::evaluate(canonical).ok() != Some(amount)
        {
            problems.push(format!("canonical «{canonical}» is not {amount}"));
        }
        if !problems.is_empty() {
            failures.push(format!("«{}»: {}", line.text, problems.join("; ")));
        }
    }
    let shown: Vec<&String> = failures.iter().take(25).collect();
    assert!(failures.is_empty(), "{} lines read wrong: {shown:#?}", failures.len());
}
