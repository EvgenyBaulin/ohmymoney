//! Port of CoreAccountingTests/BulkEditModelPropertyTests.swift: bulk changes against a model of
//! the table of what each change does to each kind of operation.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::dice::MoneyDice;
use common::*;
use core_accounting::bulk_edit_rule::{BulkEdit, BulkEditRule, BulkSkip, BulkSkipReason};
use core_accounting::category_tree::CategoryTree;
use core_accounting::quality_resolver::ManualQualityHistory;
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::model::{
    Category, CategoryKind, CategorySource, ForWhom, PaymentMethod, PaymentMethodKind, Quality, QualitySource,
    ReimbursementStatus, SystemRole, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal, Uuid};

use BulkSkipReason as R;

fn goals() -> Uuid {
    id(100)
}
fn goals_trip() -> Uuid {
    id(101)
}
fn loans() -> Uuid {
    id(102)
}
fn loans_car() -> Uuid {
    id(103)
}
fn groceries() -> Uuid {
    id(110)
}
fn fuel() -> Uuid {
    id(116)
}
fn car() -> Uuid {
    id(114)
}
fn pharmacy() -> Uuid {
    id(113)
}
fn salary() -> Uuid {
    id(119)
}
fn bonus() -> Uuid {
    id(120)
}
fn old() -> Uuid {
    id(130)
}
fn old_child() -> Uuid {
    id(131)
}
fn bakery() -> Uuid {
    id(132)
}
fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

fn system() -> HashSet<Uuid> {
    HashSet::from([goals(), goals_trip(), loans(), loans_car()])
}
fn goal_categories() -> HashSet<Uuid> {
    HashSet::from([goals(), goals_trip()])
}

fn tree() -> CategoryTree {
    use CategoryKind::{Expense, Income};
    CategoryTree::new(&[
        category(goals(), None, Expense, "Goals", Some(Quality::Good), Some(SystemRole::Goals)),
        category(goals_trip(), Some(goals()), Expense, "Trip", None, None),
        category(loans(), None, Expense, "Loans", None, Some(SystemRole::Loans)),
        category(loans_car(), Some(loans()), Expense, "Car loan", None, None),
        category(groceries(), None, Expense, "Groceries", Some(Quality::Neutral), None),
        category(car(), None, Expense, "Car", Some(Quality::Neutral), None),
        category(fuel(), Some(car()), Expense, "Fuel", None, None),
        category(pharmacy(), None, Expense, "Pharmacy", Some(Quality::Good), None),
        category(salary(), None, Income, "Salary", None, None),
        category(bonus(), Some(salary()), Income, "Bonus", None, None),
        Category { archived: true, ..category(old(), None, Expense, "Old", None, None) },
        category(old_child(), Some(old()), Expense, "Old child", None, None),
        category(bakery(), Some(groceries()), Expense, "Bakery", None, None),
    ])
}

fn accounts() -> Vec<PaymentMethod> {
    vec![
        PaymentMethod {
            id: id(82),
            name: "Card".into(),
            currency: Some(CurrencyCode::rub()),
            is_default: true,
            ..Default::default()
        },
        PaymentMethod {
            id: id(83),
            name: "Cash".into(),
            kind: PaymentMethodKind::Cash,
            currency: Some(CurrencyCode::usd()),
            ..Default::default()
        },
        PaymentMethod { id: id(84), name: "Tenge".into(), currency: Some(kzt()), ..Default::default() },
        PaymentMethod {
            id: id(85),
            name: "Lari".into(),
            currency: Some(CurrencyCode::new("GEL")),
            ..Default::default()
        },
    ]
}

fn day_rate(currency: &CurrencyCode) -> Option<Decimal> {
    if *currency == CurrencyCode::usd() {
        Some(Decimal::from(90))
    } else if *currency == kzt() {
        Some(Decimal::from(18) / Decimal::from(100))
    } else {
        None
    }
}

fn rates() -> DayRates {
    DayRates::new(HashMap::from([
        (CurrencyCode::usd(), vec![DayRate::new(day("2026-01-01"), Decimal::from(90))]),
        (kzt(), vec![DayRate::new(day("2026-01-01"), Decimal::from(18) / Decimal::from(100))]),
    ]))
}

