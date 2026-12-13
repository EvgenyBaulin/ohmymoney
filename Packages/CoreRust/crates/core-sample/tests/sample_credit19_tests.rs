//! Port of CoreSampleTests/SampleCredit19Tests.swift: the credit the sample adds after the capital
//! — its own sequence of draws, pinned; every layer under it left as it was, but for the marks of
//! reviewed debts and the main card; and the credit card, the instalment plan, the early repayment
//! and the pledge the way the app keeps them.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::{FEATURE_SEED, every_feature, moscow, through_the_capital, through_the_credit};
use core_accounting::cards::cards_migration::CardsMigration;
use core_accounting::debt_rules::DebtRules;
use core_accounting::transfer_rules::TransferRules;
use core_kit::model::{
    BalanceKey, CreditGrace, DebtCostEvery, DebtCostKind, DebtDirection, DebtEntryKind, PaymentMethodKind,
    PrepayChoice, ReconciliationKind, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Instant, Uuid};
use core_sample::SampleDataGenerator;
use core_sample::sample_credit19::{CASH_TAKEN, latest_statement, t_bank_terms};

fn day_of(entry: &TransactionEntry) -> DateOnly {
    moscow().day_of(entry.transaction.occurred_at)
}

fn decimal(text: &str) -> Decimal {
    text.parse().expect("a decimal")
}

#[test]
fn theLayerDrawsTheSameSequence() {
    let set = through_the_credit("en");
    assert_eq!(
        common::credit_digest(&set, &through_the_capital("en")),
        "5da3b432a8931485ee25cf88792403ea9b78229eb4c15295826d51fdda6faed7",
        "the credit layer drew a different sequence"
    );
}

/// Everything under the layer is kept, but for the marks of reviewed debts and the main card of
/// the main account; the money the layers under it expect at the end moves only by what this one
/// adds.
#[test]
fn theLayersUnderItAreKept() {
    let earlier = through_the_capital("en");
    let set = through_the_credit("en");
    let entries: HashSet<Uuid> = set.entries.iter().map(|e| e.transaction.id).collect();
    assert!(earlier.entries.iter().all(|e| entries.contains(&e.transaction.id)));
    let old: HashSet<Uuid> = earlier.entries.iter().map(|e| e.transaction.id).collect();
    let kept: Vec<_> = set.entries.iter().filter(|e| old.contains(&e.transaction.id)).cloned().collect();
    assert_eq!(kept, earlier.entries);
    let kept: Vec<_> = set.transfers.iter().filter(|t| earlier.transfers.contains(t)).cloned().collect();
    assert_eq!(kept, earlier.transfers);
    assert_eq!(set.reconciliations[..earlier.reconciliations.len()], earlier.reconciliations[..]);
    assert_eq!(set.reconciled_balances[..earlier.reconciled_balances.len()], earlier.reconciled_balances[..]);
    // The limits of the planning are sized by the spending of the months, which the layer adds
    // to; everything else of the planning is as it was.
    let (now, before) = (set.planning(), earlier.planning());
    assert_eq!(now.scheduled, before.scheduled);
    assert_eq!(now.prices, before.prices);
    assert_eq!(now.expected, before.expected);
    assert_eq!(now.expected_links, before.expected_links);
    assert_eq!(
        now.budgets.iter().map(|b| b.id).collect::<Vec<_>>(),
        before.budgets.iter().map(|b| b.id).collect::<Vec<_>>()
    );
    assert!(set.assets == earlier.assets && set.asset_valuations == earlier.asset_valuations);
    assert_eq!(set.categories[..earlier.categories.len()], earlier.categories[..]);
    let mut unmarked = set.debts[..earlier.debts.len()].to_vec();
    for (index, debt) in unmarked.iter_mut().enumerate() {
        debt.terms_reviewed = earlier.debts[index].terms_reviewed;
    }
    assert_eq!(unmarked, earlier.debts);
    assert_eq!(set.debt_entries[..earlier.debt_entries.len()], earlier.debt_entries[..]);
    let mut without_main_card = set.payment_methods[..earlier.payment_methods.len()].to_vec();
    for account in &mut without_main_card {
        account.main_card_id = None;
    }
    assert_eq!(without_main_card, earlier.payment_methods);
    assert_eq!(set.cards[..earlier.cards.len()], earlier.cards[..]);
}

