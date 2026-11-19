//! Writing an operation from a bank's push by itself: what to do with a message (write it,
//! propose it, skip a repeat), what the notice says, the memory of what a shop's text filled
//! in before, the owner's names for shops, and the suggestion kept for a later look.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use core_kit::kit::character;
use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::learning::bank_text_memory::{BankTextFill, BankTextMemory, BankTextScope};
use core_kit::model::{Transaction, TransactionEntry, TransactionKind};
use core_kit::{AmountE4, DateOnly, Instant, Money, Uuid};

use crate::quick_entry::bank_merchants::BankMerchants;
use crate::quick_entry::bank_message::{BankBrand, BankMessage, BankOperation};

pub struct AutoEntryMemory;

impl AutoEntryMemory {
    /// What the shop's text filled in before, for an operation of the message's kind.
    pub fn fill(memory: &BankTextMemory, message: &BankMessage, scope: &BankTextScope) -> Option<BankTextFill> {
        let merchant = message.merchant.as_deref()?;
        memory.fill(scope, message.kind(), merchant)
    }

    /// Remembers what the owner filled in for the shop's text.
    pub fn learn(
        memory: &mut BankTextMemory,
        message: &BankMessage,
        entry: &TransactionEntry,
        scope: &BankTextScope,
    ) -> bool {
        let Some(merchant) = message.merchant.as_deref() else { return false };
        memory.learn(scope, message.kind(), merchant, &BankTextFill::from_entry(entry), Some(entry.id()))
    }

