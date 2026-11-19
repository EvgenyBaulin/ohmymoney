//! Transfers between the owner's own accounts in statements: who the owner is, pairing the two
//! sides of a transfer across files, the transfers to accounts without a statement, those still on
//! the way, and the questions a statement raises.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::kit::name_key::NameKey;
use core_kit::{AmountE4, DateOnly};
use serde::{Deserialize, Serialize};

use super::statement_model::{
    ImportedOperation, StatementCounterparty, StatementMoment, StatementOperationKind, StatementStatus,
};
use super::statement_text::{collapse, phone_key};
use crate::swift_text;

/// Who the owner is to his banks: his phones, names, contracts and cards. Kept in the database (so
/// a new Mac imports at once) but never in a CSV export or a problem report, and never printed.
#[derive(Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementIdentity {
    pub phones: Vec<String>,
    pub names: Vec<String>,
    pub contract_numbers: Vec<String>,
    pub card_masks: Vec<String>,
}

impl std::fmt::Debug for StatementIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StatementIdentity(redacted)")
    }
}

impl std::fmt::Display for StatementIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StatementIdentity(redacted)")
    }
}

impl StatementIdentity {
    /// A name without its dots, collapsed and folded: «Иван П.» and «иван п» are one.
    pub fn name_key(name: &str) -> String {
        NameKey::fold(&collapse(&name.replace('.', "")))
    }

    pub fn owns(&self, counterparty: &StatementCounterparty) -> bool {
        if let Some(phone) = counterparty.phone.as_deref()
            && !phone.is_empty()
            && self.phones.iter().any(|p| phone_key(p) == phone_key(phone))
        {
            return true;
        }
        if let Some(name) = counterparty.name.as_deref()
            && !name.is_empty()
            && self.names.iter().any(|n| Self::name_key(n) == Self::name_key(name))
        {
            return true;
        }
        if let Some(contract) = counterparty.contract_ref.as_deref()
            && self.contract_numbers.iter().any(|c| swift_text::same(c, contract))
        {
            return true;
        }
        if let Some(mask) = counterparty.card_mask.as_deref() {
            let key = collapse(mask);
            if self.card_masks.iter().any(|m| collapse(m) == key) {
                return true;
            }
        }
        false
    }
}

/// One side of a possible transfer: a line of one account's statement.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementLeg {
    pub id: usize,
    pub account_key: String,
    pub bank_name: Option<String>,
    pub own_references: BTreeSet<String>,
    pub operation: ImportedOperation,
}