/// The sample is written by this version: no debt in it is an old one to ask about.
#[test]
fn everyDebtIsReviewed() {
    assert!(every_feature("en", None, false).debts.iter().all(|d| d.terms_reviewed));
    assert!(through_the_capital("en").debts.iter().any(|d| !d.terms_reviewed), "the marks are this layer's");
}

/// The main account has two cards; its own card is its main card.
#[test]
fn theMainAccountHasItsMainCard() {
    let set = through_the_credit("en");
    let main = set.payment_methods.iter().find(|m| m.is_default && !m.archived).expect("main");
    assert!(set.cards.iter().filter(|c| c.account_id == main.id && !c.archived).count() >= 2);
    assert_eq!(main.main_card_id, Some(CardsMigration::card_id(main.id)));
    assert_eq!(set.payment_methods.iter().filter(|m| m.main_card_id.is_some()).count(), 1);
}

/// «Кредитка Т-Банка»: an account of the bank «Т-Банк» with the bank's terms, its first count at
/// zero before its latest statement, the purchases of that statement paid in full from the main
/// account before it is due, a purchase after it, and cash taken with the bank's fee.
#[test]
fn theCreditCardIsKeptAsTheBankKeepsIt() {
    let calendar = moscow();
    let set = through_the_credit("ru");
    let main = set.payment_methods.iter().find(|m| m.is_default && !m.archived).map(|m| m.id);
    let card = set.payment_methods.iter().find(|m| m.is_credit_card()).expect("credit card");
    assert!(
        card.name == "Кредитка Т-Банка"
            && card.kind == PaymentMethodKind::Card
            && card.currency == Some(CurrencyCode::rub())
    );
    let bank = set.banks.iter().find(|b| Some(b.id) == card.bank_id).expect("bank");
    assert_eq!(bank.name, "Т-Банк");
    assert_eq!(card.credit, Some(t_bank_terms()));
    let terms = card.credit.as_ref().expect("terms");
    assert_eq!(terms.limit_e4, AmountE4::whole(150_000));
    assert_eq!(terms.grace, CreditGrace::Statement { day: 5, pay_days: 25 });
    assert!(terms.purchase_rate == Some(decimal("29.9")) && terms.cash_rate == Some(decimal("49.9")));
    assert!(terms.min_percent == Some(Decimal::from(8)) && terms.min_floor_e4 == Some(AmountE4::whole(600)));
    assert!(terms.cash_fee_percent == Some(decimal("2.9")) && terms.cash_fee_fixed_e4 == Some(AmountE4::whole(290)));
    assert!(terms.cash_without_grace);
    assert!(set.cards.iter().any(|c| c.account_id == card.id && c.name == card.name));

    let statement = latest_statement(set.last_day);
    assert!(statement.day == 5 && statement < set.last_day);
    let opening =
        set.reconciled_balances.iter().find(|b| b.account_id == card.id && b.is_starting_point()).expect("opening");
    assert!(opening.actual_e4.is_zero());
    let count = set.reconciliations.iter().find(|r| r.id == opening.reconciliation_id).expect("count");
    assert!(count.date < statement && count.kind == ReconciliationKind::Opening);

    let purchases: Vec<_> = set
        .entries
        .iter()
        .filter(|e| {
            e.transaction.payment_method_id == Some(card.id)
                && e.transaction.kind == TransactionKind::Expense
                && e.transaction.external_id.is_none()
        })
        .collect();
    let in_statement: Vec<_> = purchases.iter().filter(|e| day_of(e) <= statement).collect();
    assert_eq!(in_statement.len(), 3);
    assert_eq!(purchases.len(), 4);
    assert!(in_statement.iter().all(|e| day_of(e) > count.date));
    let owed = AmountE4::sum(in_statement.iter().map(|e| e.transaction.amount_e4));
    let paid = set.transfers.iter().find(|t| t.to_account_id == card.id).expect("paid");
    let paid_on = calendar.day_of(paid.occurred_at);
    assert!(Some(paid.from_account_id) == main && paid.from_amount_e4 == owed);
    assert!(paid_on > statement && paid_on <= calendar.adding_days(25, statement));
    assert!(paid_on > calendar.adding_days(-14, set.last_day), "after the count");

    let cash = set.transfers.iter().find(|t| t.from_account_id == card.id).expect("cash");
    assert_eq!(
        set.payment_methods.iter().find(|m| m.id == cash.to_account_id).map(|m| m.kind),
        Some(PaymentMethodKind::Cash)
    );
    assert_eq!(cash.from_amount_e4, CASH_TAKEN);
    assert!(calendar.day_of(cash.occurred_at) > statement);
    let fee = set
        .entries
        .iter()
        .find(|e| e.transaction.external_id.as_deref() == Some(TransferRules::fee_key(cash.id).as_str()))
        .expect("fee");
    // 2.9 % of 5,000 is 145, and 290 on top.
    assert_eq!(fee.transaction.amount_e4, AmountE4::whole(435));
    assert_eq!(fee.transaction.payment_method_id, Some(card.id));
    assert_eq!(fee.transaction.occurred_at, cash.occurred_at);
    // Paid off whole that evening from the main account: the card ends at zero.
    let pay_off = set.transfers.iter().rev().find(|t| t.to_account_id == card.id && t.id != paid.id).expect("pay off");
    assert!(Some(pay_off.from_account_id) == main && pay_off.occurred_at >= cash.occurred_at);
    assert_eq!(
        pay_off.from_amount_e4,
        AmountE4::sum(purchases.iter().map(|e| e.transaction.amount_e4)) - owed
            + CASH_TAKEN
            + fee.transaction.amount_e4
    );
    assert_eq!(
        set.account_expectations.get(&BalanceKey { account_id: card.id, currency: CurrencyCode::rub() }),
        Some(&AmountE4::ZERO)
    );
}

