//! Port of CoreAccountingTests/AccountBalancesPropertyTests.swift: a random history of money on
//! three accounts. Next to every operation, transfer and count it writes down what that record
//! should do to the balances, by a plain model of the rules — the code under test is never
//! asked:
//!
//! * a purchase takes its amount off (account, its currency), or its charge off (account, main
//!   currency) when the account does not hold the currency and a charge is stored; income, a
//!   refund and money back put theirs on; no account means the main one;
//! * a deleted operation, a line of the books, a purchase on credit and money put into a goal or
//!   taken out of it move nothing; a purchase part of which goes to a goal moves the rest;
//! * a transfer takes the amount sent off one key and puts the amount received on another; its
//!   fee is an ordinary purchase;
//! * a balance is the latest count of accounts made by then plus every move after its moment and
//!   up to then; a count of one total counts nothing.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::dice::MoneyDice;
use common::*;
use core_accounting::accounts::account_balances::{AccountBalances, MovementSource};
use core_accounting::transfer_rules::TransferRules;
use core_kit::model::{
    BalanceKey, Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtOrigin, DebtType, ForWhom, PaymentMethod,
    PaymentMethodKind, ReconciledBalance, Reconciliation, ReconciliationKind, ReimbursementStatus, Transaction,
    TransactionEntry, TransactionKind, TransactionPart, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal, Instant, Uuid};

#[derive(Clone)]
struct Move {
    key: BalanceKey,
    at: Instant,
    amount: AmountE4,
    source: MovementSource,
    /// A journal line that knows only its day: of a count made that day nothing can be said.
    day_only: Option<core_kit::DateOnly>,
    /// A journal line with no date at all: it never counts.
    undated: bool,
}

/// A purchase part a refund can still take back from.
#[derive(Clone)]
struct Refundable {
    part_id: Uuid,
    currency: CurrencyCode,
    left: AmountE4,
    account: Uuid,
    at: Instant,
}

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}
fn eur() -> CurrencyCode {
    CurrencyCode::eur()
}

fn main_account() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Card".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    }
}
fn freedom() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "Freedom".into(),
        currency: Some(kzt()),
        other_currencies: vec![CurrencyCode::rub(), CurrencyCode::usd()],
        ..Default::default()
    }
}
fn dollars() -> PaymentMethod {
    PaymentMethod {
        id: id(3),
        name: "Dollars".into(),
        kind: PaymentMethodKind::Cash,
        currency: Some(CurrencyCode::usd()),
        ..Default::default()
    }
}
fn accounts() -> Vec<PaymentMethod> {
    vec![main_account(), freedom(), dollars()]
}

fn loan() -> Debt {
    Debt {
        id: id(200),
        direction: DebtDirection::IOwe,
        type_: DebtType::Loan,
        name: "Loan".into(),
        ..Default::default()
    }
}
fn laptop() -> Debt {
    Debt {
        id: id(201),
        direction: DebtDirection::IOwe,
        type_: DebtType::Installment,
        name: "Laptop".into(),
        payments_are_expenses: false,
        origin: DebtOrigin::Purchase,
        ..Default::default()
    }
}
fn lent() -> Debt {
    Debt {
        id: id(202),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Lent".into(),
        person_id: Some(id(300)),
        ..Default::default()
    }
}
fn friend() -> Debt {
    Debt {
        id: id(203),
        direction: DebtDirection::IOwe,
        type_: DebtType::Personal,
        name: "From a friend".into(),
        currency: CurrencyCode::usd(),
        ..Default::default()
    }
}
fn credit_card() -> Debt {
    Debt {
        id: id(204),
        direction: DebtDirection::IOwe,
        type_: DebtType::CreditCard,
        name: "Credit card".into(),
        ..Default::default()
    }
}
fn debts() -> HashMap<Uuid, Debt> {
    [loan(), laptop(), lent(), friend(), credit_card()].into_iter().map(|d| (d.id, d)).collect()
}

#[derive(Default)]
struct Piece {
    category: Option<Uuid>,
    goal: Option<Uuid>,
    reimbursable: bool,
    status: Option<ReimbursementStatus>,
    refunding: Option<Uuid>,
    for_whom: Option<ForWhom>,
    event: Option<Uuid>,
}

fn piece(amount: AmountE4, spec: Piece) -> TransactionPart {
    TransactionPart {
        category_id: spec.category,
        for_whom: spec.for_whom.unwrap_or(ForWhom::Me),
        reimbursable: spec.reimbursable,
        debtor_person_id: spec.reimbursable.then(|| id(300)),
        reimbursement_status: spec.reimbursable.then(|| spec.status.unwrap_or(ReimbursementStatus::Expected)),
        event_id: spec.event,
        goal_id: spec.goal,
        refund_of_part_id: spec.refunding,
        ..TransactionPart::new(id(0), amount)
    }
}

fn in_category(amount: AmountE4, category: Uuid) -> TransactionPart {
    piece(amount, Piece { category: Some(category), ..Default::default() })
}

#[derive(Default)]
struct Add {
    leg: Option<(CurrencyCode, AmountE4)>,
    external_id: Option<String>,
    debt_id: Option<Uuid>,
    credit_debt_id: Option<Uuid>,
    place_id: Option<Uuid>,
    deleted: bool,
}

#[derive(Clone)]
struct MoneyHistory {
    categories: Categories,
    start: Instant,
    now: Instant,
    entries: Vec<TransactionEntry>,
    transfers: Vec<Transfer>,
    moves: Vec<Move>,
    reconciliations: Vec<Reconciliation>,
    counted: Vec<ReconciledBalance>,
    refundable: Vec<Refundable>,
    journal: Vec<DebtEntry>,
    dice: MoneyDice,
    next_number: u64,
}

