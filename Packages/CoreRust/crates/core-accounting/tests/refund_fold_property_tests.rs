//! Port of CoreAccountingTests/RefundFoldPropertyTests.swift: refunds folded into their
//! purchases, against a model, and the rubles a refund stores.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::dice::MoneyDice;
use common::*;
use core_accounting::debt_rules::DebtRules;
use core_accounting::my_expenses_rule::MyExpensesRule;
use core_accounting::refund_index::RefundIndex;
use core_accounting::refund_rules::{RefundError, RefundRules};
use core_accounting::row_totals::RowTotals;
use core_kit::model::{
    Debt, DebtDirection, DebtOrigin, DebtType, ForWhom, ReimbursementStatus, Transaction, TransactionEntry,
    TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant, Uuid, Zone};

struct RefundBook {
    categories: StartingCategories,
    debts: HashMap<Uuid, Debt>,
    start: Instant,
    entries: Vec<TransactionEntry>,
    edited: HashSet<Uuid>,
    dice: MoneyDice,
    next: u64,
}

fn ratio(value: i64) -> Decimal {
    Decimal::from(value) / Decimal::from(10_000)
}

impl RefundBook {
    fn new(seed: u64) -> RefundBook {
        let laptop = Debt {
            id: id(201),
            payments_are_expenses: false,
            origin: DebtOrigin::Purchase,
            ..Debt::new(DebtDirection::IOwe, DebtType::Installment, "Laptop")
        };
        let loan = Debt { id: id(200), ..Debt::new(DebtDirection::IOwe, DebtType::Loan, "Loan") };
        let mut book = RefundBook {
            categories: StartingCategories::new(),
            debts: HashMap::from([(laptop.id, laptop), (loan.id, loan)]),
            start: moment("2026-01-01"),
            entries: Vec::new(),
            edited: HashSet::new(),
            dice: MoneyDice::new(seed),
            next: 1000,
        };
        for _ in 0..90 {
            match book.dice.below(13) {
                0..=3 => book.purchase(),
                4..=6 => book.refund(),
                7 => book.edit_rate(),
                8 => book.delete_something(),
                9 => book.grow_part(),
                10 => book.edit_refund_amount(),
                11 => book.delete_purchase_under_its_refunds(),
                _ => book.refund_of_no_purchase(),
            }
        }
        book
    }

    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn some_day(&mut self) -> Instant {
        let days = self.dice.below(120);
        let seconds = self.dice.below(86_400);
        self.start.adding_seconds(days * 86_400 + seconds)
    }

    fn index(&self) -> RefundIndex {
        RefundIndex::new(&self.entries, &self.debts)
    }

    fn purchase(&mut self) {
        let number = self.number();
        let currency =
            self.dice.pick(&[CurrencyCode::rub(), CurrencyCode::rub(), CurrencyCode::usd(), CurrencyCode::new("EUR")]);
        let rate = if currency == CurrencyCode::rub() { None } else { Some(ratio(self.dice.int(700_000, 1_109_999))) };
        let count = self.dice.int(1, 3) as u64;
        let mut parts = Vec::new();
        for index in 0..count {
            let for_goal = self.dice.chance(10);
            let for_others = !for_goal && self.dice.chance(12);
            let amount =
                if currency == CurrencyCode::rub() { self.dice.amount(20_000) } else { self.dice.fine_amount(900) };
            let status = if for_others {
                Some(self.dice.pick(&[
                    ReimbursementStatus::Expected,
                    ReimbursementStatus::Returned,
                    ReimbursementStatus::WrittenOff,
                ]))
            } else {
                None
            };
            parts.push(TransactionPart {
                id: id(number * 10 + index),
                category_id: Some(if for_goal { self.categories.goals_trip } else { self.categories.groceries }),
                for_whom: if for_others { ForWhom::Friends } else { ForWhom::Me },
                reimbursable: for_others,
                debtor_person_id: for_others.then_some(id(300)),
                reimbursement_status: status,
                ..TransactionPart::new(id(number), amount)
            });
        }
        let amount = AmountE4::sum(parts.iter().map(|p| p.amount_e4));
        let rub = rate.map(|r| MoneyDice::rounded(amount.decimal() * r)).unwrap_or(amount);
        let weights: Vec<AmountE4> = parts.iter().map(|p| p.amount_e4).collect();
        let shares = rub.allocated(&weights, amount);
        for (part, share) in parts.iter_mut().zip(shares) {
            part.amount_rub_e4 = share;
        }
        let debt_roll = self.dice.below(20);
        let at = self.some_day();
        self.entries.push(TransactionEntry {
            transaction: Transaction {
                id: id(number),
                rate,
                amount_rub_e4: rub,
                payment_method_id: Some(id(1)),
                debt_id: (debt_roll == 0).then_some(id(200)),
                credit_debt_id: (debt_roll == 1).then_some(id(201)),
                created_at: at,
                updated_at: at,
                ..Transaction::new(TransactionKind::Expense, at, currency, amount)
            },
            parts,
        });
    }

