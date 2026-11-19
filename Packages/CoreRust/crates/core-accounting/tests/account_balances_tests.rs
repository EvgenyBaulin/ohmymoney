//! Port of CoreAccountingTests/AccountBalancesTests.swift: the money on each account and
//! currency — the latest count plus what moved after it.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::dice::MoneyDice;
use common::*;
use core_accounting::accounts::account_balances::{
    AccountBalances, AccountMovement, CreditOpening, MovementSource, MovementTiming,
};
use core_accounting::debt_rules::DebtRules;
use core_kit::model::{
    BalanceKey, Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtOrigin, DebtType, PaymentMethod, PaymentMethodKind,
    ReconciledBalance, Reconciliation, ReconciliationKind, ReimbursementStatus, Transaction, TransactionEntry,
    TransactionKind, TransactionPart, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};

type Count = (Reconciliation, Vec<ReconciledBalance>);

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

/// The main card holds rubles, the cash holds rubles and dollars, the tenge card tenge.
fn card() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Card".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    }
}
fn cash() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "Cash".into(),
        kind: PaymentMethodKind::Cash,
        currency: Some(CurrencyCode::rub()),
        other_currencies: vec![CurrencyCode::usd()],
        ..Default::default()
    }
}
fn tenge() -> PaymentMethod {
    PaymentMethod { id: id(3), name: "Tenge".into(), currency: Some(kzt()), ..Default::default() }
}

fn key(account: Uuid) -> BalanceKey {
    BalanceKey::new(account, CurrencyCode::rub())
}
fn key_in(account: Uuid, currency: CurrencyCode) -> BalanceKey {
    BalanceKey::new(account, currency)
}

fn at(iso: &str) -> Instant {
    at_hour(iso, 12)
}
fn at_hour(iso: &str, hour: i64) -> Instant {
    moment(iso).adding_seconds(hour * 3600)
}

fn lower(number: u64) -> String {
    id(number).to_string().to_lowercase()
}

/// One operation of one part, as the app stores it; its part is `id(number * 10)`.
struct Op {
    number: u64,
    amount: i64,
    kind: TransactionKind,
    on: &'static str,
    hour: i64,
    currency: CurrencyCode,
    account: Option<Uuid>,
    leg: Option<(CurrencyCode, i64)>,
    external_id: Option<String>,
    credit_debt_id: Option<Uuid>,
    debt_id: Option<Uuid>,
    category: Option<Uuid>,
    for_others: Option<ReimbursementStatus>,
    refunding: Option<Uuid>,
    deleted: bool,
}

fn op(number: u64, amount: i64, on: &'static str) -> Op {
    Op {
        number,
        amount,
        kind: TransactionKind::Expense,
        on,
        hour: 12,
        currency: CurrencyCode::rub(),
        account: Some(id(1)),
        leg: None,
        external_id: None,
        credit_debt_id: None,
        debt_id: None,
        category: None,
        for_others: None,
        refunding: None,
        deleted: false,
    }
}

impl Op {
    fn kind(mut self, kind: TransactionKind) -> Self {
        self.kind = kind;
        self
    }
    fn hour(mut self, hour: i64) -> Self {
        self.hour = hour;
        self
    }
    fn currency(mut self, currency: CurrencyCode) -> Self {
        self.currency = currency;
        self
    }
    fn account(mut self, account: Option<Uuid>) -> Self {
        self.account = account;
        self
    }
    fn leg(mut self, currency: CurrencyCode, amount: i64) -> Self {
        self.leg = Some((currency, amount));
        self
    }
    fn external(mut self, external_id: String) -> Self {
        self.external_id = Some(external_id);
        self
    }
    fn credit(mut self, debt: Uuid) -> Self {
        self.credit_debt_id = Some(debt);
        self
    }
    fn debt(mut self, debt: Uuid) -> Self {
        self.debt_id = Some(debt);
        self
    }
    fn category(mut self, category: Uuid) -> Self {
        self.category = Some(category);
        self
    }
    fn for_others(mut self, status: ReimbursementStatus) -> Self {
        self.for_others = Some(status);
        self
    }
    fn refunding(mut self, part: Uuid) -> Self {
        self.refunding = Some(part);
        self
    }
    fn deleted(mut self) -> Self {
        self.deleted = true;
        self
    }
    fn build(self) -> TransactionEntry {
        let when = at_hour(self.on, self.hour);
        let transaction = Transaction {
            id: id(self.number),
            kind: self.kind,
            occurred_at: when,
            currency: self.currency.clone(),
            amount_e4: money(self.amount),
            payment_method_id: self.account,
            account_currency: self.leg.as_ref().map(|l| l.0.clone()),
            account_amount_e4: self.leg.as_ref().map(|l| money(l.1)),
            debt_id: self.debt_id,
            credit_debt_id: self.credit_debt_id,
            external_id: self.external_id,
            deleted_at: self.deleted.then_some(when),
            ..Transaction::new(self.kind, when, self.currency, money(self.amount))
        };
        let part = TransactionPart {
            id: id(self.number * 10),
            transaction_id: id(self.number),
            category_id: self.category,
            reimbursable: self.for_others.is_some(),
            debtor_person_id: self.for_others.map(|_| id(300)),
            reimbursement_status: self.for_others,
            refund_of_part_id: self.refunding,
            ..TransactionPart::new(id(self.number), money(self.amount))
        };
        TransactionEntry { transaction, parts: vec![part] }
    }
}

