//! Port of CoreKit/Learning/BankTextMemory.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// What the owner made of a text of a bank once: the place, the description, the category and
/// for whom. A field the owner left empty is `nil` and fills nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankTextFill {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_whom: Option<ForWhom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_person_id: Option<Uuid>,
}

impl Default for BankTextFill {
    fn default() -> Self {
        BankTextFill { place_id: None, note: None, category_id: None, for_whom: None, for_person_id: None }
    }
}

/// The bank's texts the owner has already written as operations of his own, remembered per
/// account: «SAMPLE CAFE» of the card of one bank, once matched with a coffee typed by hand as
/// «Кофейня у дома · Кафе · для партнёра», fills the next line of the same text with the same
/// fields, without a question. One memory serves every way a bank's text comes in — a statement
/// of any format and a text a bank sent on its own (an SMS, a push).
///
/// What is kept is the folded text of the bank (letters and digits only), never a line or a
/// message. The operations a pair filled are kept too, so the owner's later edit of one of them
/// teaches the pair anew. Stored as JSON in the `settings` table (`statement.learned`), so it
/// travels in the archive and leaves with one step of ⌘Z together with the write that taught it;
/// a copy with the names taken out drops it whole.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankTextMemory {
    pub version: i64,
    pub items: BTreeMap<String, BankTextItem>,
    /// Keys of `items` in the order they were last taught or used, oldest first.
    pub order: Vec<String>,
    /// Operation id → key of the pair that filled it or was learned from it.
    pub operations: BTreeMap<String, String>,
    pub operation_order: Vec<String>,
}

/// Where a text was seen: the account, and its bank. An account without a bank is a bank of
/// its own: `bankId` is `nil` and the pair is found by the account only.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankTextScope {
    pub account_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_id: Option<Uuid>,
}