    fn refund(&mut self) {
        let index = self.index();
        let mut open: Vec<(TransactionEntry, TransactionPart)> = Vec::new();
        for entry in &self.entries {
            for part in &entry.parts {
                if RefundRules::is_refundable(part, entry, &self.categories.tree, None)
                    && RefundRules::remaining(part, &index).raw > 0
                {
                    open.push((entry.clone(), part.clone()));
                }
            }
        }
        if open.is_empty() {
            return self.purchase();
        }
        let (purchase, part) = self.dice.pick(&open);
        let left = RefundRules::remaining(&part, &index);
        let amount = if self.dice.chance(40) { None } else { Some(AmountE4::new(self.dice.int(1, left.raw))) };
        let at = purchase.transaction.occurred_at.adding_seconds(self.dice.int(1, 60) * 86_400);
        let draft = RefundRules::draft(&part, &purchase, amount, at, None, &index, &self.categories.tree)
            .unwrap_or_else(|error| panic!("a refund of what is left was refused: {error:?}"));
        let before = RefundRules::refunded_before(&part, &index);
        let refund_id = id(self.number());
        let refund = draft
            .materialize(refund_id, at, &Zone::utc(), &|taken| Ok(RefundRules::rubles(taken, &part, before)))
            .unwrap_or_else(|error| panic!("a refund of what is left was refused: {error:?}"));
        self.entries.push(refund);
    }