/// A count of every key given, at `iso` `hour`.
fn count_at(number: u64, iso: &str, hour: i64, kind: ReconciliationKind, counts: &[(BalanceKey, i64)]) -> Count {
    let when = at_hour(iso, hour);
    let reconciliation = Reconciliation {
        id: id(number),
        date: day(iso),
        reconciled_at: Some(when),
        actual_total_rub_e4: AmountE4::ZERO,
        kind,
        ..Default::default()
    };
    let balances = counts
        .iter()
        .enumerate()
        .map(|(index, (key, amount))| ReconciledBalance {
            id: id(number * 100 + index as u64),
            reconciliation_id: id(number),
            account_id: key.account_id,
            currency: key.currency.clone(),
            actual_e4: money(*amount),
            ..Default::default()
        })
        .collect();
    (reconciliation, balances)
}

fn count(number: u64, iso: &str, counts: &[(BalanceKey, i64)]) -> Count {
    count_at(number, iso, 10, ReconciliationKind::Accounts, counts)
}

#[derive(Default)]
struct Build {
    entries: Vec<TransactionEntry>,
    transfers: Vec<Transfer>,
    journal: Vec<DebtEntry>,
    debts: Vec<Debt>,
    counts: Vec<Count>,
    accounts: Option<Vec<PaymentMethod>>,
    now: Option<&'static str>,
}

impl Build {
    fn run(self) -> AccountBalances {
        let c = StartingCategories::new();
        AccountBalances::build(
            &self.entries,
            &self.transfers,
            &self.journal,
            &self.debts.iter().map(|d| (d.id, d.clone())).collect::<HashMap<_, _>>(),
            &self.counts.iter().map(|c| c.0.clone()).collect::<Vec<_>>(),
            &self.counts.iter().flat_map(|c| c.1.clone()).collect::<Vec<_>>(),
            &self.accounts.unwrap_or_else(|| vec![card(), cash(), tenge()]),
            &c.tree,
            at_hour(self.now.unwrap_or("2026-03-31"), 23),
            &CalendarContext::utc(),
        )
    }
}

fn build(entries: Vec<TransactionEntry>) -> AccountBalances {
    Build { entries, ..Default::default() }.run()
}

fn amount_of(balances: &AccountBalances, key: &BalanceKey) -> Option<AmountE4> {
    balances.get(key).and_then(|b| b.amount_e4())
}

fn moved_of(balances: &AccountBalances, key: &BalanceKey) -> Option<AmountE4> {
    balances.get(key).map(|b| b.moved_since_anchor)
}

fn amounts(balances: &AccountBalances, key: &BalanceKey) -> Vec<AmountE4> {
    balances.get(key).unwrap().movements.iter().map(|m| m.amount_e4).collect()
}

fn sources(balances: &AccountBalances, key: &BalanceKey) -> Vec<MovementSource> {
    balances.get(key).unwrap().movements.iter().map(|m| m.source).collect()
}

fn money_all(values: &[i64]) -> Vec<AmountE4> {
    values.iter().map(|v| money(*v)).collect()
}

// MARK: the count and what moved after it

#[test]
fn aBalanceIsTheLatestCountPlusWhatMovedAfterIt() {
    let balances = Build {
        entries: vec![
            op(1, 300, "2026-03-01").build(),
            op(2, 700, "2026-03-05").hour(9).build(),
            op(3, 5000, "2026-03-05").kind(TransactionKind::Income).hour(11).build(),
            op(4, 200, "2026-03-06").build(),
        ],
        counts: vec![count(90, "2026-03-05", &[(key(id(1)), 10_000)])],
        ..Default::default()
    }
    .run();
    let card = balances.get(&key(id(1))).unwrap();
    assert_eq!(card.anchor.as_ref().map(|a| a.actual_e4), Some(money(10_000)));
    assert_eq!(
        sources(&balances, &key(id(1))),
        vec![MovementSource::Operation(id(3)), MovementSource::Operation(id(4))]
    );
    assert_eq!(card.moved_since_anchor, money(4800));
    assert_eq!(card.amount_e4(), Some(money(14_800)));
}

#[test]
fn aKeyNeverCountedHasNoBalanceButKeepsItsMovements() {
    let balances = build(vec![op(1, 300, "2026-03-01").build()]);
    let card = balances.get(&key(id(1))).unwrap();
    assert_eq!(card.amount_e4(), None);
    assert_eq!(card.moved_since_anchor, money(-300));
    assert!(balances.has_history(&key(id(1))));
    assert!(!balances.has_history(&key_in(id(2), CurrencyCode::usd())));
}

#[test]
fn aMovementAfterNowWaitsForItsMoment() {
    let balances = Build {
        entries: vec![op(1, 300, "2026-04-02").build()],
        counts: vec![count(90, "2026-03-01", &[(key(id(1)), 1000)])],
        ..Default::default()
    }
    .run();
    assert_eq!(amount_of(&balances, &key(id(1))), Some(money(1000)));
    assert_eq!(balances.balance(&key(id(1)), at("2026-04-03")), Some(money(700)));
}