type Categories = std::rc::Rc<StartingCategories>;

impl MoneyHistory {
    fn new(seed: u64) -> Self {
        let mut history = MoneyHistory {
            categories: std::rc::Rc::new(StartingCategories::new()),
            start: moment("2026-03-01"),
            // Sixty days in; about a sixth of the history is still ahead of it.
            now: moment("2026-04-30").adding_seconds(23 * 3600),
            entries: vec![],
            transfers: vec![],
            moves: vec![],
            reconciliations: vec![],
            counted: vec![],
            refundable: vec![],
            journal: vec![],
            dice: MoneyDice::new(seed),
            next_number: 1000,
        };
        for _ in 0..140 {
            history.step();
        }
        history.add_counts(6);
        history
    }

    fn live_keys(&self) -> Vec<BalanceKey> {
        accounts()
            .iter()
            .flat_map(|a| a.currencies().into_iter().map(|c| BalanceKey::new(a.id, c)).collect::<Vec<_>>())
            .collect()
    }

    // MARK: building blocks

    fn number(&mut self) -> u64 {
        self.next_number += 1;
        self.next_number
    }

    /// A moment within seventy days of the start, to the minute.
    fn some_moment(&mut self) -> Instant {
        self.start.adding_seconds(self.dice.below(70 * 1440) * 60)
    }

    fn some_account(&mut self) -> PaymentMethod {
        self.dice.pick(&accounts())
    }

    fn held_by(&mut self, account: &PaymentMethod) -> CurrencyCode {
        self.dice.pick(&account.currencies())
    }

    fn not_held_by(&mut self, account: &PaymentMethod) -> CurrencyCode {
        let all = [CurrencyCode::rub(), CurrencyCode::usd(), kzt(), eur()];
        let options: Vec<CurrencyCode> = all.into_iter().filter(|c| !account.holds(c)).collect();
        self.dice.pick(&options)
    }

    /// Writes an operation; its parts get the ids `number * 10 + index`.
    fn add(
        &mut self,
        kind: TransactionKind,
        at: Instant,
        currency: CurrencyCode,
        account: Option<Uuid>,
        parts: Vec<TransactionPart>,
        extra: Add,
    ) -> TransactionEntry {
        let number = self.number();
        let mut fixed = parts;
        for (index, part) in fixed.iter_mut().enumerate() {
            part.id = id(number * 10 + index as u64);
            part.transaction_id = id(number);
        }
        let transaction = Transaction {
            id: id(number),
            place_id: extra.place_id,
            payment_method_id: account,
            account_currency: extra.leg.as_ref().map(|l| l.0.clone()),
            account_amount_e4: extra.leg.as_ref().map(|l| l.1),
            debt_id: extra.debt_id,
            credit_debt_id: extra.credit_debt_id,
            external_id: extra.external_id,
            created_at: at,
            updated_at: at,
            deleted_at: extra.deleted.then_some(at),
            ..Transaction::new(kind, at, currency, AmountE4::sum(fixed.iter().map(|p| p.amount_e4)))
        };
        let entry = TransactionEntry { transaction, parts: fixed };
        self.entries.push(entry.clone());
        entry
    }

    fn plain(
        &mut self,
        kind: TransactionKind,
        at: Instant,
        currency: CurrencyCode,
        account: Option<Uuid>,
        parts: Vec<TransactionPart>,
    ) -> TransactionEntry {
        self.add(kind, at, currency, account, parts, Add::default())
    }

    fn expect(&mut self, account: Option<Uuid>, currency: CurrencyCode, signed: AmountE4, at: Instant, from: Uuid) {
        self.moves.push(Move {
            key: BalanceKey::new(account.unwrap_or(id(1)), currency),
            at,
            amount: signed,
            source: MovementSource::Operation(from),
            day_only: None,
            undated: false,
        });
    }

    // MARK: one random record

    fn step(&mut self) {
        let at = self.some_moment();
        match self.dice.below(19) {
            0..=2 => self.purchase(at),
            3 => self.foreign_purchase(at),
            4 => self.income(at),
            5 => self.partly_for_a_goal(at),
            6 => self.only_for_a_goal(at),
            7 => self.on_credit(at),
            8 => self.line_of_the_books(at),
            9 | 10 => self.transfer(at),
            11 => self.exchange(at),
            12 | 13 => self.refund(),
            14 => self.money_back(at),
            15 => self.paid_for_somebody_or_on_a_debt(at),
            16 | 17 => self.journal_line(at),
            _ => self.deleted_or_legacy(at),
        }
    }

    /// A purchase in a currency the account holds, sometimes split, sometimes with no account.
    fn purchase(&mut self, at: Instant) {
        let account = self.some_account();
        let currency = self.held_by(&account);
        let named: Option<Uuid> = if self.dice.chance(15) { None } else { Some(account.id) };
        let split = self.dice.chance(30);
        let c = self.categories.clone();
        let parts = if split {
            let first = self.dice.amount(3000);
            let second = self.dice.amount(3000);
            vec![in_category(first, c.groceries), in_category(second, c.fuel)]
        } else {
            vec![in_category(self.dice.amount(8000), c.groceries)]
        };
        let entry = self.plain(TransactionKind::Expense, at, currency.clone(), named, parts);
        self.expect(named, currency.clone(), -entry.transaction.amount_e4, at, entry.transaction.id);
        for part in &entry.parts {
            self.refundable.push(Refundable {
                part_id: part.id,
                currency: currency.clone(),
                left: part.amount_e4,
                account: named.unwrap_or(id(1)),
                at,
            });
        }
    }