fn operations(seed: u64) -> Vec<TransactionEntry> {
    let mut dice = MoneyDice::new(seed);
    let accounts = accounts();
    let mut result = Vec::new();
    for number in 1..=40u64 {
        let kind = dice.pick(TransactionKind::ALL);
        let currency = dice.pick(&[CurrencyCode::rub(), CurrencyCode::rub(), CurrencyCode::usd(), CurrencyCode::eur()]);
        let rate = if currency == CurrencyCode::rub() {
            None
        } else if currency == CurrencyCode::usd() {
            Some(Decimal::from(dice.int(8_500, 9_500)) / Decimal::from(100))
        } else {
            Some(Decimal::from(dice.int(9_500, 10_500)) / Decimal::from(100))
        };
        let at = moment("2026-03-01").adding_seconds(dice.below(30) * 86_400);
        let goal_only = (kind == TransactionKind::Expense || kind == TransactionKind::Refund) && dice.chance(12);
        let count = if kind == TransactionKind::Reimbursement { 1 } else { dice.int(1, 3) as u64 };
        let mut parts = Vec::new();
        for index in 0..count {
            let mut goal = None;
            let category = match kind {
                TransactionKind::Income => Some(dice.pick(&[salary(), bonus()])),
                TransactionKind::Reimbursement => None,
                _ => {
                    if goal_only || dice.chance(10) {
                        goal = Some(id(600));
                        Some(goals_trip())
                    } else {
                        Some(dice.pick(&[groceries(), fuel(), loans_car(), pharmacy(), car()]))
                    }
                }
            };
            let for_others = kind == TransactionKind::Expense && goal.is_none() && dice.chance(20);
            let category_source = dice.pick(&[CategorySource::Manual, CategorySource::Model, CategorySource::History]);
            let quality = if kind.has_quality() && dice.chance(50) { Some(dice.pick(Quality::ALL)) } else { None };
            let quality_source = if kind.has_quality() && dice.chance(50) {
                Some(dice.pick(&[QualitySource::Manual, QualitySource::Category]))
            } else {
                None
            };
            let amount = dice.amount(900);
            let for_whom = dice.pick(ForWhom::ALL);
            let for_person = if dice.chance(30) { Some(id(dice.pick(&[302, 303]))) } else { None };
            let event = if dice.chance(40) { Some(id(dice.pick(&[400, 401]))) } else { None };
            let refund_of =
                (kind == TransactionKind::Refund && goal.is_none() && dice.chance(50)).then(|| id(900 + index));
            parts.push(TransactionPart {
                id: id(number * 10 + index),
                category_id: category,
                category_source,
                quality,
                quality_source,
                for_whom,
                for_person_id: for_person,
                reimbursable: for_others,
                debtor_person_id: for_others.then_some(id(301)),
                reimbursement_status: for_others.then_some(ReimbursementStatus::Expected),
                event_id: event,
                goal_id: goal,
                refund_of_part_id: refund_of,
                ..TransactionPart::new(id(number), amount)
            });
        }
        let amount = AmountE4::sum(parts.iter().map(|p| p.amount_e4));
        let rub = rate.map(|r| MoneyDice::rounded(amount.decimal() * r)).unwrap_or(amount);
        let weights: Vec<AmountE4> = parts.iter().map(|p| p.amount_e4).collect();
        for (part, share) in parts.iter_mut().zip(rub.allocated(&weights, amount)) {
            part.amount_rub_e4 = share;
        }
        let account = dice.pick(&accounts);
        let leg = if account.holds(&currency) { None } else { Some((account.main_currency(), dice.amount(90_000))) };
        let place = dice.chance(40).then_some(id(500));
        let debt = (kind == TransactionKind::Expense && dice.chance(10)).then_some(id(200));
        result.push(TransactionEntry {
            transaction: Transaction {
                id: id(number),
                rate,
                amount_rub_e4: rub,
                place_id: place,
                payment_method_id: Some(account.id),
                account_currency: leg.as_ref().map(|l| l.0.clone()),
                account_amount_e4: leg.map(|l| l.1),
                debt_id: debt,
                created_at: at,
                updated_at: at,
                ..Transaction::new(kind, at, currency, amount)
            },
            parts,
        });
    }
    result
}