#[test]
fn aTotalOfTheTimeBeforeAccountsAnchorsNothing() {
    let total = Reconciliation {
        id: id(90),
        date: day("2026-03-01"),
        reconciled_at: Some(at("2026-03-01")),
        actual_total_rub_e4: money(50_000),
        kind: ReconciliationKind::Total,
        ..Default::default()
    };
    let balances =
        Build { entries: vec![op(1, 300, "2026-03-02").build()], counts: vec![(total, vec![])], ..Default::default() }
            .run();
    assert!(balances.get(&key(id(1))).unwrap().anchor.is_none());
    assert!(balances.latest_anchor(&key(id(1))).is_none());
}

#[test]
fn theLatestCountIsTheLastInTheOrderOfTheBook() {
    let balances = Build {
        entries: vec![op(1, 100, "2026-03-10").build()],
        counts: vec![
            count_at(90, "2026-03-01", 10, ReconciliationKind::Opening, &[(key(id(1)), 1000)]),
            count(91, "2026-03-08", &[(key(id(1)), 2000)]),
        ],
        ..Default::default()
    }
    .run();
    assert_eq!(balances.latest_anchor(&key(id(1))).map(|a| a.0.id), Some(id(9100)));
    assert_eq!(amount_of(&balances, &key(id(1))), Some(money(1900)));
    // As of a moment between the two counts, the earlier one is the anchor.
    assert_eq!(balances.balance(&key(id(1)), at("2026-03-05")), Some(money(1000)));
    assert_eq!(balances.balance(&key(id(1)), at("2026-02-01")), None);
}

// MARK: what moves money

#[test]
fn aDeletedOperationMovesNothing() {
    let balances = build(vec![op(1, 300, "2026-03-02").deleted().build()]);
    assert!(balances.get(&key(id(1))).unwrap().movements.is_empty());
}

#[test]
fn aLineOfTheBooksMovesNothing() {
    let cases = [
        format!("reimb:{}:surplus", lower(5)),
        format!("reimb:{}:shortfall:{}", lower(5), lower(6)),
        format!("reconcile:{}", lower(7)),
        format!("reconcile:{}:{}", lower(7), lower(8)),
        format!("writeoff:{}:{}", lower(6), lower(9)),
    ];
    for external_id in cases {
        let balances = build(vec![op(1, 300, "2026-03-02").external(external_id.clone()).build()]);
        assert!(balances.get(&key(id(1))).unwrap().movements.is_empty(), "{external_id}");
    }
}

#[test]
fn aFeeAndAPaidDueAreRealMoney() {
    let fee = op(1, 50, "2026-03-02").external(format!("transfer:{}:fee", lower(5))).build();
    let due = op(2, 300, "2026-03-02").external(format!("sched:{}:2026-03-02", lower(6))).build();
    assert_eq!(moved_of(&build(vec![fee, due]), &key(id(1))), Some(money(-350)));
}

#[test]
fn aPurchaseOnCreditMovesNothingButIncomeMarkedSoStillDoes() {
    let credit = op(1, 30_000, "2026-03-02").credit(id(200)).build();
    // Income could be put on credit before income lost that field: it is income all the same.
    let income = op(2, 1000, "2026-03-02").kind(TransactionKind::Income).credit(id(200)).build();
    let balances = build(vec![credit, income]);
    assert_eq!(sources(&balances, &key(id(1))), vec![MovementSource::Operation(id(2))]);
    assert_eq!(moved_of(&balances, &key(id(1))), Some(money(1000)));
}

#[test]
fn moneyPutIntoAGoalStaysOnTheAccount() {
    let c = StartingCategories::new();
    let contribution = op(1, 1000, "2026-03-02").category(c.goals_trip).build();
    let taken_out = op(2, 400, "2026-03-03").kind(TransactionKind::Refund).category(c.goals_trip).build();
    assert!(build(vec![contribution, taken_out]).get(&key(id(1))).unwrap().movements.is_empty());
}

#[test]
fn aPurchasePartOfWhichGoesToAGoalMovesOnlyTheRest() {
    let c = StartingCategories::new();
    let transaction = Transaction {
        id: id(1),
        payment_method_id: Some(id(1)),
        account_currency: Some(CurrencyCode::rub()),
        account_amount_e4: Some(money(9000)),
        ..Transaction::new(TransactionKind::Expense, at("2026-03-02"), CurrencyCode::usd(), money(100))
    };
    let mixed = TransactionEntry {
        transaction,
        parts: vec![
            TransactionPart { category_id: Some(c.groceries), ..TransactionPart::new(id(1), money(70)) },
            TransactionPart { category_id: Some(c.goals_trip), ..TransactionPart::new(id(1), money(30)) },
        ],
    };
    // 70 of the 100 dollars are the purchase: 70 % of the 9 000 rubles charged.
    assert_eq!(moved_of(&build(vec![mixed]), &key(id(1))), Some(money(-6300)));
}

#[test]
fn eachKindMovesItsWay() {
    let balances = build(vec![
        op(1, 300, "2026-03-02").build(),
        op(2, 1000, "2026-03-02").kind(TransactionKind::Income).build(),
        op(3, 50, "2026-03-02").kind(TransactionKind::Refund).build(),
        op(4, 20, "2026-03-02").kind(TransactionKind::Reimbursement).build(),
    ]);
    assert_eq!(amounts(&balances, &key(id(1))), money_all(&[-300, 1000, 50, 20]));
}