    /// The one operation the owner typed by hand that the message is about: same account, kind,
    /// currency, amount and day, not from a statement or a screenshot.
    pub fn hand_typed(
        message: &BankMessage,
        account: Uuid,
        day: DateOnly,
        entries: &[TransactionEntry],
        day_of: impl Fn(&Transaction) -> DateOnly,
    ) -> Option<TransactionEntry> {
        let found: Vec<&TransactionEntry> = entries
            .iter()
            .filter(|entry| {
                let t = &entry.transaction;
                !t.is_deleted()
                    && t.payment_method_id == Some(account)
                    && t.kind == message.kind()
                    && t.currency == message.money.currency
                    && t.amount_e4 == message.money.amount
                    && t.source.as_deref() != Some("statement")
                    && t.source.as_deref() != Some("screenshot")
                    && day_of(t) == day
            })
            .collect();
        if found.len() == 1 { Some(found[0].clone()) } else { None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoEntryAction {
    SkipDuplicate,
    Write,
    Propose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HiddenAccountNotices {
    Silent,
    Anonymous,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutoEntryNotice {
    None,
    Named { says_amount: bool },
    Anonymous,
}

pub struct AutoEntryPlan;

impl AutoEntryPlan {
    pub fn action(mode: AutoEntryMode, is_duplicate: bool) -> AutoEntryAction {
        if is_duplicate {
            return AutoEntryAction::SkipDuplicate;
        }
        if mode == AutoEntryMode::Immediate { AutoEntryAction::Write } else { AutoEntryAction::Propose }
    }

    /// A write that failed becomes a proposal: the message is not lost.
    pub fn after_write(succeeded: bool) -> AutoEntryAction {
        if succeeded { AutoEntryAction::Write } else { AutoEntryAction::Propose }
    }

    pub fn notice(
        action: AutoEntryAction,
        hidden_account: bool,
        hidden: HiddenAccountNotices,
        amounts_hidden: bool,
        amounts_always: bool,
    ) -> AutoEntryNotice {
        if action == AutoEntryAction::SkipDuplicate {
            return AutoEntryNotice::None;
        }
        if hidden_account {
            return match hidden {
                HiddenAccountNotices::Silent => AutoEntryNotice::None,
                HiddenAccountNotices::Anonymous => AutoEntryNotice::Anonymous,
                HiddenAccountNotices::Full => AutoEntryNotice::Named { says_amount: true },
            };
        }
        AutoEntryNotice::Named { says_amount: amounts_always || !amounts_hidden }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankBalanceMismatch {
    pub bank: Money,
    pub ledger: Money,
}

impl BankBalanceMismatch {
    pub fn difference(&self) -> AmountE4 {
        self.bank.amount - self.ledger.amount
    }
}

pub struct BankBalanceCheck;

impl BankBalanceCheck {
    /// The balance the bank reported against the books', with the operation counted in when
    /// the books do not have it yet; a credit account is not compared.
    pub fn compare(
        reported: Option<&Money>,
        ledger: Option<AmountE4>,
        includes_operation: bool,
        operation: BankOperation,
        amount: &Money,
        is_credit: bool,
    ) -> Option<BankBalanceMismatch> {
        let (reported, ledger) = (reported?, ledger?);
        if is_credit || amount.currency != reported.currency {
            return None;
        }
        let mut expected = ledger;
        if !includes_operation {
            match operation.kind() {
                TransactionKind::Expense => expected -= amount.amount,
                _ => expected += amount.amount,
            }
        }
        if expected == reported.amount {
            return None;
        }
        Some(BankBalanceMismatch { bank: reported.clone(), ledger: Money::new(expected, reported.currency.clone()) })
    }
}

/// The push and the SMS of one purchase arrive minutes apart: the second is a repeat.
#[derive(Debug, Clone, Default)]
pub struct AutoEntryRecent {
    seen: Vec<(String, Instant)>,
}

impl AutoEntryRecent {
    pub const WINDOW_SECONDS: i64 = 10 * 60;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn repeats(&mut self, fingerprint: &str, now: Instant) -> bool {
        self.seen.retain(|(_, at)| now.millis_since(*at) <= Self::WINDOW_SECONDS * 1000 && *at <= now);
        let repeated = self.seen.iter().any(|(f, _)| f == fingerprint);
        if !repeated {
            self.seen.push((fingerprint.to_string(), now));
        }
        repeated
    }
}

core_kit::string_enum! {
    pub enum AutoEntryMode {
        Propose = "propose",
        Immediate = "immediate",
    }
}

impl AutoEntryMode {
    pub const STANDARD: AutoEntryMode = AutoEntryMode::Propose;
}

/// What is kept of a message for a later look: its fields, never its text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEntrySuggestion {
    pub id: Uuid,
    #[serde(with = "swift_date")]
    pub received_at: Instant,
    pub bank: BankBrand,
    pub operation: BankOperation,
    pub money: Money,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merchant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_last4: Option<String>,
    pub is_account_digits: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<DateOnly>,
    pub line: String,
}

impl AutoEntrySuggestion {
    pub fn new(message: &BankMessage, line: &str, received_at: Instant) -> Self {
        Self::with_id(message, line, Uuid::new_v4(), received_at)
    }

    pub fn with_id(message: &BankMessage, line: &str, id: Uuid, received_at: Instant) -> Self {
        AutoEntrySuggestion {
            id,
            received_at,
            bank: message.bank,
            operation: message.operation,
            money: message.money.clone(),
            merchant: message.merchant.clone(),
            card_last4: message.card_last4.clone(),
            is_account_digits: message.is_account_digits,
            balance: message.balance.clone(),
            day: message.day,
            line: line.to_string(),
        }
    }

    pub fn kind(&self) -> TransactionKind {
        self.operation.kind()
    }

    pub fn merchant_key(&self) -> Option<String> {
        self.merchant.as_deref().and_then(AutoEntryNames::key)
    }

    /// The same purchase told by a push and by an SMS has one fingerprint.
    pub fn fingerprint(&self) -> String {
        [
            self.operation.raw_value().to_string(),
            self.money.amount.raw.to_string(),
            self.money.currency.code.clone(),
            self.card_last4.clone().unwrap_or_default(),
            self.merchant_key().unwrap_or_default(),
            self.balance.as_ref().map(|b| b.amount.raw.to_string()).unwrap_or_default(),
            self.day.map(|d| d.iso()).unwrap_or_default(),
        ]
        .join("|")
    }
}

/// A moment as Swift's `JSONEncoder` writes a `Date` by default: a number of seconds since
/// 2001-01-01 00:00 UTC. Written and read as decimal text, without binary floating point.
mod swift_date {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    use core_kit::kit::decimal_math;
    use core_kit::{Decimal, Instant};

    /// 2001-01-01 00:00 UTC in milliseconds since 1970.
    const REFERENCE_MILLIS: i64 = 978_307_200_000;

    pub fn serialize<S: Serializer>(instant: &Instant, serializer: S) -> Result<S::Ok, S::Error> {
        let seconds = Decimal::new(instant.millis - REFERENCE_MILLIS, 3).normalize();
        let number: serde_json::Number = seconds.to_string().parse().map_err(serde::ser::Error::custom)?;
        serde::Serialize::serialize(&number, serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Instant, D::Error> {
        let number = serde_json::Number::deserialize(deserializer)?;
        let seconds = decimal_math::foundation_decimal(&number.to_string()).ok_or_else(|| D::Error::custom("date"))?;
        let millis = seconds.checked_mul(Decimal::from(1000)).ok_or_else(|| D::Error::custom("date"))?;
        let millis = i64::try_from(decimal_math::round(millis, 0)).map_err(D::Error::custom)?;
        Ok(Instant::from_millis(millis.saturating_add(REFERENCE_MILLIS)))
    }
}

/// The owner's names for the shops of bank texts: «KOFEMANIYA» is «Кофемания».
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AutoEntryNames {
    names: BTreeMap<String, String>,
    order: Vec<String>,
}

impl AutoEntryNames {
    pub const SETTINGS_KEY: &'static str = "autoEntry.names";
    pub const CAPACITY: usize = 500;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn names(&self) -> &BTreeMap<String, String> {
        &self.names
    }

    pub fn order(&self) -> &[String] {
        &self.order
    }

    /// The shop's text squeezed to its letters and digits; `None` without a letter.
    pub fn key(merchant: &str) -> Option<String> {
        let key = BankMerchants::squeezed(merchant);
        if text::characters(&key).iter().any(|c| character::is_letter(c)) { Some(key) } else { None }
    }

    pub fn name(&self, merchant: &str) -> Option<String> {
        Self::key(merchant).and_then(|k| self.names.get(&k).cloned())
    }

    /// Remembers the name; a name the built-in chains already give is not stored.
    pub fn learn(&mut self, merchant: &str, name: &str) -> bool {
        let trimmed = text::trimmed(name).to_string();
        let Some(key) = Self::key(merchant) else { return false };
        if trimmed.is_empty() || !text::characters(&trimmed).iter().any(|c| character::is_letter(c)) {
            return false;
        }
        let built_in = BankMerchants::resolve(merchant, &[]).map(|r| r.name);
        if self.names.get(&key) == Some(&trimmed) {
            return false;
        }
        if !self.names.contains_key(&key)
            && let Some(built_in) = built_in
            && NameKey::fold(&built_in) == NameKey::fold(&trimmed)
        {
            return false;
        }
        self.names.insert(key.clone(), trimmed);
        self.order.retain(|k| *k != key);
        self.order.push(key);
        while self.order.len() > Self::CAPACITY {
            let oldest = self.order.remove(0);
            self.names.remove(&oldest);
        }
        true
    }

    pub fn encoded(&self) -> Option<String> {
        core_kit::kit::swift_json::sorted_text(self)
    }

    pub fn decoded(text: Option<&str>) -> AutoEntryNames {
        text.and_then(core_kit::kit::swift_json::read).unwrap_or_default()
    }
}