fn edits(dice: &mut MoneyDice) -> Vec<BulkEdit> {
    let first = dice.pick(&[groceries(), fuel(), bonus(), goals(), old(), old_child(), bakery(), id(999)]);
    let second = dice.pick(&[salary(), pharmacy(), loans_car()]);
    let quality = dice.pick(Quality::ALL);
    let for_whom = dice.pick(ForWhom::ALL);
    let person = id(dice.pick(&[302, 304]));
    let event = dice.chance(50).then_some(id(401));
    let place = dice.chance(50).then_some(id(500));
    vec![
        BulkEdit::Category(first),
        BulkEdit::Category(second),
        BulkEdit::Refile { from: HashSet::from([groceries(), fuel(), loans_car()]), to: pharmacy() },
        BulkEdit::Quality(quality),
        BulkEdit::ForWhom(for_whom),
        BulkEdit::ForPerson(person),
        BulkEdit::Event(event),
        BulkEdit::Place(place),
        BulkEdit::PaymentMethod(Some(id(82))),
        BulkEdit::PaymentMethod(Some(id(83))),
        BulkEdit::PaymentMethod(Some(id(84))),
        BulkEdit::PaymentMethod(Some(id(85))),
    ]
}

#[allow(clippy::large_enum_variant)]
enum Expected {
    Skip(BulkSkipReason),
    Apply(TransactionEntry, Option<BulkSkipReason>),
}

fn is_goal_part(part: &TransactionPart) -> bool {
    part.goal_id.is_some() || part.category_id.is_some_and(|c| goal_categories().contains(&c))
}

fn operation_refusal(edit: &BulkEdit, transaction: &Transaction) -> Option<BulkSkipReason> {
    let kind = transaction.kind;
    match edit {
        BulkEdit::Category(target) | BulkEdit::Refile { to: target, .. } => {
            if kind == TransactionKind::Reimbursement {
                return Some(R::MoneyReturned);
            }
            if transaction.debt_id.is_some() {
                return Some(R::DebtPayment);
            }
            let known = [
                goals(),
                goals_trip(),
                loans(),
                loans_car(),
                groceries(),
                fuel(),
                car(),
                pharmacy(),
                salary(),
                bonus(),
                old(),
                old_child(),
                bakery(),
            ];
            if !known.contains(target) || [old(), old_child()].contains(target) {
                return Some(R::RetiredCategory);
            }
            if system().contains(target) {
                return Some(R::SystemCategory);
            }
            let income_category = [salary(), bonus()].contains(target);
            if income_category != (kind == TransactionKind::Income) {
                return Some(R::OtherKind);
            }
            None
        }
        BulkEdit::Quality(_) => (!kind.has_quality()).then_some(R::NoQuality),
        BulkEdit::ForWhom(_) | BulkEdit::ForPerson(_) => match kind {
            TransactionKind::Reimbursement => Some(R::MoneyReturned),
            TransactionKind::Income => Some(R::FieldNotForKind),
            _ => None,
        },
        BulkEdit::Place(_) => match kind {
            TransactionKind::Income => Some(R::IncomeHasNoPlace),
            TransactionKind::Reimbursement => Some(R::FieldNotForKind),
            _ => None,
        },
        BulkEdit::Event(_) => (!kind.has_quality()).then_some(R::FieldNotForKind),
        BulkEdit::PaymentMethod(_) => None,
    }
}

fn part_refusal(edit: &BulkEdit, part: &TransactionPart) -> Option<BulkSkipReason> {
    match edit {
        BulkEdit::Category(_) | BulkEdit::Refile { .. } => {
            if is_goal_part(part) {
                return Some(R::GoalContribution);
            }
            part.category_id.is_some_and(|c| system().contains(&c)).then_some(R::SystemCategory)
        }
        BulkEdit::Quality(_) => is_goal_part(part).then_some(R::GoalContribution),
        BulkEdit::ForWhom(_) | BulkEdit::ForPerson(_) => part.reimbursable.then_some(R::PaidForSomebodyElse),
        _ => None,
    }
}

/// `None` — no rate to charge it with; `Some(None)` — nothing charged apart.
#[allow(clippy::option_option)]
fn charge(entry: &TransactionEntry, account: &PaymentMethod) -> Option<Option<(CurrencyCode, AmountE4)>> {
    let t = &entry.transaction;
    let goal_only = (t.kind == TransactionKind::Expense || t.kind == TransactionKind::Refund)
        && entry.parts.iter().all(is_goal_part);
    if goal_only {
        return Some(None);
    }
    let leg = account.main_currency();
    if leg == t.currency || account.other_currencies.contains(&t.currency) {
        return Some(None);
    }
    if t.account_currency.as_ref() == Some(&leg)
        && let Some(kept) = t.account_amount_e4
    {
        return Some(Some((leg, kept)));
    }
    let per_unit = |currency: &CurrencyCode| {
        if *currency == CurrencyCode::rub() { Some(Decimal::from(1)) } else { day_rate(currency) }
    };
    let is_refund = t.kind == TransactionKind::Refund && entry.parts.iter().any(|p| p.refund_of_part_id.is_some());
    let own = if is_refund {
        per_unit(&t.currency)
    } else if t.currency == CurrencyCode::rub() {
        Some(Decimal::from(1))
    } else {
        t.rate
    };
    if !is_refund && leg == CurrencyCode::rub() {
        return Some(Some((leg, t.amount_rub_e4)));
    }
    let (Some(own), Some(target)) = (own, per_unit(&leg)) else { return None };
    Some(Some((leg, MoneyDice::rounded(t.amount_e4.decimal() * own / target))))
}