/// «Пылесос»: 12,000 in four parts every two weeks from the day of the purchase, the first paid
/// that day; the next due is after the last day, so nothing is overdue.
#[test]
fn theInstalmentPlanHasItsFirstPartPaid() {
    let set = through_the_credit("ru");
    let plan = set.debts.iter().find(|d| d.is_instalment_plan()).expect("plan");
    assert!(plan.name == "Пылесос" && plan.parts == Some(4) && plan.direction == DebtDirection::IOwe);
    assert!(
        plan.steps.as_ref().map(|s| s.every_days) == Some(14) && !plan.payments_are_expenses && plan.terms_reviewed
    );
    assert!(plan.markup_e4.is_none());
    let steps = plan.steps.as_ref().expect("steps");
    let purchase = set.entries.iter().find(|e| e.transaction.credit_debt_id == Some(plan.id)).expect("purchase");
    assert_eq!(day_of(purchase), steps.first_due);
    assert_eq!(purchase.transaction.amount_e4, AmountE4::whole(12_000));
    let lines: Vec<_> = set.debt_entries.iter().filter(|e| e.debt_id == plan.id).collect();
    assert_eq!(lines.iter().map(|l| l.kind).collect::<Vec<_>>(), vec![DebtEntryKind::Borrowed, DebtEntryKind::Payment]);
    assert!(lines[0].amount_e4 == AmountE4::whole(12_000) && lines[0].transaction_id == Some(purchase.transaction.id));
    assert!(lines[1].amount_e4 == AmountE4::whole(-3_000) && lines[1].date == Some(steps.first_due));
    let payment = set.entries.iter().find(|e| Some(e.transaction.id) == lines[1].transaction_id).expect("payment");
    assert!(payment.transaction.debt_id == Some(plan.id) && payment.transaction.amount_e4 == AmountE4::whole(3_000));
    assert!(moscow().adding_days(14, steps.first_due) > set.last_day);
}