    fn edit_rate(&mut self) {
        let foreign: Vec<usize> = (0..self.entries.len())
            .filter(|i| {
                let t = &self.entries[*i].transaction;
                t.kind == TransactionKind::Expense && t.currency != CurrencyCode::rub() && !t.is_deleted()
            })
            .collect();
        if foreign.is_empty() {
            return;
        }
        let position = self.dice.pick(&foreign);
        let rate = ratio(self.dice.int(300_000, 1_500_000));
        let entry = &mut self.entries[position];
        entry.transaction.rate = Some(rate);
        entry.transaction.amount_rub_e4 = MoneyDice::rounded(entry.transaction.amount_e4.decimal() * rate);
        let weights: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_e4).collect();
        let shares = entry.transaction.amount_rub_e4.allocated(&weights, entry.transaction.amount_e4);
        for (part, share) in entry.parts.iter_mut().zip(shares) {
            part.amount_rub_e4 = share;
            self.edited.insert(part.id);
        }
    }

    fn delete_something(&mut self) {
        let index = self.index();
        let candidates: Vec<usize> = (0..self.entries.len())
            .filter(|i| {
                let entry = &self.entries[*i];
                if entry.transaction.is_deleted() {
                    return false;
                }
                if entry.transaction.kind == TransactionKind::Refund {
                    return true;
                }
                entry.parts.iter().all(|p| index.refunds(p.id).is_empty())
            })
            .collect();
        if candidates.is_empty() {
            return;
        }
        let position = self.dice.pick(&candidates);
        self.entries[position].transaction.deleted_at = Some(self.entries[position].transaction.occurred_at);
    }

    fn grow_part(&mut self) {
        let purchases: Vec<usize> = (0..self.entries.len())
            .filter(|i| {
                self.entries[*i].transaction.kind == TransactionKind::Expense
                    && !self.entries[*i].transaction.is_deleted()
            })
            .collect();
        if purchases.is_empty() {
            return;
        }
        let position = self.dice.pick(&purchases);
        let part_index = self.dice.below(self.entries[position].parts.len() as i64) as usize;
        let rub = self.entries[position].transaction.currency == CurrencyCode::rub();
        let more = if rub { self.dice.amount(3000) } else { self.dice.fine_amount(200) };
        let entry = &mut self.entries[position];
        entry.parts[part_index].amount_e4 += more;
        entry.transaction.amount_e4 += more;
        let rate = entry.transaction.rate.unwrap_or(Decimal::from(1));
        entry.transaction.amount_rub_e4 = if rub {
            entry.transaction.amount_e4
        } else {
            MoneyDice::rounded(entry.transaction.amount_e4.decimal() * rate)
        };
        let weights: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_e4).collect();
        let shares = entry.transaction.amount_rub_e4.allocated(&weights, entry.transaction.amount_e4);
        for (part, share) in entry.parts.iter_mut().zip(shares) {
            part.amount_rub_e4 = share;
            if !rub {
                self.edited.insert(part.id);
            }
        }
    }

    fn edit_refund_amount(&mut self) {
        let index = self.index();
        let parts = self.purchase_parts();
        let refunds: Vec<usize> = (0..self.entries.len())
            .filter(|i| {
                let entry = &self.entries[*i];
                if entry.transaction.is_deleted() || entry.transaction.kind != TransactionKind::Refund {
                    return false;
                }
                let Some(target) = entry.parts.first().and_then(|p| p.refund_of_part_id) else { return false };
                parts.contains_key(&target)
            })
            .collect();
        if refunds.is_empty() {
            return;
        }
        let position = self.dice.pick(&refunds);
        let Some(target) = self.entries[position].parts[0].refund_of_part_id else { return };
        let Some((_, purchase_part)) = parts.get(&target) else { return };
        let own = self.entries[position].parts[0].amount_e4;
        let own_rub = self.entries[position].parts[0].amount_rub_e4;
        let others = index.refunded(target) - own;
        let limit = purchase_part.amount_e4 - others;
        if limit.raw <= 0 {
            return;
        }
        let amount = AmountE4::new(self.dice.int(1, limit.raw));
        let rubles = RefundRules::rubles(amount, purchase_part, (others, index.refunded_stored_rub(target) - own_rub));
        let entry = &mut self.entries[position];
        entry.parts[0].amount_e4 = amount;
        entry.parts[0].amount_rub_e4 = rubles;
        entry.transaction.amount_e4 = amount;
        entry.transaction.amount_rub_e4 = rubles;
    }

    fn delete_purchase_under_its_refunds(&mut self) {
        let index = self.index();
        let candidates: Vec<usize> = (0..self.entries.len())
            .filter(|i| {
                let entry = &self.entries[*i];
                !entry.transaction.is_deleted()
                    && entry.transaction.kind == TransactionKind::Expense
                    && entry.parts.iter().any(|p| !index.refunds(p.id).is_empty())
            })
            .collect();
        if candidates.is_empty() {
            return;
        }
        let position = self.dice.pick(&candidates);
        self.entries[position].transaction.deleted_at = Some(self.entries[position].transaction.occurred_at);
    }

    fn refund_of_no_purchase(&mut self) {
        let number = self.number();
        let amount = self.dice.amount(3000);
        let at = self.some_day();
        self.entries.push(TransactionEntry {
            transaction: Transaction {
                id: id(number),
                payment_method_id: Some(id(1)),
                created_at: at,
                updated_at: at,
                ..Transaction::new(TransactionKind::Refund, at, CurrencyCode::rub(), amount)
            },
            parts: vec![TransactionPart {
                id: id(number * 10),
                category_id: Some(self.categories.groceries),
                ..TransactionPart::new(id(number), amount)
            }],
        });
    }

    fn live(&self) -> Vec<TransactionEntry> {
        self.entries.iter().filter(|e| !e.transaction.is_deleted()).cloned().collect()
    }

    fn purchase_parts(&self) -> HashMap<Uuid, (TransactionEntry, TransactionPart)> {
        let mut result = HashMap::new();
        for entry in self.live().into_iter().filter(|e| e.transaction.kind == TransactionKind::Expense) {
            for part in &entry.parts {
                result.insert(part.id, (entry.clone(), part.clone()));
            }
        }
        result
    }

    fn refunded(&self) -> HashMap<Uuid, AmountE4> {
        let parts = self.purchase_parts();
        let mut result: HashMap<Uuid, AmountE4> = HashMap::new();
        for entry in self.live().iter().filter(|e| e.transaction.kind == TransactionKind::Refund) {
            for part in &entry.parts {
                let Some(target) = part.refund_of_part_id.filter(|t| parts.contains_key(t)) else { continue };
                *result.entry(target).or_default() += part.amount_e4;
            }
        }
        result
    }

    fn is_mine(&self, part: &TransactionPart, transaction: &Transaction) -> bool {
        if let Some(debt) = transaction.debt_id.and_then(|d| self.debts.get(&d))
            && !DebtRules::payment_is_expense(debt)
        {
            return false;
        }
        if let Some(debt) = transaction.credit_debt_id.and_then(|d| self.debts.get(&d))
            && DebtRules::payment_is_expense(debt)
        {
            return false;
        }
        !part.reimbursable || part.reimbursement_status == Some(ReimbursementStatus::WrittenOff)
    }

    fn spending(&self) -> HashMap<Uuid, AmountE4> {
        let parts = self.purchase_parts();
        let refunded = self.refunded();
        let mut result = HashMap::new();
        for entry in self.live() {
            for part in &entry.parts {
                let value = match entry.transaction.kind {
                    TransactionKind::Expense => {
                        if !self.is_mine(part, &entry.transaction) {
                            AmountE4::ZERO
                        } else {
                            let taken = refunded.get(&part.id).copied().unwrap_or_default();
                            part.amount_rub_e4 - MoneyDice::share(part.amount_rub_e4, taken, part.amount_e4)
                        }
                    }
                    TransactionKind::Refund => {
                        let linked = part.refund_of_part_id.is_some_and(|t| parts.contains_key(&t));
                        if linked { AmountE4::ZERO } else { -part.amount_rub_e4 }
                    }
                    _ => AmountE4::ZERO,
                };
                result.insert(part.id, value);
            }
        }
        result
    }
}