/// A payment on a debt is money out of the pocket whether the debt counts its payments as
/// spending or not: that switch decides what the reports call it, not where the money went.
#[test]
fn aDebtPaymentMovesMoneyWhetherOrNotItIsSpending() {
    let bought = Debt {
        id: id(200),
        direction: DebtDirection::IOwe,
        type_: DebtType::Installment,
        name: "Laptop".into(),
        payments_are_expenses: false,
        origin: DebtOrigin::Purchase,
        ..Default::default()
    };
    let bank = Debt {
        id: id(201),
        direction: DebtDirection::IOwe,
        type_: DebtType::Loan,
        name: "Bank".into(),
        ..Default::default()
    };
    assert!(!DebtRules::payment_is_expense(&bought));
    assert!(DebtRules::payment_is_expense(&bank));
    let balances = Build {
        entries: vec![
            op(1, 3000, "2026-03-02").debt(bought.id).build(),
            op(2, 5000, "2026-03-03").debt(bank.id).build(),
        ],
        debts: vec![bought, bank],
        ..Default::default()
    }
    .run();
    assert_eq!(amounts(&balances, &key(id(1))), money_all(&[-3000, -5000]));
}

/// Money lent out on a debt owed to me leaves the account; money the person pays back on it comes
/// in.
#[test]
fn moneyLentGoesOutAndMoneyPaidBackOnTheDebtComesIn() {
    let friend = Debt {
        id: id(202),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "To a friend".into(),
        ..Default::default()
    };
    let balances = Build {
        entries: vec![
            op(1, 2000, "2026-03-02").account(Some(id(2))).debt(friend.id).build(),
            op(2, 700, "2026-03-09").kind(TransactionKind::Reimbursement).account(Some(id(2))).debt(friend.id).build(),
        ],
        debts: vec![friend],
        ..Default::default()
    }
    .run();
    assert_eq!(amounts(&balances, &key(id(2))), money_all(&[-2000, 700]));
    assert_eq!(moved_of(&balances, &key(id(2))), Some(money(-1300)));
}

/// A part paid for somebody else is not my spending, but the money left my account all the same,
/// in full, whatever became of it later.
#[test]
fn aPartPaidForSomebodyElseMovesInFull() {
    for status in ReimbursementStatus::ALL.iter().copied() {
        let dinner = op(1, 1500, "2026-03-02").for_others(status).build();
        assert_eq!(moved_of(&build(vec![dinner]), &key(id(1))), Some(money(-1500)), "{status:?}");
    }
}

/// A refund of a purchase moves its own account at its own moment by what it put there — at the
/// rate of its own day —, never on the day of the purchase or by the purchase's figure.
#[test]
fn aRefundMovesTheAccountAtItsOwnMomentByItsOwnCharge() {
    let purchase = op(1, 50, "2026-03-10").currency(CurrencyCode::usd()).leg(CurrencyCode::rub(), 4500).build();
    let refund = op(2, 50, "2026-04-05")
        .kind(TransactionKind::Refund)
        .currency(CurrencyCode::usd())
        .leg(CurrencyCode::rub(), 4750)
        .refunding(id(10))
        .build();
    let balances = Build {
        entries: vec![purchase, refund],
        counts: vec![count(90, "2026-03-01", &[(key(id(1)), 10_000)])],
        now: Some("2026-04-30"),
        ..Default::default()
    }
    .run();
    let card = key(id(1));
    assert_eq!(sources(&balances, &card), vec![MovementSource::Operation(id(1)), MovementSource::Operation(id(2))]);
    let when: Vec<Instant> = balances.get(&card).unwrap().movements.iter().map(|m| m.at).collect();
    assert_eq!(when, vec![at("2026-03-10"), at("2026-04-05")]);
    assert_eq!(amounts(&balances, &card), money_all(&[-4500, 4750]));
    assert!(balances.get(&key_in(id(1), CurrencyCode::usd())).is_none());
    // The purchase's day ends without the refund, and so does the refund's day until its moment.
    assert_eq!(balances.balance(&card, at_hour("2026-03-10", 23)), Some(money(5500)));
    assert_eq!(balances.balance(&card, at("2026-03-20")), Some(money(5500)));
    assert_eq!(balances.balance(&card, at_hour("2026-04-05", 11)), Some(money(5500)));
    assert_eq!(balances.balance(&card, at("2026-04-05")), Some(money(10_250)));
    assert_eq!(amount_of(&balances, &card), Some(money(10_250)));
}

#[test]
fn whatMovedOnTheAccountIsItsChargeWhenThereIsOne() {
    let dinner = op(1, 50, "2026-03-02").currency(CurrencyCode::usd()).leg(CurrencyCode::rub(), 4700).build();
    let balances = build(vec![dinner]);
    assert_eq!(moved_of(&balances, &key(id(1))), Some(money(-4700)));
    assert!(balances.get(&key_in(id(1), CurrencyCode::usd())).is_none());
}

/// No charge stored — a row of the time before accounts: it moves its own currency, on a key the
/// account does not hold, and nothing is guessed.
#[test]
fn anOperationWithNoChargeMovesItsOwnCurrency() {
    let balances = build(vec![op(1, 50, "2026-03-02").currency(CurrencyCode::usd()).build()]);
    assert_eq!(moved_of(&balances, &key_in(id(1), CurrencyCode::usd())), Some(money(-50)));
    assert!(balances.keys().contains(&key_in(id(1), CurrencyCode::usd())));
}