    /// A purchase in a currency the account does not hold: the account's main currency moves by
    /// the charge — or, for a row of the time before charges, its own currency moves.
    fn foreign_purchase(&mut self, at: Instant) {
        let account = self.some_account();
        let currency = self.not_held_by(&account);
        let amount = self.dice.amount(500);
        let c = self.categories.clone();
        if self.dice.chance(15) {
            let entry = self.plain(
                TransactionKind::Expense,
                at,
                currency.clone(),
                Some(account.id),
                vec![in_category(amount, c.groceries)],
            );
            self.expect(Some(account.id), currency, -amount, at, entry.transaction.id);
            return;
        }
        let charge = self.dice.amount(50_000);
        let entry = self.add(
            TransactionKind::Expense,
            at,
            currency.clone(),
            Some(account.id),
            vec![in_category(amount, c.groceries)],
            Add { leg: Some((account.main_currency(), charge)), ..Default::default() },
        );
        self.expect(Some(account.id), account.main_currency(), -charge, at, entry.transaction.id);
        self.refundable.push(Refundable {
            part_id: entry.parts[0].id,
            currency,
            left: amount,
            account: account.id,
            at,
        });
    }

    /// Income, sometimes carrying what income stored before it lost those fields: a place, an
    /// event, a person, «за другого», credit. It comes in all the same.
    fn income(&mut self, at: Instant) {
        let account = self.some_account();
        let legacy = self.dice.chance(40);
        let amount = self.dice.amount(90_000);
        let reimbursable = legacy && self.dice.chance(50);
        let c = self.categories.clone();
        let mut part = piece(
            amount,
            Piece {
                category: Some(c.salary),
                reimbursable,
                for_whom: Some(if legacy { ForWhom::Partner } else { ForWhom::Me }),
                event: legacy.then(|| id(400)),
                ..Default::default()
            },
        );
        if legacy {
            part.for_person_id = Some(id(301));
        }
        if self.dice.chance(25) {
            let currency = self.not_held_by(&account);
            let charge = self.dice.amount(90_000);
            let entry = self.add(
                TransactionKind::Income,
                at,
                currency,
                Some(account.id),
                vec![part],
                Add {
                    leg: Some((account.main_currency(), charge)),
                    credit_debt_id: legacy.then(|| loan().id),
                    place_id: legacy.then(|| id(500)),
                    ..Default::default()
                },
            );
            self.expect(Some(account.id), account.main_currency(), charge, at, entry.transaction.id);
        } else {
            let currency = self.held_by(&account);
            let entry = self.add(
                TransactionKind::Income,
                at,
                currency.clone(),
                Some(account.id),
                vec![part],
                Add {
                    credit_debt_id: legacy.then(|| loan().id),
                    place_id: legacy.then(|| id(500)),
                    ..Default::default()
                },
            );
            self.expect(Some(account.id), currency, amount, at, entry.transaction.id);
        }
    }

    /// A purchase and a contribution to a goal in one operation: only the purchase leaves. In a
    /// currency the account does not hold, the account is charged in its main currency, and only
    /// the purchase's share of that charge leaves — the share the parts' amounts give it.
    fn partly_for_a_goal(&mut self, at: Instant) {
        let account = self.some_account();
        let foreign = self.dice.chance(40);
        let currency = if foreign { self.not_held_by(&account) } else { self.held_by(&account) };
        let bought = self.dice.amount(4000);
        let saved = self.dice.amount(4000);
        let goal_first = self.dice.chance(50);
        let by_goal_id = self.dice.chance(50);
        let c = self.categories.clone();
        let goal = if by_goal_id {
            piece(saved, Piece { category: Some(c.goals), goal: Some(id(600)), ..Default::default() })
        } else {
            in_category(saved, c.goals_trip)
        };
        let spent = in_category(bought, c.groceries);
        let parts = if goal_first { vec![goal, spent] } else { vec![spent, goal] };
        let charge: Option<AmountE4> = if foreign { Some(self.dice.amount(90_000)) } else { None };
        let kind = if self.dice.chance(20) { TransactionKind::Refund } else { TransactionKind::Expense };
        let weights: Vec<AmountE4> = parts.iter().map(|p| p.amount_e4).collect();
        let entry = self.add(
            kind,
            at,
            currency.clone(),
            Some(account.id),
            parts,
            Add { leg: charge.map(|ch| (account.main_currency(), ch)), ..Default::default() },
        );
        let leaves = match charge {
            Some(charge) => charge.allocated(&weights, bought + saved)[if goal_first { 1 } else { 0 }],
            None => bought,
        };
        let sign = if entry.transaction.kind == TransactionKind::Expense { -leaves } else { leaves };
        let moved_currency = if charge.is_none() { currency } else { account.main_currency() };
        self.expect(Some(account.id), moved_currency, sign, at, entry.transaction.id);
    }

    /// Money put into a goal, or taken back out of it: it stays on the accounts.
    fn only_for_a_goal(&mut self, at: Instant) {
        let account = self.some_account();
        let c = self.categories.clone();
        let first = self.dice.amount(20_000);
        let second = self.dice.amount(20_000);
        let parts = [
            in_category(first, c.goals_trip),
            piece(second, Piece { category: Some(c.goals), goal: Some(id(601)), ..Default::default() }),
        ];
        let kind = if self.dice.chance(30) { TransactionKind::Refund } else { TransactionKind::Expense };
        let currency = self.held_by(&account);
        let take = self.dice.int(1, 2) as usize;
        self.plain(kind, at, currency, Some(account.id), parts[..take].to_vec());
    }

