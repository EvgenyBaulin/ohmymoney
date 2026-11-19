//! Port of CoreAccountingTests/DebtRepaymentTests.swift: money a person gives back on a debt
//! owed to me — the balance first, the debt closes once it is covered, and what is over is income
//! in «Доплаты».
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::debt_rules::{DebtRepaymentOutcome, DebtRules, NewDebtEntry, RepaymentError};
use core_kit::model::{Debt, DebtDirection, DebtEntryKind, DebtType, Transaction, TransactionKind};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Uuid};

fn masha() -> Uuid {
    id(40)
}
fn card() -> Uuid {
    id(1)
}

fn debt(currency: CurrencyCode) -> Debt {
    Debt {
        id: id(200),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Masha".into(),
        person_id: Some(masha()),
        currency,
        payments_are_expenses: false,
        ..Default::default()
    }
}

fn rub_debt() -> Debt {
    debt(CurrencyCode::rub())
}

fn back(amount: &str) -> Transaction {
    back_in(amount, CurrencyCode::rub(), None, None)
}

fn back_in(
    amount: &str,
    currency: CurrencyCode,
    rubles: Option<&str>,
    leg: Option<(CurrencyCode, &str)>,
) -> Transaction {
    Transaction {
        id: id(9),
        amount_rub_e4: m(rubles.unwrap_or(amount)),
        payment_method_id: Some(card()),
        account_currency: leg.as_ref().map(|l| l.0.clone()),
        account_amount_e4: leg.as_ref().map(|l| m(l.1)),
        debt_id: Some(id(200)),
        ..Transaction::new(TransactionKind::Reimbursement, moment("2026-09-20"), currency, m(amount))
    }
}

fn repay(
    debt: &Debt,
    operation: &Transaction,
    balance: AmountE4,
    date: Option<DateOnly>,
    rub_per_unit: Option<Decimal>,
    close_when_paid_off: bool,
) -> Result<DebtRepaymentOutcome, RepaymentError> {
    DebtRules::repayment(debt, operation, balance, date, None, rub_per_unit, close_when_paid_off, Uuid::new_v4())
}

/// Маша owes 1,000 ₽ and gives 1,700 ₽ back: −1,000 ₽ on the debt, closed, and 700 ₽ of income
/// on the card the money came to.
#[test]
fn moneyBackOverTheDebtClosesItAndTheRestIsSurcharges() {
    let outcome = repay(&rub_debt(), &back("1700"), money(1000), Some(day("2026-09-20")), None, true).unwrap();
    assert_eq!(outcome.applied, money(1000));
    assert_eq!(outcome.line.as_ref().map(|l| l.amount_e4), Some(money(-1000)));
    assert_eq!(outcome.line.as_ref().map(|l| l.kind), Some(DebtEntryKind::Payment));
    assert_eq!(outcome.line.as_ref().and_then(|l| l.transaction_id), Some(id(9)));
    assert!(outcome.closes);
    let surplus = outcome.surplus.as_ref().unwrap();
    assert_eq!(surplus.amount_e4, money(700));
    assert_eq!(surplus.amount_rub_e4, money(700));
    assert_eq!(surplus.currency, CurrencyCode::rub());
    assert_eq!(surplus.account_id, Some(card()));
}

#[test]
fn aRepaymentWithinTheDebtWritesNoSurplus() {
    let outcome = repay(&rub_debt(), &back("600"), money(1000), None, None, true).unwrap();
    assert_eq!(outcome.line.as_ref().map(|l| l.amount_e4), Some(money(-600)));
    assert!(!outcome.closes);
    assert!(outcome.surplus.is_none());
}

/// Exactly what is owed closes the debt — unless the Debts form was told not to.
#[test]
fn anExactRepaymentClosesADebtOwedToMe() {
    let exact = repay(&rub_debt(), &back("1000"), money(1000), None, None, true).unwrap();
    assert_eq!(exact.line.as_ref().map(|l| l.amount_e4), Some(money(-1000)));
    assert!(exact.closes);
    assert!(exact.surplus.is_none());
    let kept = repay(&rub_debt(), &back("1000"), money(1000), None, None, false).unwrap();
    assert!(!kept.closes);
    // Above the balance the switch does not count: the debt is paid off.
    let over = repay(&rub_debt(), &back("1001"), money(1000), None, None, false).unwrap();
    assert!(over.closes);
}