#[test]
fn anOperationWithNoAccountMovesTheMainOne() {
    let balances = build(vec![op(1, 300, "2026-03-02").account(None).build()]);
    assert_eq!(moved_of(&balances, &key(id(1))), Some(money(-300)));
    assert_eq!(balances.unassigned_operations(), 0);
}

#[test]
fn withNoMainAccountAnOperationWithNoAccountIsCountedApart() {
    let loose = PaymentMethod { is_default: false, ..card() };
    let balances = Build {
        entries: vec![op(1, 300, "2026-03-02").account(None).build()],
        accounts: Some(vec![loose, cash()]),
        ..Default::default()
    }
    .run();
    assert_eq!(balances.unassigned_operations(), 1);
    assert!(balances.get(&key(id(1))).unwrap().movements.is_empty());
}

#[test]
fn theKeysAreEveryLiveAccountInEachCurrencyAndEverythingThatMoved() {
    let archived = PaymentMethod { archived: true, ..tenge() };
    let balances = Build {
        entries: vec![op(1, 5000, "2026-03-02").currency(kzt()).account(Some(id(3))).build()],
        accounts: Some(vec![card(), cash(), archived]),
        ..Default::default()
    }
    .run();
    let keys = balances.keys();
    assert!(keys.contains(&key(id(1))));
    assert!(keys.contains(&key(id(2))));
    assert!(keys.contains(&key_in(id(2), CurrencyCode::usd())));
    assert!(keys.contains(&key_in(id(3), kzt())));
    let mut sorted = keys.to_vec();
    sorted.sort();
    assert_eq!(keys.to_vec(), sorted);
}

// MARK: transfers

#[test]
fn aTransferMovesOneKeyDownAndAnotherUp() {
    let exchange = Transfer {
        id: id(70),
        occurred_at: at("2026-03-02"),
        from_account_id: id(1),
        from_currency: CurrencyCode::rub(),
        from_amount_e4: money(10_000),
        to_account_id: id(3),
        to_currency: kzt(),
        to_amount_e4: money(55_000),
        ..Default::default()
    };
    let balances = Build { transfers: vec![exchange], ..Default::default() }.run();
    assert_eq!(moved_of(&balances, &key(id(1))), Some(money(-10_000)));
    assert_eq!(moved_of(&balances, &key_in(id(3), kzt())), Some(money(55_000)));
    assert_eq!(balances.get(&key_in(id(3), kzt())).unwrap().movements[0].source, MovementSource::TransferIn(id(70)));
}

// MARK: debt journals

fn line(number: u64, debt: Uuid, amount: i64) -> DebtEntry {
    DebtEntry {
        id: id(number),
        debt_id: debt,
        amount_e4: money(amount),
        kind: DebtEntryKind::Borrowed,
        ..Default::default()
    }
}

fn line_on(number: u64, debt: Uuid, amount: i64, date: &str) -> DebtEntry {
    DebtEntry { date: Some(day(date)), ..line(number, debt, amount) }
}

fn line_at(number: u64, debt: Uuid, amount: i64, when: Instant) -> DebtEntry {
    DebtEntry { occurred_at: Some(when), ..line(number, debt, amount) }
}

fn personal(number: u64, direction: DebtDirection, name: &str) -> Debt {
    Debt { id: id(number), direction, type_: DebtType::Personal, name: name.into(), ..Default::default() }
}

#[test]
fn moneyBorrowedComesInAndMoneyLentGoesOut() {
    let owe = personal(200, DebtDirection::IOwe, "From a friend");
    let lent = personal(201, DebtDirection::OwedToMe, "To a friend");
    let balances = Build {
        journal: vec![
            line_at(1, owe.id, 5000, at("2026-03-02")),
            DebtEntry { payment_method_id: Some(id(2)), ..line_at(2, lent.id, 2000, at("2026-03-03")) },
        ],
        debts: vec![owe, lent],
        ..Default::default()
    }
    .run();
    assert_eq!(moved_of(&balances, &key(id(1))), Some(money(5000)));
    assert_eq!(moved_of(&balances, &key(id(2))), Some(money(-2000)));
    assert_eq!(balances.get(&key(id(1))).unwrap().movements[0].source, MovementSource::Journal(id(1)));
}

#[test]
fn aLineInACurrencyTheAccountDoesNotHoldMovesItsCharge() {
    let owe = Debt { currency: CurrencyCode::usd(), ..personal(200, DebtDirection::IOwe, "From a friend") };
    let entry = DebtEntry {
        account_currency: Some(CurrencyCode::rub()),
        account_amount_e4: Some(money(9500)),
        ..line_at(1, owe.id, 100, at("2026-03-02"))
    };
    let balances = Build { journal: vec![entry], debts: vec![owe], ..Default::default() }.run();
    assert_eq!(moved_of(&balances, &key(id(1))), Some(money(9500)));
}