    /// A purchase on credit: the debt grew, no money left.
    fn on_credit(&mut self, at: Instant) {
        let c = self.categories.clone();
        let part = in_category(self.dice.amount(90_000), c.groceries);
        let debt = if self.dice.chance(50) { laptop().id } else { loan().id };
        self.add(
            TransactionKind::Expense,
            at,
            CurrencyCode::rub(),
            Some(id(1)),
            vec![part],
            Add { credit_debt_id: Some(debt), ..Default::default() },
        );
    }

    /// What the app writes to keep the books right moves no money.
    fn line_of_the_books(&mut self, at: Instant) {
        let some = Uuid::parse("00000000-0000-0000-0000-0000000000AB").unwrap();
        let text = some.to_string().to_lowercase();
        let keys = [
            (format!("reimb:{text}:surplus"), TransactionKind::Income),
            (format!("reimb:{text}:shortfall:{text}"), TransactionKind::Expense),
            (format!("reconcile:{text}"), TransactionKind::Expense),
            (format!("reconcile:{text}:{text}"), TransactionKind::Income),
            (format!("writeoff:{text}:{text}"), TransactionKind::Expense),
        ];
        let (key, kind) = self.dice.pick(&keys);
        let account = self.some_account();
        let currency = self.held_by(&account);
        let c = self.categories.clone();
        let part = in_category(self.dice.amount(5000), c.other);
        self.add(
            kind,
            at,
            currency,
            Some(account.id),
            vec![part],
            Add { external_id: Some(key), ..Default::default() },
        );
    }

    /// Money from one account and currency to another; sometimes with a fee the bank took.
    fn transfer(&mut self, at: Instant) {
        let keys = self.live_keys();
        let from = self.dice.pick(&keys);
        let others: Vec<BalanceKey> = keys.iter().filter(|k| **k != from).cloned().collect();
        let to = self.dice.pick(&others);
        let sent = self.dice.amount(30_000);
        let received = if from.currency == to.currency { sent } else { self.dice.amount(300_000) };
        let transfer_id = id(600_000 + self.number());
        self.transfers.push(Transfer {
            id: transfer_id,
            occurred_at: at,
            from_account_id: from.account_id,
            from_currency: from.currency.clone(),
            from_amount_e4: sent,
            to_account_id: to.account_id,
            to_currency: to.currency.clone(),
            to_amount_e4: received,
            ..Default::default()
        });
        self.moves.push(Move {
            key: from.clone(),
            at,
            amount: -sent,
            source: MovementSource::TransferOut(transfer_id),
            day_only: None,
            undated: false,
        });
        self.moves.push(Move {
            key: to,
            at,
            amount: received,
            source: MovementSource::TransferIn(transfer_id),
            day_only: None,
            undated: false,
        });
        if self.dice.chance(40) {
            let fee = self.dice.amount(300);
            let c = self.categories.clone();
            let entry = self.add(
                TransactionKind::Expense,
                at,
                from.currency.clone(),
                Some(from.account_id),
                vec![in_category(fee, c.fees)],
                Add { external_id: Some(TransferRules::fee_key(transfer_id)), ..Default::default() },
            );
            self.expect(Some(from.account_id), from.currency, -fee, at, entry.transaction.id);
        }
    }

    /// An exchange inside one account: rubles into tenge on Freedom.
    fn exchange(&mut self, at: Instant) {
        let sent = self.dice.amount(50_000);
        let received = self.dice.amount(300_000);
        let transfer_id = id(600_000 + self.number());
        let from = BalanceKey::new(freedom().id, CurrencyCode::rub());
        let to = BalanceKey::new(freedom().id, kzt());
        self.transfers.push(Transfer {
            id: transfer_id,
            occurred_at: at,
            from_account_id: from.account_id,
            from_currency: CurrencyCode::rub(),
            from_amount_e4: sent,
            to_account_id: to.account_id,
            to_currency: kzt(),
            to_amount_e4: received,
            ..Default::default()
        });
        self.moves.push(Move {
            key: from,
            at,
            amount: -sent,
            source: MovementSource::TransferOut(transfer_id),
            day_only: None,
            undated: false,
        });
        self.moves.push(Move {
            key: to,
            at,
            amount: received,
            source: MovementSource::TransferIn(transfer_id),
            day_only: None,
            undated: false,
        });
    }

    /// A refund of an earlier purchase, whole or part of what is left of it, onto the purchase's
    /// account or another; at its own moment, by what came onto the account.
    fn refund(&mut self) {
        let open: Vec<usize> = (0..self.refundable.len()).filter(|i| self.refundable[*i].left.raw > 0).collect();
        if open.is_empty() {
            let at = self.some_moment();
            self.purchase(at);
            return;
        }
        let index = self.dice.pick(&open);
        let bought = self.refundable[index].clone();
        let at = bought.at.adding_seconds(self.dice.int(1, 30 * 24) * 3600);
        let amount = if self.dice.chance(50) { bought.left } else { AmountE4::new(self.dice.int(1, bought.left.raw)) };
        self.refundable[index].left = bought.left - amount;
        let account = if self.dice.chance(60) {
            accounts().into_iter().find(|a| a.id == bought.account).unwrap_or_else(main_account)
        } else {
            self.some_account()
        };
        let c = self.categories.clone();
        let part =
            piece(amount, Piece { category: Some(c.groceries), refunding: Some(bought.part_id), ..Default::default() });
        if account.holds(&bought.currency) {
            let entry = self.plain(TransactionKind::Refund, at, bought.currency.clone(), Some(account.id), vec![part]);
            self.expect(Some(account.id), bought.currency, amount, at, entry.transaction.id);
        } else {
            let charge = self.dice.amount(50_000);
            let entry = self.add(
                TransactionKind::Refund,
                at,
                bought.currency.clone(),
                Some(account.id),
                vec![part],
                Add { leg: Some((account.main_currency(), charge)), ..Default::default() },
            );
            self.expect(Some(account.id), account.main_currency(), charge, at, entry.transaction.id);
        }
    }