/// The bank loan: an early repayment of 50,000 «a shorter term» after the main account's count, my
/// spending in its subcategory; its insurance paid once the day it began, before the history, with
/// no operation.
#[test]
fn theBankLoanHasAnEarlyRepaymentAndItsInsurance() {
    let set = through_the_credit("ru");
    let loan = set.debts.iter().find(|d| d.name == "Кредит в банке").expect("loan");
    let prepay = set.debt_entries.iter().find(|e| e.debt_id == loan.id && e.prepay.is_some()).expect("prepay");
    assert!(prepay.prepay == Some(PrepayChoice::Term) && prepay.kind == DebtEntryKind::Payment);
    assert_eq!(prepay.amount_e4, AmountE4::whole(-50_000));
    let payment = set.entries.iter().find(|e| Some(e.transaction.id) == prepay.transaction_id).expect("payment");
    assert_eq!(payment.transaction.debt_id, Some(loan.id));
    assert_eq!(payment.parts.first().and_then(|p| p.category_id), loan.loans_subcategory_id);
    assert!(day_of(payment) > moscow().adding_days(-14, set.last_day));
    assert!(DebtRules::balance_of(loan.id, &set.debt_entries).raw > 0);

    let cost = set.debt_costs.first().expect("cost");
    assert_eq!(set.debt_costs.len(), 1);
    assert!(cost.debt_id == loan.id && cost.kind == DebtCostKind::Insurance && cost.every == DebtCostEvery::Once);
    assert!(cost.transaction_id.is_none() && !cost.in_loan);
    assert!(cost.day < set.first_day, "paid long before the history");
}

/// «Залог за квартиру»: 30,000 owed back to me in four months, given without money moving inside
/// the history.
#[test]
fn thePledgeIsOwedBackInFourMonths() {
    let set = through_the_credit("ru");
    let pledge = set.debts.iter().find(|d| d.pledge).expect("pledge");
    assert!(pledge.name == "Залог за квартиру" && pledge.direction == DebtDirection::OwedToMe);
    assert!(!pledge.payments_are_expenses && pledge.terms_reviewed && !pledge.closed);
    let lines: Vec<_> = set.debt_entries.iter().filter(|e| e.debt_id == pledge.id).collect();
    assert!(lines.len() == 1 && lines[0].kind == DebtEntryKind::Adjustment);
    assert_eq!(lines[0].amount_e4, AmountE4::whole(30_000));
    let given = lines[0].date.expect("given");
    let return_by = pledge.return_by.expect("return by");
    assert_eq!(return_by.month_key(), given.month_key().next().next().next().next());
    assert!(return_by > set.last_day);
}

/// Every row that moves money on an account counted before is dated after that account's last
/// count; nothing comes after the moment the set is made.
#[test]
fn nothingMovesMoneyBeforeACountOfItsAccount() {
    let earlier = through_the_capital("en");
    let set = through_the_credit("en");
    let last_count = |account: Uuid| -> Option<Instant> {
        earlier
            .reconciled_balances
            .iter()
            .filter(|b| b.account_id == account)
            .filter_map(|row| earlier.reconciliations.iter().find(|r| r.id == row.reconciliation_id))
            .filter_map(|r| r.reconciled_at)
            .max()
    };
    let old: HashSet<Uuid> = earlier.entries.iter().map(|e| e.transaction.id).collect();
    for entry in set.entries.iter().filter(|e| !old.contains(&e.transaction.id)) {
        let moves_money =
            entry.transaction.credit_debt_id.is_none() && !entry.parts.iter().all(|p| p.goal_id.is_some());
        if !moves_money {
            continue;
        }
        let Some(account) = entry.transaction.payment_method_id else { continue };
        let Some(counted) = last_count(account) else { continue };
        assert!(entry.transaction.occurred_at > counted, "{}", entry.transaction.note.clone().unwrap_or_default());
    }
    let transfers: HashSet<Uuid> = earlier.transfers.iter().map(|t| t.id).collect();
    for transfer in set.transfers.iter().filter(|t| !transfers.contains(&t.id)) {
        for account in [transfer.from_account_id, transfer.to_account_id] {
            if let Some(counted) = last_count(account) {
                assert!(transfer.occurred_at > counted);
            }
        }
    }
}