#[test]
fn onlyMoneyBorrowedThroughTheJournalAloneMoves() {
    let owe = personal(200, DebtDirection::IOwe, "From a friend");
    let bought = Debt {
        id: id(201),
        direction: DebtDirection::IOwe,
        type_: DebtType::Installment,
        name: "Laptop".into(),
        origin: DebtOrigin::Purchase,
        ..Default::default()
    };
    let balances = Build {
        journal: vec![
            DebtEntry { transaction_id: Some(id(9)), ..line_at(1, owe.id, 5000, at("2026-03-02")) },
            DebtEntry { kind: DebtEntryKind::Adjustment, ..line_at(2, owe.id, 5000, at("2026-03-02")) },
            line_at(3, bought.id, 30_000, at("2026-03-02")),
        ],
        debts: vec![owe, bought],
        ..Default::default()
    }
    .run();
    assert!(balances.get(&key(id(1))).unwrap().movements.is_empty());
}

/// A purchase put on a debt I already had writes an opening line of the same debt, day and
/// amount: that line is the purchase, not money borrowed — one line per purchase.
#[test]
fn theOpeningLineOfAPurchaseOnCreditIsNoMoney() {
    let credit = Debt {
        id: id(200),
        direction: DebtDirection::IOwe,
        type_: DebtType::CreditCard,
        name: "Credit card".into(),
        ..Default::default()
    };
    let purchase = op(1, 3000, "2026-03-02").credit(credit.id).build();
    let balances = Build {
        entries: vec![purchase],
        journal: vec![line_on(1, credit.id, 3000, "2026-03-02"), line_on(2, credit.id, 3000, "2026-03-02")],
        debts: vec![credit],
        ..Default::default()
    }
    .run();
    assert_eq!(sources(&balances, &key(id(1))), vec![MovementSource::Journal(id(2))]);
}

#[test]
fn aLineOfTheDayOfTheCountIsLeftOutAndCounted() {
    let owe = personal(200, DebtDirection::IOwe, "From a friend");
    let balances = Build {
        journal: vec![
            line_on(1, owe.id, 100, "2026-03-05"),
            line_on(2, owe.id, 200, "2026-03-06"),
            line_on(3, owe.id, 400, "2026-03-04"),
            line(4, owe.id, 800),
        ],
        debts: vec![owe],
        counts: vec![count(90, "2026-03-05", &[(key(id(1)), 1000)])],
        ..Default::default()
    }
    .run();
    let card = balances.get(&key(id(1))).unwrap();
    assert_eq!(card.amount_e4(), Some(money(1200)));
    assert_eq!(card.journal_lines_on_anchor_day, 1);
    assert_eq!(card.undated_journal_lines, 1);
}

#[test]
fn theExtractedRuleLeavesOtherLinesAlone() {
    let owe = personal(200, DebtDirection::IOwe, "From a friend");
    let mut openings: HashMap<CreditOpening, i64> = HashMap::new();
    let payment = DebtEntry { kind: DebtEntryKind::Payment, ..line_on(1, owe.id, -300, "2026-03-02") };
    assert!(
        AccountBalances::journal_movement(&payment, &owe, Some(id(1)), &mut openings, &CalendarContext::utc())
            .is_none()
    );
    let no_main = line_on(2, owe.id, 300, "2026-03-02");
    assert!(AccountBalances::journal_movement(&no_main, &owe, None, &mut openings, &CalendarContext::utc()).is_none());
}

// MARK: every count of a key, and what moved between two moments

/// Every count of a key, in the order of the book — an opening, a count, a later count listed
/// before an earlier one —, with its moment; a total of the time before accounts is none, a key
/// never counted has none.
#[test]
fn anchorsAreInBookOrder() {
    let late = count(92, "2026-03-20", &[(key(id(1)), 3000), (key(id(2)), 50)]);
    let balances = Build {
        entries: vec![op(1, 100, "2026-03-10").build()],
        counts: vec![
            count_at(90, "2026-03-01", 10, ReconciliationKind::Opening, &[(key(id(1)), 1000)]),
            count_at(93, "2026-03-05", 10, ReconciliationKind::Total, &[(key(id(1)), 9999)]),
            late,
            count(91, "2026-03-08", &[(key(id(1)), 2000)]),
        ],
        ..Default::default()
    }
    .run();
    let anchors = balances.anchors(&key(id(1)));
    assert_eq!(anchors.iter().map(|a| a.0.id).collect::<Vec<_>>(), vec![id(9000), id(9200), id(9100)]);
    assert_eq!(
        anchors.iter().map(|a| a.1).collect::<Vec<_>>(),
        vec![at_hour("2026-03-01", 10), at_hour("2026-03-20", 10), at_hour("2026-03-08", 10)]
    );
    assert_eq!(anchors.last().map(|a| a.0.id), balances.latest_anchor(&key(id(1))).map(|a| a.0.id));
    assert_eq!(balances.anchors(&key(id(2))).iter().map(|a| a.0.id).collect::<Vec<_>>(), vec![id(9201)]);
    assert!(balances.anchors(&key_in(id(3), kzt())).is_empty());
    assert!(balances.anchors(&key(id(9))).is_empty());
}