    /// Money a person gave back, or a repayment of money lent: it comes onto the account.
    fn money_back(&mut self, at: Instant) {
        let account = self.some_account();
        let currency = self.held_by(&account);
        let amount = self.dice.amount(5000);
        let mut part = piece(amount, Piece::default());
        part.for_person_id = Some(id(300));
        let debt = if self.dice.chance(30) { Some(lent().id) } else { None };
        let entry = self.add(
            TransactionKind::Reimbursement,
            at,
            currency.clone(),
            Some(account.id),
            vec![part],
            Add { debt_id: debt, ..Default::default() },
        );
        self.expect(Some(account.id), currency, amount, at, entry.transaction.id);
    }

    /// A part paid for somebody else, whatever became of it, a payment on a debt, money lent: all
    /// of it left the account.
    fn paid_for_somebody_or_on_a_debt(&mut self, at: Instant) {
        let account = self.some_account();
        let currency = self.held_by(&account);
        let amount = self.dice.amount(6000);
        let c = self.categories.clone();
        let entry = match self.dice.below(3) {
            0 => {
                let status = self.dice.pick(ReimbursementStatus::ALL);
                self.plain(
                    TransactionKind::Expense,
                    at,
                    currency.clone(),
                    Some(account.id),
                    vec![piece(
                        amount,
                        Piece {
                            category: Some(c.groceries),
                            reimbursable: true,
                            status: Some(status),
                            for_whom: Some(ForWhom::Friends),
                            ..Default::default()
                        },
                    )],
                )
            }
            1 => {
                let debt = self.dice.pick(&[loan().id, laptop().id]);
                self.add(
                    TransactionKind::Expense,
                    at,
                    currency.clone(),
                    Some(account.id),
                    vec![in_category(amount, c.loans_car)],
                    Add { debt_id: Some(debt), ..Default::default() },
                )
            }
            _ => self.add(
                TransactionKind::Expense,
                at,
                currency.clone(),
                Some(account.id),
                vec![piece(amount, Piece::default())],
                Add { debt_id: Some(lent().id), ..Default::default() },
            ),
        };
        self.expect(Some(account.id), currency, -amount, at, entry.transaction.id);
    }

    /// A line of a debt journal. Money borrowed through the journal alone comes onto its account
    /// — the main one when it names none —, money lent that way leaves it, by the figure the
    /// account moved when it does not hold the debt's currency; the line knows its moment, or
    /// its day only, or nothing. A line with an operation, a line of another kind, a line of a
    /// debt of a purchase, and the opening line a purchase on credit wrote move nothing.
    fn journal_line(&mut self, at: Instant) {
        let line_id = id(900_000 + self.number());
        let day = CalendarContext::utc().day_of(at);
        let c = self.categories.clone();
        match self.dice.below(6) {
            0..=2 => {
                let debt = if self.dice.chance(60) { friend() } else { lent() };
                let account = if self.dice.chance(20) { None } else { Some(self.some_account()) };
                let holder = account.clone().unwrap_or_else(main_account);
                let amount = self.dice.amount(3000);
                let leg: Option<(CurrencyCode, AmountE4)> = if holder.holds(&debt.currency) {
                    None
                } else {
                    Some((holder.main_currency(), self.dice.amount(90_000)))
                };
                let timing = self.dice.below(10);
                let negative = debt.direction == DebtDirection::OwedToMe && self.dice.chance(50);
                self.journal.push(DebtEntry {
                    id: line_id,
                    debt_id: debt.id,
                    date: (6..9).contains(&timing).then_some(day),
                    amount_e4: if negative { -amount } else { amount },
                    kind: DebtEntryKind::Borrowed,
                    payment_method_id: account.as_ref().map(|a| a.id),
                    occurred_at: (timing < 6).then_some(at),
                    account_currency: leg.as_ref().map(|l| l.0.clone()),
                    account_amount_e4: leg.as_ref().map(|l| l.1),
                    ..Default::default()
                });
                let magnitude = leg.as_ref().map(|l| l.1).unwrap_or(amount);
                self.moves.push(Move {
                    key: BalanceKey::new(holder.id, leg.as_ref().map(|l| l.0.clone()).unwrap_or(debt.currency.clone())),
                    at: if timing < 6 { at } else { CalendarContext::utc().start_of_day(day) },
                    amount: if debt.direction == DebtDirection::OwedToMe { -magnitude } else { magnitude },
                    source: MovementSource::Journal(line_id),
                    day_only: (6..9).contains(&timing).then_some(day),
                    undated: timing >= 9,
                });
            }
            3 => {
                let kind = self.dice.pick(&[DebtEntryKind::Payment, DebtEntryKind::Adjustment]);
                let first = -self.dice.amount(500);
                self.journal.push(DebtEntry {
                    id: line_id,
                    debt_id: friend().id,
                    amount_e4: first,
                    kind,
                    occurred_at: Some(at),
                    ..Default::default()
                });
                let second_id = id(900_000 + self.number());
                let second = self.dice.amount(500);
                self.journal.push(DebtEntry {
                    id: second_id,
                    debt_id: friend().id,
                    amount_e4: second,
                    kind: DebtEntryKind::Borrowed,
                    transaction_id: Some(id(1)),
                    occurred_at: Some(at),
                    ..Default::default()
                });
            }
            4 => {
                let amount = self.dice.amount(90_000);
                self.journal.push(DebtEntry {
                    id: line_id,
                    debt_id: laptop().id,
                    date: Some(day),
                    amount_e4: amount,
                    kind: DebtEntryKind::Borrowed,
                    occurred_at: Some(at),
                    ..Default::default()
                });
            }
            _ => {
                // A purchase put on the credit card writes an opening line of the same day and amount.
                let amount = self.dice.amount(20_000);
                let deleted = self.dice.chance(15);
                self.add(
                    TransactionKind::Expense,
                    at,
                    CurrencyCode::rub(),
                    Some(id(1)),
                    vec![in_category(amount, c.groceries)],
                    Add { credit_debt_id: Some(credit_card().id), deleted, ..Default::default() },
                );
                self.journal.push(DebtEntry {
                    id: line_id,
                    debt_id: credit_card().id,
                    date: Some(day),
                    amount_e4: amount,
                    kind: DebtEntryKind::Borrowed,
                    ..Default::default()
                });
            }
        }
    }

