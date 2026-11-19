//! A pasted text read as one bank message, a list of them (pushes one after another, rows of a
//! history), or plain text; the list against the books, and card digits against the cards.

use std::collections::HashMap;

use core_kit::kit::text;
use core_kit::model::TransactionKind;
use core_kit::{DateOnly, Money, Uuid};

use super::bank_message::BankMessage;
use super::bank_text_parser::BankTextParser;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankListItem {
    pub source: String,
    pub message: Option<BankMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PasteReading {
    Plain(String),
    Message(Box<BankMessage>),
    List(Vec<BankListItem>),
}

impl BankTextParser {
    pub(crate) const LONGEST_PASTE: usize = 200_000;

    /// The pasted text in blocks split by empty lines: a block of messages, of history rows, or
    /// one message over several lines.
    pub fn items(&self, source: &str, today: Option<DateOnly>) -> Vec<BankListItem> {
        let lines: Vec<String> = text::split_where(source, core_kit::kit::character::is_newline, usize::MAX, false)
            .into_iter()
            .map(|line| text::trimmed_spaces(line).to_string())
            .collect();
        let mut blocks: Vec<Vec<String>> = vec![Vec::new()];
        for line in lines {
            if line.is_empty() {
                if blocks.last().is_some_and(|b| !b.is_empty()) {
                    blocks.push(Vec::new());
                }
            } else if let Some(last) = blocks.last_mut() {
                last.push(line);
            }
        }
        let mut items = Vec::new();
        for block in blocks.into_iter().filter(|b| !b.is_empty()) {
            if block.len() == 1 {
                let message = self.parse(&block[0], today);
                items.push(BankListItem { source: block[0].clone(), message });
                continue;
            }
            let strict: Vec<Option<BankMessage>> = block.iter().map(|l| self.parse(l, today)).collect();
            if strict.iter().flatten().count() >= 2 {
                items.extend(block.iter().zip(strict).map(|(s, m)| BankListItem { source: s.clone(), message: m }));
                continue;
            }
            let rows: Vec<Option<BankMessage>> = block.iter().map(|l| self.read_history_row(l, today)).collect();
            if rows.iter().flatten().count() >= 2 {
                items.extend(block.iter().zip(rows).map(|(s, m)| BankListItem { source: s.clone(), message: m }));
                continue;
            }
            let whole = block.join("\n");
            if let Some(message) = self.parse(&whole, today) {
                items.push(BankListItem { source: whole, message: Some(message) });
            } else {
                items.extend(block.into_iter().map(|s| BankListItem { source: s, message: None }));
            }
        }
        items
    }

    /// A paste is read as messages when at least half of its pieces are.
    pub fn reading(&self, pasted: &str, today: Option<DateOnly>) -> PasteReading {
        if text::count(pasted) > Self::LONGEST_PASTE {
            return PasteReading::Plain(pasted.to_string());
        }
        let items = self.items(pasted, today);
        let recognised = items.iter().filter(|i| i.message.is_some()).count();
        if recognised == 0 || recognised * 2 < items.len() {
            return PasteReading::Plain(pasted.to_string());
        }
        if items.len() == 1
            && let Some(message) = &items[0].message
        {
            return PasteReading::Message(Box::new(message.clone()));
        }
        PasteReading::List(items)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KnownOperation {
    pub day: DateOnly,
    pub kind: TransactionKind,
    pub money: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankImportCandidate {
    pub message: BankMessage,
    pub is_duplicate: bool,
    pub is_selected: bool,
}

pub struct BankImport;

impl BankImport {
    /// Each known operation stands for one message: the second of two equal messages is new.
    pub fn candidates(items: &[BankListItem], known: &[KnownOperation], today: DateOnly) -> Vec<BankImportCandidate> {
        let mut keyed: HashMap<KnownOperation, i64> = HashMap::new();
        for operation in known {
            *keyed.entry(operation.clone()).or_default() += 1;
        }
        items
            .iter()
            .filter_map(|item| {
                let message = item.message.as_ref()?;
                let key = KnownOperation {
                    day: message.day.unwrap_or(today),
                    kind: message.kind(),
                    money: message.money.clone(),
                };
                let left = keyed.get(&key).copied().unwrap_or(0);
                let duplicate = left > 0;
                if duplicate {
                    keyed.insert(key, left - 1);
                }
                Some(BankImportCandidate { message: message.clone(), is_duplicate: duplicate, is_selected: !duplicate })
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CardDigits {
    pub card_id: Option<Uuid>,
    pub account_id: Uuid,
    pub last4: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CardDigitsLookup {
    None,
    Card(CardDigits),
    Ambiguous(Vec<CardDigits>),
    Unknown { last4: String },
}

#[derive(Debug, Clone)]
pub struct CardDigitsIndex {
    by_digits: HashMap<String, Vec<CardDigits>>,
}

impl CardDigitsIndex {
    pub fn new(cards: &[CardDigits]) -> Self {
        let mut by_digits: HashMap<String, Vec<CardDigits>> = HashMap::new();
        for card in cards.iter().filter(|c| text::count(&c.last4) == 4) {
            by_digits.entry(card.last4.clone()).or_default().push(card.clone());
        }
        CardDigitsIndex { by_digits }
    }

    pub fn lookup(&self, message: &BankMessage) -> CardDigitsLookup {
        let Some(last4) = &message.card_last4 else { return CardDigitsLookup::None };
        match self.by_digits.get(last4).map(Vec::as_slice).unwrap_or(&[]) {
            [] => CardDigitsLookup::Unknown { last4: last4.clone() },
            [single] => CardDigitsLookup::Card(single.clone()),
            several => CardDigitsLookup::Ambiguous(several.to_vec()),
        }
    }
}
