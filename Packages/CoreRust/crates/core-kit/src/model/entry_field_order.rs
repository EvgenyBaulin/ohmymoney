//! Port of CoreKit/Model/EntryFieldOrder.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// A group of rows of the ↓ panel and of the editor of an operation, in the order the owner
    /// fills an operation in. The raw value is what the setting `entry.fieldOrder` and the archive
    /// keep: a case is never renamed.
    pub enum EntryField {
        /// «Сумма», with its formula, and «Покупка» of a refund.
        Amount = "amount",
        /// «Категория», «Подкатегория» and the suggestions under them.
        Category = "category",
        /// «Оценка».
        Quality = "quality",
        /// «На кого» with its person, or «От кого» of money back.
        ForWhom = "forWhom",
        Place = "place",
        Event = "event",
        /// The account the money moves on — «Со счёта», «На счёт» or «Счёт» — and «Списано со
        /// счёта».
        Account = "account",
        /// The cashback the operation earns.
        Cashback = "cashback",
        Goal = "goal",
        Debt = "debt",
        /// «Комментарий».
        Note = "note",
        Date = "date",
        /// «За месяц» and «Ожидаемое поступление» of income.
        IncomeMonth = "incomeMonth",
        /// «Валюта» and «Курс».
        Currency = "currency",
    }
}

/// The order of the fields of the entry form, as the owner arranged it.
pub struct EntryFieldOrder;

impl EntryFieldOrder {
    pub fn standard() -> Vec<EntryField> {
        EntryField::ALL.to_vec()
    }

    pub const EDITOR: [EntryField; 14] = [
        EntryField::Amount,
        EntryField::Category,
        EntryField::Quality,
        EntryField::ForWhom,
        EntryField::Place,
        EntryField::Event,
        EntryField::Account,
        EntryField::Cashback,
        EntryField::Goal,
        EntryField::Debt,
        EntryField::Date,
        EntryField::IncomeMonth,
        EntryField::Currency,
        EntryField::Note,
    ];

    pub fn for_editor(chosen: &[EntryField]) -> Vec<EntryField> {
        if chosen == Self::standard().as_slice() { Self::EDITOR.to_vec() } else { chosen.to_vec() }
    }

    pub fn decode(stored: Option<&str>) -> Vec<EntryField> {
        let Some(stored) = stored else { return Self::standard() };
        let fields: Vec<EntryField> = stored
            .split(',')
            .filter(|p| !p.is_empty())
            .filter_map(|p| EntryField::from_raw_value(text::trimmed_spaces(p)))
            .collect();
        Self::sanitized(&fields)
    }

    pub fn encode(order: &[EntryField]) -> String {
        order.iter().map(|f| f.raw_value()).collect::<Vec<_>>().join(",")
    }

    /// Each field once, and every field there: a missing one goes right after the nearest field
    /// before it in the standard order, or first.
    pub fn sanitized(fields: &[EntryField]) -> Vec<EntryField> {
        let mut result: Vec<EntryField> = Vec::new();
        for field in fields {
            if !result.contains(field) {
                result.push(*field);
            }
        }
        let standard = Self::standard();
        for (position, field) in standard.iter().enumerate() {
            if result.contains(field) {
                continue;
            }
            let before = standard[..position].iter().rev().find(|f| result.contains(f));
            match before.and_then(|b| result.iter().position(|f| f == b)) {
                Some(index) => result.insert(index + 1, *field),
                None => result.insert(0, *field),
            }
        }
        result
    }

    /// The order with the fields at `source` moved before position `destination`.
    pub fn moving(order: &[EntryField], source: &BTreeSet<usize>, destination: i64) -> Vec<EntryField> {
        let moved: Vec<usize> = source.iter().copied().filter(|i| *i < order.len()).collect();
        if moved.is_empty() {
            return order.to_vec();
        }
        let target = usize::try_from(destination.max(0)).unwrap_or(0).min(order.len());
        let taken: Vec<EntryField> = moved.iter().map(|i| order[*i]).collect();
        let mut rest: Vec<EntryField> = Vec::new();
        let mut insertion = 0;
        for (index, field) in order.iter().enumerate() {
            if index == target {
                insertion = rest.len();
            }
            if !moved.contains(&index) {
                rest.push(*field);
            }
        }
        if target == order.len() {
            insertion = rest.len();
        }
        rest.splice(insertion..insertion, taken);
        rest
    }

    pub fn is_standard(order: &[EntryField]) -> bool {
        order == Self::standard().as_slice()
    }
}