    /// A deleted operation of any kind moves nothing.
    fn deleted_or_legacy(&mut self, at: Instant) {
        let account = self.some_account();
        let kind = self.dice.pick(TransactionKind::ALL);
        let currency = self.held_by(&account);
        let c = self.categories.clone();
        let part = in_category(self.dice.amount(9000), c.groceries);
        self.add(kind, at, currency, Some(account.id), vec![part], Add { deleted: true, ..Default::default() });
    }

    // MARK: counts

    /// Counts made at moments up to now, in the order of the book: most count accounts, some open
    /// them, a few are totals of the time before accounts — with rows that anchor nothing.
    fn add_counts(&mut self, count: usize) {
        let mut moments: Vec<Instant> =
            (0..count).map(|_| self.start.adding_seconds(self.dice.below(60 * 1440) * 60)).collect();
        moments.sort();
        let outside = BalanceKey::new(dollars().id, CurrencyCode::rub());
        for at in moments {
            let kind = self.dice.pick(&[
                ReconciliationKind::Accounts,
                ReconciliationKind::Accounts,
                ReconciliationKind::Accounts,
                ReconciliationKind::Opening,
                ReconciliationKind::Total,
            ]);
            let rec_number = self.number();
            self.reconciliations.push(Reconciliation {
                id: id(700_000 + rec_number),
                date: CalendarContext::utc().day_of(at),
                reconciled_at: Some(at),
                actual_total_rub_e4: AmountE4::ZERO,
                kind,
                ..Default::default()
            });
            let mut keys = self.live_keys();
            keys.push(outside.clone());
            for key in keys {
                if !self.dice.chance(55) {
                    continue;
                }
                let row_number = self.number();
                let actual = if self.dice.chance(10) { AmountE4::ZERO } else { self.dice.amount(400_000) };
                self.counted.push(ReconciledBalance {
                    id: id(800_000 + row_number),
                    reconciliation_id: id(700_000 + rec_number),
                    account_id: key.account_id,
                    currency: key.currency.clone(),
                    actual_e4: actual,
                    ..Default::default()
                });
            }
        }
    }

    // MARK: the model's answers

    /// Every count of the key that anchors a balance, in the order of the book, with its moment.
    fn anchors_of(&self, key: &BalanceKey) -> Vec<(ReconciledBalance, Instant)> {
        let by_id: HashMap<Uuid, &Reconciliation> = self.reconciliations.iter().map(|r| (r.id, r)).collect();
        self.counted
            .iter()
            .filter_map(|balance| {
                if balance.key() != *key {
                    return None;
                }
                let reconciliation = by_id.get(&balance.reconciliation_id)?;
                if reconciliation.kind == ReconciliationKind::Total {
                    return None;
                }
                Some((balance.clone(), reconciliation.reconciled_at?))
            })
            .collect()
    }

    /// The latest count of the key made by `instant`, and the moves after it and up to then.
    fn expected(&self, key: &BalanceKey, at: Instant) -> (Option<ReconciledBalance>, Vec<Move>) {
        let found = self.anchors_of(key).into_iter().rfind(|a| a.1 <= at);
        let anchor_day = found.as_ref().map(|f| CalendarContext::utc().day_of(f.1));
        let after = self
            .moves
            .iter()
            .filter(|m| {
                if m.key != *key || m.undated {
                    return false;
                }
                if let Some(day) = m.day_only
                    && Some(day) == anchor_day
                {
                    return false;
                }
                m.at <= at && found.as_ref().map(|f| m.at > f.1).unwrap_or(true)
            })
            .cloned()
            .collect();
        (found.map(|f| f.0), after)
    }

    /// The journal lines of the key left out of its balance now: those of the day of its latest
    /// count, and those with no date.
    fn left_out(&self, key: &BalanceKey) -> (i64, i64) {
        let anchor_day = self.anchors_of(key).last().map(|a| CalendarContext::utc().day_of(a.1));
        let lines: Vec<&Move> = self.moves.iter().filter(|m| m.key == *key).collect();
        (
            lines.iter().filter(|m| m.day_only.is_some() && m.day_only == anchor_day).count() as i64,
            lines.iter().filter(|m| m.undated).count() as i64,
        )
    }

    fn expected_amount(&self, key: &BalanceKey, at: Instant) -> Option<AmountE4> {
        let (anchor, after) = self.expected(key, at);
        anchor.map(|a| a.actual_e4 + AmountE4::sum(after.iter().map(|m| m.amount)))
    }