#[test]
fn everyPartKnowsWhatWasTakenBackFromIt() {
    for seed in 1..=40u64 {
        let book = RefundBook::new(seed);
        let index = book.index();
        let refunded = book.refunded();
        for (part_id, (_, part)) in book.purchase_parts() {
            let taken = refunded.get(&part_id).copied().unwrap_or_default();
            assert_eq!(index.refunded(part_id), taken, "seed {seed}");
            let rub = if taken.is_zero() {
                AmountE4::ZERO
            } else {
                MoneyDice::share(part.amount_rub_e4, taken, part.amount_e4)
            };
            assert_eq!(index.refunded_rub(part_id), rub, "seed {seed}");
            assert_eq!(RefundRules::remaining(&part, &index), part.amount_e4 - taken, "seed {seed}");
            assert!(taken <= part.amount_e4, "seed {seed}: more refunded than bought");
            if taken == part.amount_e4 {
                assert_eq!(index.refunded_rub(part_id), part.amount_rub_e4, "seed {seed}");
            }
        }
    }
}

#[test]
fn theTotalIsThePurchasesMadeCheaper() {
    for seed in 1..=40u64 {
        let book = RefundBook::new(seed);
        let expected = AmountE4::sum(book.spending().values().copied());
        let totals = RowTotals::from_entries(&book.entries, &book.debts, &book.index());
        assert_eq!(totals.my_expenses, expected, "seed {seed}");
    }
}

#[test]
fn anySelectionAddsUpToItsOwnParts() {
    for seed in 1..=40u64 {
        let mut book = RefundBook::new(seed);
        let spending = book.spending();
        let index = book.index();
        for _ in 0..8 {
            let mut chosen = Vec::new();
            for entry in book.entries.clone() {
                if book.dice.chance(30) {
                    chosen.push(entry);
                }
            }
            let expected = AmountE4::sum(
                chosen
                    .iter()
                    .filter(|e| !e.transaction.is_deleted())
                    .flat_map(|e| e.parts.iter())
                    .map(|p| spending.get(&p.id).copied().unwrap_or_default()),
            );
            let totals = RowTotals::from_entries(&chosen, &book.debts, &index);
            assert_eq!(totals.my_expenses, expected, "seed {seed}");
        }
    }
}

#[test]
fn aWholeRefundLeavesNothingAndStoresEveryRuble() {
    for seed in 1..=40u64 {
        let book = RefundBook::new(seed);
        let index = book.index();
        let spending = book.spending();
        let live = book.live();
        for (part_id, (entry, part)) in book.purchase_parts() {
            if index.refunded(part_id) != part.amount_e4 {
                continue;
            }
            assert_eq!(index.refunded_rub(part_id), part.amount_rub_e4, "seed {seed}");
            if book.is_mine(&part, &entry.transaction) {
                assert_eq!(spending.get(&part_id), Some(&AmountE4::ZERO), "seed {seed}");
                let t = &entry.transaction;
                let contribution = MyExpensesRule::contribution(
                    &part,
                    t,
                    t.debt_id.and_then(|d| book.debts.get(&d)),
                    t.credit_debt_id.and_then(|d| book.debts.get(&d)),
                ) + index.moved_contribution(part_id);
                assert_eq!(contribution, AmountE4::ZERO, "seed {seed}");
            }
            if book.edited.contains(&part_id) {
                continue;
            }
            let stored = AmountE4::sum(
                live.iter()
                    .filter(|e| e.transaction.kind == TransactionKind::Refund)
                    .flat_map(|e| e.parts.iter())
                    .filter(|p| p.refund_of_part_id == Some(part_id))
                    .map(|p| p.amount_rub_e4),
            );
            assert_eq!(stored, part.amount_rub_e4, "seed {seed}");
        }
    }
}

