//! The Rust side of `Rules/RuleFixtures.swift`: a small synthetic book for the rule tests, a
//! category tree, places, and a way to write operations in a line.
#![allow(dead_code)]

use std::collections::HashMap;

use core_accounting::category_tree::CategoryTree;
use core_accounting::rules::rule_subject::RuleSubject;
use core_kit::model::{
    Category, CategoryKind, Place, Rule, RuleAction, RuleCondition, SystemRole, Transaction, TransactionEntry,
    TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Uuid};

pub struct RuleBook {
    pub groceries: Category,
    pub cafe: Category,
    pub transport: Category,
    pub salary: Category,
    pub goals: Category,
    pub coffee: Category,
    pub five_shop: Place,
    pub taxi: Place,
    pub account: Uuid,
    pub other_account: Uuid,
    pub calendar: CalendarContext,
    /// 2025-10-09 08:53 UTC, a Thursday.
    pub base: Instant,
}

fn category(kind: CategoryKind, name: &str, sort: i64) -> Category {
    Category { kind, name: name.to_string(), sort, ..Default::default() }
}

/// What `RuleBook.expense` is asked for; the rest is the default of the Swift helper.
#[derive(Clone)]
pub struct Spec<'a> {
    pub note: Option<&'a str>,
    pub rub: i64,
    pub place: Option<&'a Place>,
    pub category: Option<&'a Category>,
    pub account: Option<Uuid>,
    pub day: i64,
    pub hour_shift: i64,
    pub created: Option<Instant>,
    pub updated: Option<Instant>,
    pub kind: TransactionKind,
}

impl Default for Spec<'_> {
    fn default() -> Self {
        Spec {
            note: None,
            rub: 500,
            place: None,
            category: None,
            account: None,
            day: 0,
            hour_shift: 0,
            created: None,
            updated: None,
            kind: TransactionKind::Expense,
        }
    }
}

impl RuleBook {
    pub fn new() -> Self {
        let cafe = category(CategoryKind::Expense, "Кафе", 1);
        let coffee = Category {
            parent_id: Some(cafe.id),
            kind: CategoryKind::Expense,
            name: "Кофе".to_string(),
            ..Default::default()
        };
        RuleBook {
            groceries: category(CategoryKind::Expense, "Продукты", 0),
            cafe,
            transport: category(CategoryKind::Expense, "Транспорт", 2),
            salary: category(CategoryKind::Income, "Зарплата", 0),
            goals: Category { system_role: Some(SystemRole::Goals), ..category(CategoryKind::Expense, "Цели", 9) },
            coffee,
            five_shop: Place {
                name: "Пятёрочка".into(), aliases: vec!["Pyaterochka".into()], ..Default::default()
            },
            taxi: Place { name: "Яндекс Go".into(), ..Default::default() },
            account: Uuid::new_v4(),
            other_account: Uuid::new_v4(),
            calendar: CalendarContext::utc(),
            base: Instant::from_seconds(1_760_000_000),
        }
    }

    pub fn tree(&self) -> CategoryTree {
        CategoryTree::new(&[
            self.groceries.clone(),
            self.cafe.clone(),
            self.transport.clone(),
            self.salary.clone(),
            self.goals.clone(),
            self.coffee.clone(),
        ])
    }

    pub fn places(&self) -> HashMap<Uuid, Place> {
        HashMap::from([(self.five_shop.id, self.five_shop.clone()), (self.taxi.id, self.taxi.clone())])
    }

    /// An expense of one part.
    pub fn expense(&self, spec: Spec) -> TransactionEntry {
        let at = self.base.adding_seconds(spec.day * 86_400 + spec.hour_shift * 3_600);
        let transaction = Transaction {
            note: spec.note.map(String::from),
            place_id: spec.place.map(|p| p.id),
            payment_method_id: Some(spec.account.unwrap_or(self.account)),
            created_at: spec.created.unwrap_or(at),
            updated_at: spec.updated.or(spec.created).unwrap_or(at),
            ..Transaction::new(spec.kind, at, CurrencyCode::rub(), AmountE4::whole(spec.rub))
        };
        let part = TransactionPart {
            category_id: spec.category.map(|c| c.id),
            ..TransactionPart::new(transaction.id, AmountE4::whole(spec.rub))
        };
        TransactionEntry { transaction, parts: vec![part] }
    }

    pub fn plain(&self) -> TransactionEntry {
        self.expense(Spec::default())
    }

    /// A split of two parts in two categories.
    pub fn split(
        &self,
        note: &str,
        first: (&Category, i64),
        second: (&Category, i64),
        place: Option<&Place>,
    ) -> TransactionEntry {
        let mut entry = self.expense(Spec { note: Some(note), rub: first.1 + second.1, place, ..Default::default() });
        let id = entry.transaction.id;
        entry.parts = vec![
            TransactionPart { category_id: Some(first.0.id), ..TransactionPart::new(id, AmountE4::whole(first.1)) },
            TransactionPart { category_id: Some(second.0.id), ..TransactionPart::new(id, AmountE4::whole(second.1)) },
        ];
        entry
    }

    pub fn rule(&self, conditions: Vec<RuleCondition>, actions: Vec<RuleAction>) -> Rule {
        self.rule_at(conditions, actions, 0, "", true)
    }

    pub fn rule_at(
        &self,
        conditions: Vec<RuleCondition>,
        actions: Vec<RuleAction>,
        position: i64,
        name: &str,
        enabled: bool,
    ) -> Rule {
        let created = Instant::from_seconds(1_000 + position);
        Rule {
            name: name.to_string(),
            position,
            enabled,
            conditions,
            actions,
            created_at: created,
            updated_at: created,
            ..Default::default()
        }
    }

    pub fn subject(&self, entry: &TransactionEntry) -> RuleSubject {
        RuleSubject::from_entry(entry, &self.places(), &self.tree(), &self.calendar)
    }
}

pub fn text(value: &str) -> RuleCondition {
    RuleCondition::TextContains { text: value.to_string() }
}
pub fn above(whole: i64) -> RuleCondition {
    RuleCondition::AmountAbove { amount_e4: AmountE4::whole(whole) }
}
pub fn below(whole: i64) -> RuleCondition {
    RuleCondition::AmountBelow { amount_e4: AmountE4::whole(whole) }
}
pub fn kind(kind: TransactionKind) -> RuleCondition {
    RuleCondition::Kind { kind }
}
pub fn in_category(id: Uuid) -> RuleCondition {
    RuleCondition::Category { id }
}
pub fn set_category(id: Uuid) -> RuleAction {
    RuleAction::SetCategory { id }
}
pub fn add_tag(id: Uuid) -> RuleAction {
    RuleAction::AddTag { id }
}