    fn expected_keys(&self) -> Vec<BalanceKey> {
        let mut keys: HashSet<BalanceKey> = self.live_keys().into_iter().collect();
        keys.extend(self.moves.iter().map(|m| m.key.clone()));
        for balance in &self.counted {
            let Some(reconciliation) = self.reconciliations.iter().find(|r| r.id == balance.reconciliation_id) else {
                continue;
            };
            if reconciliation.kind == ReconciliationKind::Total {
                continue;
            }
            keys.insert(balance.key());
        }
        let mut sorted: Vec<BalanceKey> = keys.into_iter().collect();
        sorted.sort();
        sorted
    }

    // MARK: the code under test

    fn build(&self) -> AccountBalances {
        self.build_with(None, None, None, None, None)
    }

    fn build_with(
        &self,
        entries: Option<&[TransactionEntry]>,
        transfers: Option<&[Transfer]>,
        journal: Option<&[DebtEntry]>,
        reconciliations: Option<&[Reconciliation]>,
        counted: Option<&[ReconciledBalance]>,
    ) -> AccountBalances {
        AccountBalances::build(
            entries.unwrap_or(&self.entries),
            transfers.unwrap_or(&self.transfers),
            journal.unwrap_or(&self.journal),
            &debts(),
            reconciliations.unwrap_or(&self.reconciliations),
            counted.unwrap_or(&self.counted),
            &accounts(),
            &self.categories.tree,
            self.now,
            &CalendarContext::utc(),
        )
    }
}

const SEEDS: std::ops::RangeInclusive<u64> = 1..=40;

fn check(balances: &AccountBalances, history: &MoneyHistory, seed: u64) {
    assert_eq!(balances.keys().to_vec(), history.expected_keys(), "seed {seed}");
    assert_eq!(balances.unassigned_operations(), 0, "seed {seed}");
    for key in history.expected_keys() {
        let (anchor, moves) = history.expected(&key, history.now);
        let balance = balances.get(&key);
        assert_eq!(
            balance.and_then(|b| b.anchor.as_ref().map(|a| a.id)),
            anchor.as_ref().map(|a| a.id),
            "seed {seed}, {key:?}"
        );
        assert_eq!(
            balance.map(|b| b.moved_since_anchor),
            balance.map(|_| AmountE4::sum(moves.iter().map(|m| m.amount))),
            "seed {seed}, {key:?}"
        );
        assert_eq!(
            balance.and_then(|b| b.amount_e4()),
            history.expected_amount(&key, history.now),
            "seed {seed}, {key:?}"
        );
        let got: HashSet<MovementSource> =
            balance.map(|b| b.movements.iter().map(|m| m.source).collect()).unwrap_or_default();
        let want: HashSet<MovementSource> = moves.iter().map(|m| m.source).collect();
        assert_eq!(got, want, "seed {seed}, {key:?}");
        let times: Vec<Instant> = balance.map(|b| b.movements.iter().map(|m| m.at).collect()).unwrap_or_default();
        let mut sorted = times.clone();
        sorted.sort();
        assert_eq!(times, sorted, "seed {seed}, {key:?}: moves are oldest first");
        let left = history.left_out(&key);
        assert_eq!(balance.map(|b| b.journal_lines_on_anchor_day), Some(left.0), "seed {seed}, {key:?}");
        assert_eq!(balance.map(|b| b.undated_journal_lines), Some(left.1), "seed {seed}, {key:?}");
    }
}

/// Every key: the latest count, plus every move after it and up to now — the sum, the moves
/// themselves and their order; never counted, no balance but the moves still listed.
#[test]
fn everyBalanceIsItsLatestCountPlusWhatMovedAfterIt() {
    for seed in SEEDS {
        let history = MoneyHistory::new(seed);
        check(&history.build(), &history, seed);
    }
}

/// The balance at any moment — before the first count, between counts, on the moment of a move,
/// ahead of now — follows the same rule.
#[test]
fn theBalanceAtAnyMomentFollowsTheSameRule() {
    for seed in SEEDS {
        let mut history = MoneyHistory::new(seed);
        let balances = history.build();
        let mut instants: Vec<Instant> = history.moves.iter().take(10).map(|m| m.at).collect();
        instants.extend(history.reconciliations.iter().filter_map(|r| r.reconciled_at));
        for _ in 0..12 {
            let offset = history.dice.below(80 * 1440) * 60;
            instants.push(history.start.adding_seconds(offset));
        }
        for instant in instants {
            for key in history.expected_keys() {
                assert_eq!(
                    balances.balance(&key, instant),
                    history.expected_amount(&key, instant),
                    "seed {seed}, {key:?}, {instant:?}"
                );
            }
        }
    }
}

/// The order operations and transfers are handed over in changes nothing.
#[test]
fn theOrderOfTheRecordsChangesNothing() {
    for seed in SEEDS {
        let mut history = MoneyHistory::new(seed);
        let first = history.build();
        let entries = history.dice.shuffled(&history.entries);
        let transfers = history.dice.shuffled(&history.transfers);
        assert!(history.build_with(Some(&entries), Some(&transfers), None, None, None) == first, "seed {seed}");
    }
}

/// Deleting operations takes exactly their moves out; bringing them back (⌘Z) gives the very
/// balances of before.
#[test]
fn deletingAndBringingBackIsExact() {
    for seed in SEEDS {
        let mut history = MoneyHistory::new(seed);
        let before = history.build();
        let mut gone: HashSet<Uuid> = HashSet::new();
        let mut deleted = history.entries.clone();
        for entry in deleted.iter_mut() {
            if !entry.transaction.is_deleted() && history.dice.chance(25) {
                gone.insert(entry.transaction.id);
                entry.transaction.deleted_at = Some(history.now);
            }
        }
        let mut trimmed = history.clone();
        trimmed.entries = deleted.clone();
        trimmed.moves = history
            .moves
            .iter()
            .filter(|m| match m.source {
                MovementSource::Operation(id) => !gone.contains(&id),
                _ => true,
            })
            .cloned()
            .collect();
        check(&trimmed.build(), &trimmed, seed);
        let mut restored = deleted;
        for entry in restored.iter_mut() {
            if gone.contains(&entry.transaction.id) {
                entry.transaction.deleted_at = None;
            }
        }
        assert!(history.build_with(Some(&restored), None, None, None, None) == before, "seed {seed}");
    }
}