fn expected(edit: &BulkEdit, entry: &TransactionEntry, accounts: &[PaymentMethod]) -> Expected {
    if let Some(reason) = operation_refusal(edit, &entry.transaction) {
        return Expected::Skip(reason);
    }
    let mut target = entry.clone();
    match edit {
        BulkEdit::Place(place) => {
            target.transaction.place_id = *place;
            Expected::Apply(target, None)
        }
        BulkEdit::PaymentMethod(account_id) => {
            let Some(account) = accounts.iter().find(|a| Some(a.id) == *account_id) else {
                return Expected::Apply(target, None);
            };
            target.transaction.payment_method_id = *account_id;
            let Some(charged) = charge(entry, account) else { return Expected::Skip(R::NoRateForCharge) };
            target.transaction.account_currency = charged.as_ref().map(|c| c.0.clone());
            target.transaction.account_amount_e4 = charged.map(|c| c.1);
            Expected::Apply(target, None)
        }
        _ => {
            let mut kept = None;
            let mut reached = 0;
            for part in target.parts.iter_mut() {
                if let BulkEdit::Refile { from, .. } = edit
                    && !part.category_id.is_some_and(|c| from.contains(&c))
                {
                    continue;
                }
                if let Some(reason) = part_refusal(edit, part) {
                    kept = kept.or(Some(reason));
                    continue;
                }
                reached += 1;
                match edit {
                    BulkEdit::Category(category) | BulkEdit::Refile { to: category, .. } => {
                        part.category_id = Some(*category);
                        part.category_source = CategorySource::Manual;
                    }
                    BulkEdit::Quality(quality) => {
                        part.quality = Some(*quality);
                        part.quality_source = Some(QualitySource::Manual);
                    }
                    BulkEdit::ForWhom(for_whom) => {
                        part.for_whom = *for_whom;
                        part.for_person_id = None;
                    }
                    BulkEdit::ForPerson(person) => {
                        part.for_person_id = Some(*person);
                        if part.for_whom == ForWhom::Me {
                            part.for_whom = ForWhom::Other;
                        }
                    }
                    BulkEdit::Event(event) => part.event_id = *event,
                    _ => {}
                }
            }
            if reached == 0
                && let Some(kept) = kept
            {
                return Expected::Skip(kept);
            }
            Expected::Apply(target, kept)
        }
    }
}

fn same_values(edit: &BulkEdit, left: &TransactionEntry, right: &TransactionEntry) -> bool {
    let parts =
        |e: &TransactionEntry, f: &dyn Fn(&TransactionPart) -> String| e.parts.iter().map(f).collect::<Vec<_>>();
    let same = |f: &dyn Fn(&TransactionPart) -> String| parts(left, f) == parts(right, f);
    match edit {
        BulkEdit::Category(_) | BulkEdit::Refile { .. } => {
            same(&|p| format!("{:?}{:?}", p.category_id, p.category_source))
        }
        BulkEdit::Quality(_) => same(&|p| format!("{:?}{:?}", p.quality, p.quality_source)),
        BulkEdit::ForWhom(_) | BulkEdit::ForPerson(_) => same(&|p| format!("{:?}{:?}", p.for_whom, p.for_person_id)),
        BulkEdit::Event(_) => same(&|p| format!("{:?}", p.event_id)),
        BulkEdit::Place(_) => left.transaction.place_id == right.transaction.place_id,
        BulkEdit::PaymentMethod(_) => {
            let (l, r) = (&left.transaction, &right.transaction);
            l.payment_method_id == r.payment_method_id
                && l.account_currency == r.account_currency
                && l.account_amount_e4 == r.account_amount_e4
        }
    }
}