core_kit::string_enum! {
    pub enum Strength {
        Explicit = "explicit",
        Exact = "exact",
        Soft = "soft",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StatementTransferPair {
    pub outgoing: usize,
    pub incoming: usize,
    pub strength: Strength,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct StatementTransferResult {
    pub pairs: Vec<StatementTransferPair>,
    pub soft_pairs: Vec<StatementTransferPair>,
    pub ambiguous: Vec<Vec<usize>>,
}

pub const EXACT_WINDOW_MINUTES: i64 = 10;
pub const SOFT_WINDOW_MINUTES: i64 = 48 * 60;
pub const SOFT_WINDOW_DAYS_WITHOUT_TIME: i64 = 2;

fn is_transfer_kind(kind: StatementOperationKind) -> bool {
    use StatementOperationKind::*;
    matches!(
        kind,
        OwnContractTransferOut
            | OwnContractTransferIn
            | SbpTransferOut
            | SbpTransferIn
            | PersonTransferOut
            | PersonTransferIn
            | CardTransferOut
            | UnnamedTransferIn
    )
}

fn compatible(o: &StatementLeg, i: &StatementLeg) -> bool {
    o.account_key != i.account_key
        && o.operation.currency == i.operation.currency
        && o.operation.amount.magnitude() == i.operation.amount.magnitude()
        && bank_agrees(o.operation.counterparty.bank_name.as_deref(), i.bank_name.as_deref())
}

fn gap(o: &StatementLeg, i: &StatementLeg) -> Option<i64> {
    StatementMoment::minutes(&o.operation.moment, &i.operation.moment).map(i64::abs)
}

/// Pairs the two sides of transfers across the files of one import: first by an explicit contract
/// reference, then by equal amount within ten minutes (each the other's only nearest fit), then
/// proposals — one candidate on each side within two days.
pub fn pair(legs: &[StatementLeg]) -> StatementTransferResult {
    let mut result = StatementTransferResult::default();
    let candidates: Vec<&StatementLeg> = legs
        .iter()
        .filter(|l| is_transfer_kind(l.operation.kind) && l.operation.status != StatementStatus::Declined)
        .collect();
    let outs: Vec<&StatementLeg> = candidates.iter().copied().filter(|l| l.operation.amount.is_negative()).collect();
    let ins: Vec<&StatementLeg> = candidates
        .iter()
        .copied()
        .filter(|l| !l.operation.amount.is_negative() && !l.operation.amount.is_zero())
        .collect();
    let mut used: BTreeSet<usize> = BTreeSet::new();

    // Explicit links.
    for o in &outs {
        if o.operation.kind != StatementOperationKind::OwnContractTransferOut || used.contains(&o.id) {
            continue;
        }
        let Some(reference) = &o.operation.counterparty.contract_ref else { continue };
        let matches: Vec<&&StatementLeg> = ins
            .iter()
            .filter(|i| {
                !used.contains(&i.id)
                    && compatible(o, i)
                    && (i.own_references.contains(reference)
                        || i.operation.counterparty.contract_ref.as_ref().is_some_and(|r| o.own_references.contains(r)))
                    && gap(o, i)
                        .map(|g| g <= EXACT_WINDOW_MINUTES)
                        .unwrap_or(o.operation.moment.day == i.operation.moment.day)
            })
            .collect();
        if matches.len() == 1 {
            let other = matches[0];
            result.pairs.push(StatementTransferPair {
                outgoing: o.id,
                incoming: other.id,
                strength: Strength::Explicit,
            });
            used.insert(o.id);
            used.insert(other.id);
        }
    }

    // Equal amount and time. A pair stands only when each is the other's only nearest fit.
    let nearest = |leg: &StatementLeg, pool: &[&StatementLeg], outgoing: bool, used: &BTreeSet<usize>| -> Vec<usize> {
        let fits: Vec<&&StatementLeg> = pool
            .iter()
            .filter(|p| {
                !used.contains(&p.id)
                    && (if outgoing { compatible(leg, p) } else { compatible(p, leg) })
                    && gap(leg, p).is_some_and(|g| g <= EXACT_WINDOW_MINUTES)
            })
            .collect();
        let Some(best) = fits.iter().filter_map(|p| gap(leg, p)).min() else { return Vec::new() };
        fits.iter().filter(|p| gap(leg, p) == Some(best)).map(|p| p.id).collect()
    };
    let by_id: BTreeMap<usize, &StatementLeg> = legs.iter().map(|l| (l.id, l)).collect();
    let mut exact_ids: Vec<(usize, usize)> = Vec::new();
    let mut ambiguous_ids: BTreeSet<usize> = BTreeSet::new();
    for o in &outs {
        if used.contains(&o.id) {
            continue;
        }
        let forward = nearest(o, &ins, true, &used);
        if forward.is_empty() {
            continue;
        }
        if forward.len() == 1
            && let Some(i) = by_id.get(&forward[0])
        {
            let back = nearest(i, &outs, false, &used);
            if back.len() == 1 {
                exact_ids.push((o.id, i.id));
                continue;
            }
        }
        ambiguous_ids.insert(o.id);
        ambiguous_ids.extend(forward);
    }
    for (o, i) in exact_ids {
        if used.contains(&o) || used.contains(&i) {
            continue;
        }
        result.pairs.push(StatementTransferPair { outgoing: o, incoming: i, strength: Strength::Exact });
        used.insert(o);
        used.insert(i);
    }
    let leftover: BTreeSet<usize> = ambiguous_ids.difference(&used).copied().collect();
    if !leftover.is_empty() {
        result.ambiguous = vec![leftover.iter().copied().collect()];
    }

    // Proposals: one candidate on each side.
    let soft_fits = |o: &StatementLeg, i: &StatementLeg| -> bool {
        if !compatible(o, i) {
            return false;
        }
        match gap(o, i) {
            Some(minutes) => minutes <= SOFT_WINDOW_MINUTES,
            None => {
                StatementMoment::days(o.operation.moment.day, i.operation.moment.day).abs()
                    <= SOFT_WINDOW_DAYS_WITHOUT_TIME
            }
        }
    };
    let free_outs: Vec<&&StatementLeg> =
        outs.iter().filter(|l| !used.contains(&l.id) && !leftover.contains(&l.id)).collect();
    let free_ins: Vec<&&StatementLeg> =
        ins.iter().filter(|l| !used.contains(&l.id) && !leftover.contains(&l.id)).collect();
    for o in &free_outs {
        let fits: Vec<&&&StatementLeg> = free_ins.iter().filter(|i| soft_fits(o, i)).collect();
        if fits.len() != 1 {
            continue;
        }
        let i = fits[0];
        if free_outs.iter().filter(|other| soft_fits(other, i)).count() != 1 {
            continue;
        }
        result.soft_pairs.push(StatementTransferPair { outgoing: o.id, incoming: i.id, strength: Strength::Soft });
    }
    result
}

/// The bank a line names and the bank of the other file agree: either is missing, or one folded
/// name holds the other.
pub fn bank_agrees(named: Option<&str>, actual: Option<&str>) -> bool {
    let (Some(named), Some(actual)) = (named, actual) else { return true };
    let a = NameKey::fold(named);
    let b = NameKey::fold(actual);
    a.is_empty() || b.is_empty() || a.contains(&b) || b.contains(&a)
}

/// Own transfers to an account whose statement is not loaded, grouped by the bank they went to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementOwnAccountQuestion {
    pub bank_name: Option<String>,
    pub leg_ids: Vec<usize>,
    pub total: AmountE4,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct StatementInTransit {
    pub on_the_way: Vec<usize>,
    pub overdue: Vec<usize>,
}

pub const IN_TRANSIT_WAIT_DAYS: i64 = 5;

pub fn to_accounts_without_statement(
    legs: &[StatementLeg],
    paired: &BTreeSet<usize>,
    identity: &StatementIdentity,
) -> Vec<StatementOwnAccountQuestion> {
    let mut groups: BTreeMap<String, Vec<&StatementLeg>> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for leg in legs {
        if paired.contains(&leg.id)
            || !leg.operation.amount.is_negative()
            || leg.operation.status == StatementStatus::Declined
            || !identity.owns(&leg.operation.counterparty)
        {
            continue;
        }
        let key = NameKey::fold(leg.operation.counterparty.bank_name.as_deref().unwrap_or(""));
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(leg);
    }
    order
        .iter()
        .map(|key| {
            let group = groups.get(key).cloned().unwrap_or_default();
            StatementOwnAccountQuestion {
                bank_name: group.first().and_then(|l| l.operation.counterparty.bank_name.clone()),
                leg_ids: group.iter().map(|l| l.id).collect(),
                total: AmountE4::sum(group.iter().map(|l| l.operation.amount.magnitude())),
            }
        })
        .collect()
}

/// Outgoing own transfers no incoming line met: on the way for five days, then overdue.
pub fn in_transit(unpaired_outgoing: &[StatementLeg], today: DateOnly) -> StatementInTransit {
    let mut result = StatementInTransit::default();
    for leg in unpaired_outgoing {
        if StatementMoment::days(leg.operation.moment.day, today) <= IN_TRANSIT_WAIT_DAYS {
            result.on_the_way.push(leg.id);
        } else {
            result.overdue.push(leg.id);
        }
    }
    result
}

core_kit::string_enum! {
    pub enum StatementQuestionTopic {
        Person = "person",
        UnknownIncomingSource = "unknownIncomingSource",
        Loan = "loan",
        SelfEmployedIncome = "selfEmployedIncome",
        Merchant = "merchant",
        UnknownCard = "unknownCard",
    }
}

/// Lines of one topic and one counterparty, asked about once.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementQuestionGroup {
    pub topic: StatementQuestionTopic,
    pub key: String,
    pub indices: Vec<usize>,
    pub total: AmountE4,
    pub from: DateOnly,
    pub to: DateOnly,
    pub messages: Vec<String>,
    pub remember_by_default: bool,
}

/// The questions of a statement, grouped by topic and counterparty in order of first line.
pub fn question_groups(
    operations: &[ImportedOperation],
    self_employment_enabled: bool,
    is_answered: &dyn Fn(&ImportedOperation) -> bool,
) -> Vec<StatementQuestionGroup> {
    let mut groups: BTreeMap<String, StatementQuestionGroup> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for (index, operation) in operations.iter().enumerate() {
        if operation.status == StatementStatus::Declined || is_answered(operation) {
            continue;
        }
        let Some(topic) = topic(operation, self_employment_enabled) else { continue };
        let cp = &operation.counterparty;
        let raw = cp
            .phone
            .as_deref()
            .map(phone_key)
            .or_else(|| cp.name.as_deref().map(StatementIdentity::name_key))
            .unwrap_or_else(|| operation.place_key());
        let key = format!("{}|{}", topic.raw_value(), raw);
        let group = groups.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            StatementQuestionGroup {
                topic,
                key: raw.clone(),
                indices: Vec::new(),
                total: AmountE4::ZERO,
                from: operation.moment.day,
                to: operation.moment.day,
                messages: Vec::new(),
                remember_by_default: topic != StatementQuestionTopic::Person
                    && topic != StatementQuestionTopic::UnknownIncomingSource,
            }
        });
        group.indices.push(index);
        group.total += operation.amount;
        group.from = group.from.min(operation.moment.day);
        group.to = group.to.max(operation.moment.day);
        if let Some(message) = &operation.message
            && !message.is_empty()
            && !group.messages.iter().any(|m| swift_text::same(m, message))
        {
            group.messages.push(message.clone());
        }
    }
    order.iter().filter_map(|key| groups.get(key).cloned()).collect()
}

pub fn topic(operation: &ImportedOperation, self_employment_enabled: bool) -> Option<StatementQuestionTopic> {
    use StatementOperationKind::*;
    match operation.kind {
        PersonTransferOut | PersonTransferIn | SbpTransferOut => Some(StatementQuestionTopic::Person),
        SbpTransferIn | UnnamedTransferIn => Some(StatementQuestionTopic::UnknownIncomingSource),
        LoanProceeds | LoanRepayment => Some(StatementQuestionTopic::Loan),
        ContractIncome => self_employment_enabled.then_some(StatementQuestionTopic::SelfEmployedIncome),
        CardTransferOut => Some(StatementQuestionTopic::UnknownCard),
        Purchase | ServicePayment | RawCardLine | CardCredit | Unknown => Some(StatementQuestionTopic::Merchant),
        _ => None,
    }
}