/// Right after a count of every key the balances are the count exactly, whatever moved before.
#[test]
fn rightAfterACountTheBalancesAreTheCount() {
    for seed in SEEDS {
        let mut history = MoneyHistory::new(seed);
        let at = history.now;
        let count = Reconciliation {
            id: id(999_999),
            date: CalendarContext::utc().day_of(at),
            reconciled_at: Some(at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Accounts,
            ..Default::default()
        };
        let mut rows: Vec<ReconciledBalance> = Vec::new();
        for (index, key) in history.expected_keys().into_iter().enumerate() {
            rows.push(ReconciledBalance {
                id: id(990_000 + index as u64),
                reconciliation_id: count.id,
                account_id: key.account_id,
                currency: key.currency.clone(),
                actual_e4: history.dice.amount(100_000),
                ..Default::default()
            });
        }
        let mut all_reconciliations = history.reconciliations.clone();
        all_reconciliations.push(count);
        let mut all_counted = history.counted.clone();
        all_counted.extend(rows.iter().cloned());
        let balances = history.build_with(None, None, None, Some(&all_reconciliations), Some(&all_counted));
        for row in &rows {
            let balance = balances.get(&row.key());
            assert_eq!(balance.and_then(|b| b.amount_e4()), Some(row.actual_e4), "seed {seed}, {:?}", row.key());
            assert_eq!(balance.map(|b| b.movements.is_empty()), Some(true), "seed {seed}, {:?}", row.key());
        }
    }
}

/// Money moved between the owner's own keys in one currency is neither made nor lost: without
/// operations, the balances of a currency add up to what was counted of it.
#[test]
fn transfersInOneCurrencyNeitherMakeNorLoseMoney() {
    for seed in SEEDS {
        let history = MoneyHistory::new(seed);
        let same_currency: Vec<Transfer> = history.transfers.iter().filter(|t| !t.is_exchange()).cloned().collect();
        let balances = history.build_with(Some(&[]), Some(&same_currency), Some(&[]), Some(&[]), Some(&[]));
        let mut by_currency: HashMap<CurrencyCode, AmountE4> = HashMap::new();
        for key in balances.keys() {
            *by_currency.entry(key.currency.clone()).or_default() +=
                balances.get(key).map(|b| b.moved_since_anchor).unwrap_or(AmountE4::ZERO);
        }
        for (currency, total) in by_currency {
            assert_eq!(total, AmountE4::ZERO, "seed {seed}, {currency:?}");
        }
    }
}

/// What an operation part of which goes to a goal moves, on random splits and charges. Only the
/// parts that are not money for a goal leave the account: their share of the charge, within a
/// unit of rounding per part of the exact share; no goal part — the whole charge; only goal parts
/// — nothing at all. A refund put back the same share.
#[test]
fn onlyTheShareOfThePurchaseLeaves() {
    for seed in 1u64..=60 {
        let c = StartingCategories::new();
        let mut dice = MoneyDice::new(seed);
        let count = dice.int(2, 4) as usize;
        let mut parts: Vec<TransactionPart> = Vec::new();
        let mut goal: Vec<bool> = Vec::new();
        for index in 0..count {
            let is_goal = dice.chance(45);
            goal.push(is_goal);
            parts.push(TransactionPart {
                id: id(10 + index as u64),
                category_id: Some(if is_goal { c.goals_trip } else { c.groceries }),
                ..TransactionPart::new(id(1), dice.fine_amount(900))
            });
        }
        let total = AmountE4::sum(parts.iter().map(|p| p.amount_e4));
        let charge = dice.fine_amount(90_000);
        let kind = if dice.chance(25) { TransactionKind::Refund } else { TransactionKind::Expense };
        let entry = TransactionEntry {
            transaction: Transaction {
                id: id(1),
                payment_method_id: Some(id(1)),
                account_currency: Some(CurrencyCode::rub()),
                account_amount_e4: Some(charge),
                ..Transaction::new(kind, moment("2026-03-02"), CurrencyCode::usd(), total)
            },
            parts: parts.clone(),
        };
        let moved = AccountBalances::movement(&entry, Some(id(1)), &c.tree);
        let spent = AmountE4::sum(parts.iter().zip(&goal).filter(|(_, g)| !**g).map(|(p, _)| p.amount_e4));
        if spent.is_zero() {
            assert!(moved.is_none(), "seed {seed}");
            continue;
        }
        let moved = moved.unwrap_or_else(|| panic!("seed {seed}: a purchase part moved nothing"));
        let magnitude = if kind == TransactionKind::Expense { -moved.amount_e4 } else { moved.amount_e4 };
        assert_eq!(moved.key, BalanceKey::new(id(1), CurrencyCode::rub()), "seed {seed}");
        if spent == total {
            assert_eq!(magnitude, charge, "seed {seed}");
        } else {
            let exact = charge.decimal() * spent.decimal() / total.decimal();
            let difference = ((magnitude.decimal() - exact) * Decimal::from(10_000)).abs();
            assert!(difference <= Decimal::from(count as i64), "seed {seed}: {} vs {exact}", magnitude.decimal());
            assert!(magnitude.raw >= 0 && magnitude <= charge, "seed {seed}");
        }
    }
}