/// What moved on a key after one moment and up to another: a movement at the first moment is not
/// in it, one at the second is; the other keys, a line with no date and a line dated only by the
/// day of the first moment are not either — that day says nothing of before or after.
#[test]
fn movedIsWhatMovedBetweenTwoMoments() {
    let owe = personal(200, DebtDirection::IOwe, "From a friend");
    let start = at_hour("2026-03-05", 10);
    let end = at_hour("2026-03-09", 18);
    let balances = Build {
        entries: vec![
            op(1, 100, "2026-03-05").hour(10).build(),
            op(2, 200, "2026-03-06").build(),
            op(3, 400, "2026-03-09").kind(TransactionKind::Income).hour(18).build(),
            op(4, 800, "2026-03-09").hour(19).build(),
            op(5, 1600, "2026-03-07").account(Some(id(2))).build(),
        ],
        transfers: vec![Transfer {
            id: id(70),
            occurred_at: at("2026-03-08"),
            from_account_id: id(1),
            from_currency: CurrencyCode::rub(),
            from_amount_e4: money(50),
            to_account_id: id(2),
            to_currency: CurrencyCode::rub(),
            to_amount_e4: money(50),
            ..Default::default()
        }],
        journal: vec![
            line_on(10, owe.id, 3000, "2026-03-05"),
            line_on(11, owe.id, 6000, "2026-03-07"),
            line(12, owe.id, 12000),
        ],
        debts: vec![owe],
        ..Default::default()
    }
    .run();
    assert_eq!(balances.moved(&key(id(1)), start, end), money(-200 + 400 - 50 + 6000));
    assert_eq!(balances.moved(&key(id(2)), start, end), money(-1600 + 50));
    assert_eq!(balances.moved(&key(id(1)), end, start), AmountE4::ZERO);
    assert_eq!(balances.moved(&key(id(1)), start, start), AmountE4::ZERO);
    assert_eq!(balances.moved(&key(id(9)), start, end), AmountE4::ZERO);
    // From a moment of the day before, the line of the 5th is in.
    assert_eq!(balances.moved(&key(id(1)), at("2026-03-04"), end), money(-100 - 200 + 400 - 50 + 3000 + 6000));
}

/// For every moment and the count `balance(_:at:)` takes then, the balance is that count plus
/// what moved after it up to the moment: `moved` is the same rule, on random histories with counts
/// listed out of order, lines dated by their day only and lines with no date.
#[test]
fn movedMatchesTheBalanceEngine() {
    for seed in 1u64..=40 {
        let mut dice = MoneyDice::new(seed);
        let owe = personal(200, DebtDirection::IOwe, "From a friend");
        let lent = personal(201, DebtDirection::OwedToMe, "To a friend");
        let start = moment("2026-03-01");
        let some_moment = |dice: &mut MoneyDice| start.adding_seconds(dice.below(40 * 1440) * 60);
        let accounts = [id(1), id(2)];
        let mut entries: Vec<TransactionEntry> = Vec::new();
        let mut transfers: Vec<Transfer> = Vec::new();
        let mut journal: Vec<DebtEntry> = Vec::new();
        let mut counts: Vec<Count> = Vec::new();
        for number in 1u64..=60 {
            let when = some_moment(&mut dice);
            let account = dice.pick(&accounts);
            let kind = dice.pick(&[
                TransactionKind::Expense,
                TransactionKind::Expense,
                TransactionKind::Income,
                TransactionKind::Refund,
            ]);
            let amount = dice.amount(5_000);
            let deleted = dice.chance(10);
            entries.push(TransactionEntry {
                transaction: Transaction {
                    id: id(number),
                    payment_method_id: Some(account),
                    deleted_at: deleted.then_some(when),
                    ..Transaction::new(kind, when, CurrencyCode::rub(), amount)
                },
                parts: vec![TransactionPart { id: id(number * 10), ..TransactionPart::new(id(number), amount) }],
            });
        }
        for number in 1u64..=10 {
            let sent = dice.amount(2_000);
            transfers.push(Transfer {
                id: id(1000 + number),
                occurred_at: some_moment(&mut dice),
                from_account_id: id(1),
                from_currency: CurrencyCode::rub(),
                from_amount_e4: sent,
                to_account_id: id(2),
                to_currency: CurrencyCode::rub(),
                to_amount_e4: sent,
                ..Default::default()
            });
        }
        for number in 1u64..=12 {
            let when = some_moment(&mut dice);
            let dated = dice.below(3);
            let debt_id = if dice.chance(50) { owe.id } else { lent.id };
            let amount = dice.amount(3_000);
            let account = dice.pick(&accounts);
            journal.push(DebtEntry {
                id: id(2000 + number),
                debt_id,
                date: (dated == 0).then(|| CalendarContext::utc().day_of(when)),
                amount_e4: amount,
                kind: DebtEntryKind::Borrowed,
                payment_method_id: Some(account),
                occurred_at: (dated == 1).then_some(when),
                ..Default::default()
            });
        }
        for number in 1u64..=6 {
            let when = some_moment(&mut dice);
            let kind = dice.pick(&[
                ReconciliationKind::Accounts,
                ReconciliationKind::Accounts,
                ReconciliationKind::Opening,
                ReconciliationKind::Total,
            ]);
            let reconciliation = Reconciliation {
                id: id(3000 + number),
                date: CalendarContext::utc().day_of(when),
                reconciled_at: Some(when),
                actual_total_rub_e4: AmountE4::ZERO,
                kind,
                ..Default::default()
            };
            let mut rows = Vec::new();
            for (index, account) in accounts.iter().enumerate() {
                if !dice.chance(70) {
                    continue;
                }
                rows.push(ReconciledBalance {
                    id: id(4000 + number * 10 + index as u64),
                    reconciliation_id: reconciliation.id,
                    account_id: *account,
                    currency: CurrencyCode::rub(),
                    actual_e4: dice.amount(100_000),
                    ..Default::default()
                });
            }
            counts.push((reconciliation, rows));
        }
        let counts = dice.shuffled(&counts);
        let balances = Build {
            entries: entries.clone(),
            transfers,
            journal: journal.clone(),
            debts: vec![owe, lent],
            counts: counts.clone(),
            accounts: Some(vec![card(), cash()]),
            now: Some("2026-04-30"),
        }
        .run();
        let mut instants: Vec<Instant> = entries.iter().take(12).map(|e| e.transaction.occurred_at).collect();
        instants.extend(counts.iter().filter_map(|c| c.0.reconciled_at));
        instants.extend(journal.iter().filter_map(|j| j.occurred_at));
        for _ in 0..12 {
            instants.push(some_moment(&mut dice));
        }
        for account in accounts {
            let pair = key(account);
            let anchors = balances.anchors(&pair);
            let written: Vec<&ReconciledBalance> = counts
                .iter()
                .filter(|c| c.0.kind != ReconciliationKind::Total)
                .flat_map(|c| c.1.iter())
                .filter(|b| b.key() == pair)
                .collect();
            assert_eq!(
                anchors.iter().map(|a| a.0.id).collect::<Vec<_>>(),
                written.iter().map(|b| b.id).collect::<Vec<_>>(),
                "seed {seed}"
            );
            for instant in &instants {
                let Some(anchor) = anchors.iter().rev().find(|a| a.1 <= *instant) else {
                    assert_eq!(balances.balance(&pair, *instant), None, "seed {seed}");
                    continue;
                };
                assert_eq!(
                    balances.balance(&pair, *instant),
                    Some(anchor.0.actual_e4 + balances.moved(&pair, anchor.1, *instant)),
                    "seed {seed}, {instant:?}"
                );
            }
        }
    }
}