#[test]
fn everyOperationIsChangedSkippedOrAlreadyThere() {
    let tree = tree();
    let accounts = accounts();
    for seed in 1..=40u64 {
        let mut dice = MoneyDice::new(seed.wrapping_add(7000));
        let entries = operations(seed);
        for edit in edits(&mut dice) {
            let plan = BulkEditRule::plan(
                &edit,
                &entries,
                &tree,
                &ManualQualityHistory::new(&[]),
                &accounts,
                &rates(),
                &CalendarContext::utc(),
            );
            let changed: HashMap<Uuid, TransactionEntry> = plan.changed.iter().map(|e| (e.id(), e.clone())).collect();
            let mut skipped: HashMap<Uuid, Vec<BulkSkip>> = HashMap::new();
            for s in &plan.skipped {
                skipped.entry(s.transaction_id).or_default().push(*s);
            }
            for entry in &entries {
                let at = format!("seed {seed}, {edit:?}, operation {}", entry.id());
                match expected(&edit, entry, &accounts) {
                    Expected::Skip(reason) => {
                        assert!(!changed.contains_key(&entry.id()), "{at}: changed, expected {reason:?}");
                        assert_eq!(skipped.get(&entry.id()), Some(&vec![BulkSkip::new(entry.id(), reason)]), "{at}");
                    }
                    Expected::Apply(target, kept) => {
                        if same_values(&edit, &target, entry) {
                            if let Some(now) = changed.get(&entry.id()) {
                                let category_change = matches!(edit, BulkEdit::Category(_) | BulkEdit::Refile { .. });
                                assert!(
                                    category_change && same_values(&edit, now, &target),
                                    "{at}: changed although the value was there"
                                );
                            }
                            assert!(
                                skipped.get(&entry.id()).is_none_or(|s| s.iter().all(|s| s.is_partial)),
                                "{at}: skipped whole"
                            );
                            continue;
                        }
                        let now =
                            changed.get(&entry.id()).unwrap_or_else(|| panic!("{at}: not changed, expected a change"));
                        assert!(same_values(&edit, now, &target), "{at}: not the model's values");
                        assert_eq!(now.transaction.amount_e4, entry.transaction.amount_e4, "{at}");
                        assert_eq!(now.transaction.amount_rub_e4, entry.transaction.amount_rub_e4, "{at}");
                        assert_eq!(
                            now.parts.iter().map(|p| (p.amount_e4, p.id)).collect::<Vec<_>>(),
                            entry.parts.iter().map(|p| (p.amount_e4, p.id)).collect::<Vec<_>>(),
                            "{at}"
                        );
                        assert_eq!(now.transaction.kind, entry.transaction.kind, "{at}");
                        let partial = kept.map(|k| vec![BulkSkip { is_partial: true, ..BulkSkip::new(entry.id(), k) }]);
                        assert_eq!(skipped.get(&entry.id()).cloned(), partial, "{at}: kept parts {kept:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn theRandomListsReachEveryReason() {
    let accounts = accounts();
    let mut reasons: HashSet<BulkSkipReason> = HashSet::new();
    let mut charges: HashSet<String> = HashSet::new();
    for seed in 1..=40u64 {
        let mut dice = MoneyDice::new(seed.wrapping_add(7000));
        let entries = operations(seed);
        for edit in edits(&mut dice) {
            for entry in &entries {
                match expected(&edit, entry, &accounts) {
                    Expected::Skip(reason) => {
                        reasons.insert(reason);
                    }
                    Expected::Apply(_, kept) => {
                        if let Some(kept) = kept {
                            reasons.insert(kept);
                        }
                        let BulkEdit::PaymentMethod(account_id) = &edit else { continue };
                        let Some(account) = accounts.iter().find(|a| Some(a.id) == *account_id) else { continue };
                        let Some(Some((currency, _))) = charge(entry, account) else { continue };
                        let is_refund = entry.parts.iter().any(|p| p.refund_of_part_id.is_some());
                        if entry.transaction.account_currency.as_ref() == Some(&currency) {
                            charges.insert("kept".into());
                        } else {
                            charges.insert(format!("{} in {currency}", if is_refund { "refund" } else { "own" }));
                        }
                    }
                }
            }
        }
    }
    let wanted = [
        R::OtherKind,
        R::RetiredCategory,
        R::MoneyReturned,
        R::DebtPayment,
        R::GoalContribution,
        R::SystemCategory,
        R::NoQuality,
        R::PaidForSomebodyElse,
        R::IncomeHasNoPlace,
        R::FieldNotForKind,
        R::NoRateForCharge,
    ];
    for reason in wanted {
        assert!(reasons.contains(&reason), "{reason:?}");
    }
    for charge in ["kept", "own in RUB", "own in USD", "own in KZT", "refund in RUB", "refund in KZT"] {
        assert!(charges.contains(charge), "{charges:?}");
    }
}