/// Маша owes 100 $ (lent at 90), gives 10,000 ₽ back to the ruble card: at 90 that is
/// 111.1111 $; the debt takes 100 $ = 9,000 ₽, and 1,000 ₽ are income.
#[test]
fn aForeignDebtRepaidInRublesCountsAtTheCostRate() {
    let converted = DebtRules::convert(money(10_000), Decimal::from(1), Decimal::from(90)).unwrap();
    assert_eq!(converted, m("111.1111"));
    let operation = back_in("111.1111", CurrencyCode::usd(), Some("10000"), Some((CurrencyCode::rub(), "10000")));
    let outcome =
        repay(&debt(CurrencyCode::usd()), &operation, money(100), None, Some(Decimal::from(90)), true).unwrap();
    assert_eq!(outcome.line.as_ref().map(|l| l.amount_e4), Some(money(-100)));
    assert!(outcome.closes);
    let surplus = outcome.surplus.as_ref().unwrap();
    assert_eq!(surplus.currency, CurrencyCode::rub());
    assert_eq!(surplus.amount_e4, money(1000));
    assert_eq!(surplus.amount_rub_e4, money(1000));
}

/// The same repayment as the line writes it — no rate handed over — values the debt's part at
/// the operation's own rate as it is written, to four decimals: 1,000 ₽ over, not 999.9991 ₽.
#[test]
fn aConvertedRepaymentWithoutItsRateStillLeavesWholeRubles() {
    let operation = back_in("111.1111", CurrencyCode::usd(), Some("10000"), Some((CurrencyCode::rub(), "10000")));
    let outcome = repay(&debt(CurrencyCode::usd()), &operation, money(100), None, None, true).unwrap();
    assert_eq!(outcome.surplus.as_ref().map(|s| s.amount_e4), Some(money(1000)));
}

/// Dollars that reached a dollar account: the surplus is the dollars over, at their rubles.
#[test]
fn dollarsOverADollarDebtAreASurplusInDollars() {
    let operation = back_in("120", CurrencyCode::usd(), Some("10800"), None);
    let outcome = repay(&debt(CurrencyCode::usd()), &operation, money(100), None, None, true).unwrap();
    let surplus = outcome.surplus.as_ref().unwrap();
    assert_eq!(surplus.currency, CurrencyCode::usd());
    assert_eq!(surplus.amount_e4, money(20));
    assert_eq!(surplus.amount_rub_e4, money(1800));
}

/// 9,000 ₽ lent as 100 $ through the journal, 1,850 ₽ more as 20 $ by an operation.
#[test]
fn theCostRateIsTheRublesLentOverTheAmount() {
    let lent_by_operation = Transaction {
        id: id(30),
        amount_rub_e4: money(1850),
        payment_method_id: Some(card()),
        debt_id: Some(id(200)),
        ..Transaction::new(TransactionKind::Expense, moment("2026-08-01"), CurrencyCode::usd(), money(20))
    };
    let mut cash = DebtRules::make_entry(NewDebtEntry {
        id: id(31),
        ..NewDebtEntry::new(id(200), DebtEntryKind::Borrowed, money(100))
    });
    cash.account_currency = Some(CurrencyCode::rub());
    cash.account_amount_e4 = Some(money(9000));
    let via_operation = DebtRules::make_entry(NewDebtEntry {
        id: id(32),
        transaction_id: Some(id(30)),
        ..NewDebtEntry::new(id(200), DebtEntryKind::Borrowed, money(20))
    });
    let rate = DebtRules::cost_rate(
        &debt(CurrencyCode::usd()),
        &[cash.clone(), via_operation],
        &HashMap::from([(id(30), lent_by_operation)]),
    );
    assert_eq!(rate, Some("90.4167".parse::<Decimal>().unwrap()));
    assert_eq!(DebtRules::cost_rate(&rub_debt(), &[cash], &HashMap::new()), None);
    assert_eq!(DebtRules::cost_rate(&debt(CurrencyCode::usd()), &[], &HashMap::new()), None);
}

#[test]
fn aZeroBalanceMakesAllOfItSurplus() {
    let outcome = repay(&rub_debt(), &back("500"), AmountE4::ZERO, None, None, true).unwrap();
    assert!(outcome.line.is_none());
    assert_eq!(outcome.applied, AmountE4::ZERO);
    assert!(outcome.closes);
    assert_eq!(outcome.surplus.as_ref().map(|s| s.amount_e4), Some(money(500)));
}

#[test]
fn moneyThatGrowsTheDebtOrIsInAnotherCurrencyIsNoRepayment() {
    let lent = Transaction { kind: TransactionKind::Expense, ..back("500") };
    assert_eq!(repay(&rub_debt(), &lent, money(1000), None, None, true).err(), Some(RepaymentError::NotARepayment));
    assert_eq!(
        repay(&debt(CurrencyCode::usd()), &back("500"), money(1000), None, None, true).err(),
        Some(RepaymentError::OtherCurrency)
    );
}