#[test]
fn theNamesFollowTheLanguage() {
    let set = through_the_credit("en");
    assert!(set.payment_methods.iter().any(|m| m.name == "T-Bank credit card"));
    assert!(set.banks.iter().any(|b| b.name == "T-Bank"));
    assert!(set.debts.iter().any(|d| d.name == "Vacuum cleaner"));
    assert!(set.debts.iter().any(|d| d.name == "Rental deposit"));
}

/// The same seed gives the same layer; applied once.
#[test]
fn theLayerIsAppliedOnce() {
    let first = every_feature("en", None, false);
    let again = first.with_every_feature(FEATURE_SEED, &moscow(), "en", None, false);
    assert!(again.debts == first.debts && again.entries == first.entries);
    assert_eq!(every_feature("en", None, false).debt_entries, first.debt_entries);
}

/// A history of a month gets the marks of reviewed debts, and nothing else of the layer.
#[test]
fn aShortHistoryGetsOnlyTheMarks() {
    let day = DateOnly::new(2026, 9, 1);
    let history = SampleDataGenerator::new(3).generate(1, day, None, &moscow(), "en", 1);
    let set = history.with_every_feature(3, &moscow(), "en", None, false);
    assert!(!set.payment_methods.iter().any(|m| m.is_credit_card()));
    assert!(!set.debts.iter().any(|d| d.pledge || d.is_instalment_plan() && d.steps.is_some()));
    assert!(set.debt_costs.is_empty() && set.payment_methods.iter().all(|m| m.main_card_id.is_none()));
    assert!(set.debts.iter().all(|d| d.terms_reviewed));
}

/// Made in the first hours of the last day, every moment of that day is clamped to `now`; the cash
/// taken from the card and the payment that clears it must come one after the other.
#[test]
fn theCashAndTheCardPaidOffKeepTheirOrderWhenNowClampsThem() {
    // The 6th is the day after the statement of the 5th: the cash is taken on the last day itself.
    let last_day = DateOnly::new(2026, 9, 6);
    let calendar = moscow();
    let history = SampleDataGenerator::new(FEATURE_SEED).generate(6, last_day, None, &calendar, "en", 1);
    for hours in [1, 5, 13] {
        let now = calendar.start_of_day(last_day).adding_seconds(hours * 3_600);
        let set = history
            .with_accounts(FEATURE_SEED, &calendar, "en", None)
            .with_layers_through_the_capital(FEATURE_SEED, &calendar, "en", Some(now), false)
            .with_credit_layer(FEATURE_SEED, &calendar, "en", Some(now));
        let card = set.payment_methods.iter().find(|a| a.is_credit_card()).expect("the credit card");
        let cash = set.transfers.iter().find(|t| t.from_account_id == card.id).expect("cash");
        let pay_off = set
            .transfers
            .iter()
            .rev()
            .find(|t| t.to_account_id == card.id && t.from_account_id != card.id)
            .expect("the payoff");
        assert!(cash.occurred_at < pay_off.occurred_at, "{hours}h");
        assert!(pay_off.occurred_at <= now, "{hours}h");
    }
}