#[test]
fn theRefundsOfAPartAreListedOldestFirst() {
    for seed in 1..=40u64 {
        let book = RefundBook::new(seed);
        let index = book.index();
        let parts = book.purchase_parts();
        let mut expected: HashMap<Uuid, Vec<TransactionEntry>> = HashMap::new();
        for entry in book.live().into_iter().filter(|e| e.transaction.kind == TransactionKind::Refund) {
            for part in &entry.parts {
                match part.refund_of_part_id.filter(|t| parts.contains_key(t)) {
                    None => assert!(!index.is_linked(part.id), "seed {seed}"),
                    Some(target) => {
                        assert_eq!(index.purchase_part(part.id), Some(target), "seed {seed}");
                        expected.entry(target).or_default().push(entry.clone());
                    }
                }
            }
        }
        for (part_id, mut refunds) in expected {
            refunds.sort_by(|a, b| {
                (a.transaction.occurred_at, a.id().to_string()).cmp(&(b.transaction.occurred_at, b.id().to_string()))
            });
            assert_eq!(index.refunds(part_id), refunds.iter().map(|e| e.id()).collect::<Vec<_>>(), "seed {seed}");
        }
    }
}

#[test]
fn aRefundStopsAtWhatIsLeft() {
    for seed in 1..=40u64 {
        let book = RefundBook::new(seed);
        let index = book.index();
        let tree = &book.categories.tree;
        for entry in book.live().iter().filter(|e| e.transaction.kind == TransactionKind::Expense) {
            for part in entry.parts.iter().filter(|p| RefundRules::is_refundable(p, entry, tree, None)) {
                let left = RefundRules::remaining(part, &index);
                let draft = |amount: Option<AmountE4>| {
                    RefundRules::draft(part, entry, amount, entry.transaction.occurred_at, None, &index, tree)
                };
                assert_eq!(
                    draft(Some(AmountE4::new(left.raw + 1))).err(),
                    Some(RefundError::ExceedsRemaining),
                    "seed {seed}"
                );
                if left.raw <= 0 {
                    assert_eq!(draft(None).err(), Some(RefundError::ExceedsRemaining), "seed {seed}");
                    continue;
                }
                let whole = draft(None).unwrap();
                assert_eq!(whole.amount, left, "seed {seed}");
                assert_eq!(whole.currency, entry.transaction.currency, "seed {seed}");
                assert_eq!(whole.rate, entry.transaction.rate, "seed {seed}");
                assert_eq!(
                    whole.parts.iter().map(|p| p.refund_of_part_id).collect::<Vec<_>>(),
                    vec![Some(part.id)],
                    "seed {seed}"
                );
                assert_eq!(whole.payment_method_id, entry.transaction.payment_method_id, "seed {seed}");
            }
        }
    }
}

fn plain_part(rubles: i64) -> TransactionPart {
    TransactionPart {
        category_id: Some(StartingCategories::new().groceries),
        amount_rub_e4: money(rubles),
        ..TransactionPart::new(id(1), money(100))
    }
}

#[test]
fn aRefundNeverStoresRublesBelowZero() {
    assert_eq!(RefundRules::rubles(money(10), &plain_part(5000), (money(90), money(8100))), money(500));
}

#[test]
fn aRefundCompletingAPartWithNoRublesLeftStoresItsShare() {
    assert_eq!(RefundRules::rubles(money(50), &plain_part(4500), (money(50), money(4500))), money(2250));
}

#[test]
fn everyRefundOfMoneyStoresRublesAboveZero() {
    for seed in 1..=40u64 {
        let book = RefundBook::new(seed);
        for entry in book.live().iter().filter(|e| e.transaction.kind == TransactionKind::Refund) {
            assert!(entry.transaction.amount_rub_e4.raw > 0, "seed {seed}");
            for part in &entry.parts {
                assert!(part.amount_rub_e4.raw > 0, "seed {seed}");
            }
        }
    }
}

#[test]
fn noRefundStoresRublesBelowZero() {
    for seed in 1..=40u64 {
        let book = RefundBook::new(seed);
        for entry in book.live().iter().filter(|e| e.transaction.kind == TransactionKind::Refund) {
            assert!(entry.transaction.amount_rub_e4.raw >= 0, "seed {seed}");
            for part in &entry.parts {
                assert!(part.amount_rub_e4.raw >= 0, "seed {seed}");
            }
        }
    }
}