impl Default for BankTextScope {
    fn default() -> Self {
        BankTextScope { account_id: Default::default(), bank_id: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankTextItem {
    pub account: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank: Option<Uuid>,
    /// An expense and an income of the same name are different things («Иван П.» paid back
    /// and «Иван П.» paid to).
    pub kind: TransactionKind,
    /// `textKey` of the bank's text.
    pub text: String,
    pub fill: BankTextFill,
}

impl Default for BankTextItem {
    fn default() -> Self {
        BankTextItem {
            account: Default::default(),
            bank: Default::default(),
            kind: Default::default(),
            text: Default::default(),
            fill: Default::default(),
        }
    }
}

fn is_letter_or_number(character: &str) -> bool {
    character.chars().next().is_some_and(|c| c.is_alphabetic() || c.is_numeric())
}

impl BankTextFill {
    /// What the owner filled in, a note trimmed and an empty one dropped.
    pub fn new(
        place_id: Option<Uuid>,
        note: Option<&str>,
        category_id: Option<Uuid>,
        for_whom: Option<ForWhom>,
        for_person_id: Option<Uuid>,
    ) -> Self {
        let note = note.map(text::trimmed).filter(|n| !n.is_empty()).map(str::to_string);
        BankTextFill { place_id, note, category_id, for_whom, for_person_id }
    }

    /// What an operation says: its place and note, and the category and person of its one part.
    pub fn from_entry(entry: &TransactionEntry) -> Self {
        let single = if entry.parts.len() == 1 { entry.parts.first() } else { None };
        Self::new(
            entry.transaction.place_id,
            entry.transaction.note.as_deref(),
            single.and_then(|p| p.category_id),
            single.map(|p| p.for_whom),
            single.and_then(|p| p.for_person_id),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.place_id.is_none()
            && self.note.is_none()
            && self.category_id.is_none()
            && self.for_person_id.is_none()
            && (self.for_whom.is_none() || self.for_whom == Some(ForWhom::Me))
    }
}

impl Default for BankTextMemory {
    fn default() -> Self {
        BankTextMemory {
            version: Self::CURRENT_VERSION,
            items: BTreeMap::new(),
            order: Vec::new(),
            operations: BTreeMap::new(),
            operation_order: Vec::new(),
        }
    }
}

impl BankTextMemory {
    pub const SETTINGS_KEY: &'static str = "statement.learned";
    pub const CURRENT_VERSION: i64 = 1;
    pub const CAPACITY: usize = 1_000;
    pub const OPERATIONS_CAPACITY: usize = 3_000;

    /// The text of a bank line as it is remembered: folded, letters and digits only.
    pub fn text_key(value: &str) -> Option<String> {
        let folded = crate::kit::name_key::NameKey::fold(value);
        let key: String = text::characters(&folded).into_iter().filter(|c| is_letter_or_number(c)).collect();
        (!key.is_empty()).then_some(key)
    }

    fn item_key(account: Uuid, kind: TransactionKind, key: &str) -> String {
        format!("{}|{}|{}", account.uuid_string(), kind.raw_value(), key)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn fill(&self, scope: &BankTextScope, kind: TransactionKind, value: &str) -> Option<BankTextFill> {
        self.item(scope, kind, value).map(|item| item.fill.clone())
    }

    /// The pair of this account, else the latest pair of another account of the same bank.
    fn item(&self, scope: &BankTextScope, kind: TransactionKind, value: &str) -> Option<&BankTextItem> {
        let key = Self::text_key(value)?;
        if let Some(own) = self.items.get(&Self::item_key(scope.account_id, kind, &key)) {
            return Some(own);
        }
        let bank = scope.bank_id?;
        self.order
            .iter()
            .rev()
            .filter_map(|item_key| self.items.get(item_key))
            .find(|item| item.bank == Some(bank) && item.kind == kind && item.text == key)
    }

    /// Remembers what the owner filled in for a bank line; `true` when anything changed.
    pub fn learn(
        &mut self,
        scope: &BankTextScope,
        kind: TransactionKind,
        value: &str,
        fill: &BankTextFill,
        operation: Option<Uuid>,
    ) -> bool {
        let Some(key) = Self::text_key(value) else { return false };
        if fill.is_empty() {
            return false;
        }
        let item_key = Self::item_key(scope.account_id, kind, &key);
        let item = BankTextItem { account: scope.account_id, bank: scope.bank_id, kind, text: key, fill: fill.clone() };
        let mut changed = false;
        if self.items.get(&item_key) != Some(&item) {
            self.items.insert(item_key.clone(), item);
            changed = true;
        }
        self.touch(&item_key);
        if let Some(operation) = operation {
            changed = self.link(operation, &item_key) || changed;
        }
        self.trim();
        changed
    }

    /// An operation was filled from memory; a pair found through another account of the same
    /// bank is copied to this one, so a correction here does not change the other account.
    pub fn filled(&mut self, operation: Uuid, scope: &BankTextScope, kind: TransactionKind, value: &str) -> bool {
        let Some(key) = Self::text_key(value) else { return false };
        let Some(found) = self.item(scope, kind, value).map(|item| item.fill.clone()) else { return false };
        let item_key = Self::item_key(scope.account_id, kind, &key);
        let mut changed = false;
        if !self.items.contains_key(&item_key) {
            self.items.insert(
                item_key.clone(),
                BankTextItem { account: scope.account_id, bank: scope.bank_id, kind, text: key, fill: found },
            );
            changed = true;
        }
        self.touch(&item_key);
        changed = self.link(operation, &item_key) || changed;
        self.trim();
        changed
    }

    pub fn remembers(&self, operation: Uuid) -> bool {
        self.operations.get(&operation.uuid_string()).and_then(|key| self.items.get(key)).is_some()
    }

    /// The owner corrected an operation filled from memory: the pair learns the correction.
    pub fn relearn(&mut self, operation: Uuid, fill: &BankTextFill) -> bool {
        let Some(item_key) = self.operations.get(&operation.uuid_string()).cloned() else { return false };
        let Some(item) = self.items.get_mut(&item_key) else { return false };
        if fill.is_empty() || item.fill == *fill {
            return false;
        }
        item.fill = fill.clone();
        self.touch(&item_key);
        true
    }

    fn touch(&mut self, item_key: &str) {
        if self.order.last().map(String::as_str) == Some(item_key) {
            return;
        }
        self.order.retain(|key| key != item_key);
        self.order.push(item_key.to_string());
    }

    fn link(&mut self, operation: Uuid, item_key: &str) -> bool {
        let id = operation.uuid_string();
        let changed = self.operations.get(&id).map(String::as_str) != Some(item_key);
        self.operations.insert(id.clone(), item_key.to_string());
        if self.operation_order.last() != Some(&id) {
            self.operation_order.retain(|key| *key != id);
            self.operation_order.push(id);
        }
        changed
    }

    fn trim(&mut self) {
        let mut forgot = false;
        while self.order.len() > Self::CAPACITY {
            let key = self.order.remove(0);
            self.items.remove(&key);
            forgot = true;
        }
        while self.operation_order.len() > Self::OPERATIONS_CAPACITY {
            let id = self.operation_order.remove(0);
            self.operations.remove(&id);
        }
        // An operation of a forgotten pair teaches nothing any more.
        if forgot {
            let gone: BTreeSet<String> = self
                .operations
                .iter()
                .filter(|(_, key)| !self.items.contains_key(*key))
                .map(|(id, _)| id.clone())
                .collect();
            for id in &gone {
                self.operations.remove(id);
            }
            self.operation_order.retain(|id| !gone.contains(id));
        }
    }

    /// The memory as the settings keep it: JSON with sorted keys.
    pub fn encoded(&self) -> Option<String> {
        swift_json::sorted_text(self)
    }

    pub fn decoded(stored: Option<&str>) -> BankTextMemory {
        match stored.and_then(swift_json::read::<BankTextMemory>) {
            Some(memory) if memory.version <= Self::CURRENT_VERSION => memory,
            _ => BankTextMemory::default(),
        }
    }
}