// MARK: the window of a count

#[test]
fn expectedForACountIsThePreviousCountPlusItsWindow() {
    let balances = Build {
        entries: vec![
            op(1, 300, "2026-03-02").build(),
            op(2, 5000, "2026-03-04").kind(TransactionKind::Income).build(),
            op(3, 700, "2026-03-06").build(),
            op(4, 200, "2026-03-09").build(),
        ],
        counts: vec![
            count(90, "2026-03-03", &[(key(id(1)), 10_000)]),
            count(91, "2026-03-08", &[(key(id(1)), 14_000)]),
        ],
        ..Default::default()
    }
    .run();
    assert_eq!(balances.expected(id(9000)), None);
    // 10,000 counted on 03.03 plus +5,000 and −700 in the window up to 08.03.
    assert_eq!(balances.expected(id(9100)), Some(money(14_300)));
    assert_eq!(balances.expected(id(4242)), None);
}

#[test]
fn countHoldingFindsTheWindowWithTheDayRule() {
    let owe = personal(200, DebtDirection::IOwe, "From a friend");
    let first = count(90, "2026-03-03", &[(key(id(1)), 10_000)]);
    let second = count(91, "2026-03-08", &[(key(id(1)), 14_000)]);
    let same_day = line_on(1, owe.id, 500, "2026-03-03");
    let inside = line_on(2, owe.id, 500, "2026-03-05");
    let on_the_count_day = line_on(3, owe.id, 500, "2026-03-08");
    let undated = line(4, owe.id, 500);
    let balances = Build {
        entries: vec![op(1, 300, "2026-03-05").build(), op(2, 300, "2026-03-09").build()],
        journal: vec![same_day, inside, on_the_count_day, undated],
        debts: vec![owe],
        counts: vec![first, second],
        ..Default::default()
    }
    .run();
    let moves = [
        AccountMovement::new(key(id(1)), at("2026-03-05"), money(-300), MovementSource::Operation(id(1))),
        AccountMovement {
            timing: MovementTiming::Day(day("2026-03-03")),
            ..AccountMovement::new(key(id(1)), moment("2026-03-03"), money(500), MovementSource::Journal(id(1)))
        },
        AccountMovement {
            timing: MovementTiming::Day(day("2026-03-05")),
            ..AccountMovement::new(key(id(1)), moment("2026-03-05"), money(500), MovementSource::Journal(id(2)))
        },
        AccountMovement {
            timing: MovementTiming::Day(day("2026-03-08")),
            ..AccountMovement::new(key(id(1)), moment("2026-03-08"), money(500), MovementSource::Journal(id(3)))
        },
        AccountMovement {
            timing: MovementTiming::Undated,
            ..AccountMovement::new(
                key(id(1)),
                AccountBalances::DISTANT_PAST,
                money(500),
                MovementSource::Journal(id(4)),
            )
        },
        AccountMovement::new(key(id(1)), at("2026-03-09"), money(-300), MovementSource::Operation(id(2))),
        AccountMovement::new(key(id(1)), at("2026-03-01"), money(-300), MovementSource::Operation(id(3))),
    ];
    let holding: Vec<Option<Uuid>> = moves.iter().map(|m| balances.count_holding(m).map(|c| c.id)).collect();
    assert_eq!(holding, vec![Some(id(9100)), None, Some(id(9100)), Some(id(9100)), None, None, None]);
    // The expected balance agrees: the window holds −300, +500 and +500.
    assert_eq!(balances.expected(id(9100)), Some(money(10_700)));
    let _ = DateOnly::new(2026, 1, 1);
}
