//! Port of CoreAccountingTests/MoneyBackTests.swift: money back, and money back settled by hand.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::money_back::{MoneyBack, MoneyBackPlan, MoneyBackRefusal, OwedRemainder};
use core_accounting::my_expenses_rule::{MyExpensesRule, OwedPart};
use core_accounting::operation_link::OperationLink;
use core_accounting::quality_resolver::ManualQualityHistory;
use core_accounting::reimbursement_resolver::{ReimbursementAllocation, ReimbursementError, ReimbursementResolver};
use core_kit::model::{Debt, DebtDirection, DebtType, ForWhom, ReimbursementLink, TransactionKind};
use core_kit::{AmountE4, CurrencyCode, Uuid, Zone};

fn anya() -> Uuid {
    id(40)
}

struct Owed {
    currency: CurrencyCode,
    amount: Option<i64>,
    returned: i64,
    provisional: bool,
}

impl Default for Owed {
    fn default() -> Self {
        Owed { currency: CurrencyCode::rub(), amount: None, returned: 0, provisional: false }
    }
}

fn owed_with(number: u64, rubles: i64, iso: &str, spec: Owed) -> OwedPart {
    OwedPart {
        part_id: id(number),
        transaction_id: id(number + 1000),
        occurred_at: moment(iso),
        debtor_person_id: Some(anya()),
        category_id: Some(StartingCategories::new().groceries),
        for_whom: ForWhom::Friends,
        amount_e4: money(spec.amount.unwrap_or(rubles)),
        amount_rub_e4: money(rubles),
        currency: spec.currency,
        rate_provisional: spec.provisional,
        returned_rub_e4: money(spec.returned),
        account_id: Some(id(1)),
        ..OwedPart::new(id(number), id(number + 1000), moment(iso), AmountE4::ZERO)
    }
}

fn owed(number: u64, rubles: i64, iso: &str) -> OwedPart {
    owed_with(number, rubles, iso, Owed::default())
}

fn usd_owed(number: u64, rubles: i64, iso: &str, amount: i64) -> OwedPart {
    owed_with(number, rubles, iso, Owed { currency: CurrencyCode::usd(), amount: Some(amount), ..Owed::default() })
}

struct Plan {
    currency: CurrencyCode,
    rubles: Option<i64>,
    provisional: bool,
    person: Option<Uuid>,
    debts: Vec<Debt>,
}

impl Default for Plan {
    fn default() -> Self {
        Plan { currency: CurrencyCode::rub(), rubles: None, provisional: false, person: None, debts: Vec::new() }
    }
}

fn plan_with(received: i64, owed: &[OwedPart], spec: Plan) -> MoneyBackPlan {
    MoneyBack::plan(
        money(received),
        spec.currency,
        money(spec.rubles.unwrap_or(received)),
        spec.provisional,
        spec.person.unwrap_or(anya()),
        owed,
        &spec.debts,
        &HashMap::new(),
    )
}

fn plan(received: i64, owed: &[OwedPart]) -> MoneyBackPlan {
    plan_with(received, owed, Plan::default())
}

fn usd(rubles: i64) -> Plan {
    Plan { currency: CurrencyCode::usd(), rubles: Some(rubles), ..Plan::default() }
}

fn amounts(plan: &MoneyBackPlan) -> Vec<AmountE4> {
    plan.allocations.iter().map(|a| a.amount_e4).collect()
}

fn outcome(
    plan: &MoneyBackPlan,
    account: Option<Uuid>,
) -> core_accounting::reimbursement_resolver::ReimbursementOutcome {
    MoneyBack::outcome(plan, id(9), account, &mut Uuid::new_v4)
}

fn loan_to(debt: u64, person: Uuid, name: &str) -> Debt {
    Debt { id: id(debt), person_id: Some(person), ..Debt::new(DebtDirection::OwedToMe, DebtType::Personal, name) }
}

#[test]
fn thePartCoveredPartlyStaysOpenWithWhatIsLeft() {
    let result = plan(1700, &[owed(2, 1500, "2026-03-05"), owed(1, 1000, "2026-03-01")]);
    assert_eq!(result.refusal, None);
    assert_eq!(result.allocations.iter().map(|a| a.part_id).collect::<Vec<_>>(), vec![id(1), id(2)]);
    assert_eq!(amounts(&result), vec![money(1000), money(700)]);
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(result.still_owed, vec![OwedRemainder { part_id: id(2), remaining_rub_e4: money(800) }]);
    assert_eq!(result.surplus, AmountE4::ZERO);
    let o = outcome(&result, Some(id(1)));
    assert!(o.shortfalls.is_empty());
    assert_eq!(o.closed_part_ids, vec![id(1)]);
    assert_eq!(o.links.iter().map(|l| l.amount_e4).collect::<Vec<_>>(), vec![money(1000), money(700)]);
    assert!(o.surplus.is_none());
}

#[test]
fn whatCameBackEarlierIsNotOwedAgain() {
    let result = plan(800, &[owed_with(2, 1500, "2026-03-05", Owed { returned: 700, ..Owed::default() })]);
    assert_eq!(amounts(&result), vec![money(800)]);
    assert_eq!(result.closes, vec![id(2)]);
    assert!(result.still_owed.is_empty());
}

#[test]
fn moneyOverEverythingOwedIsIncomeOnTheAccountItCameOnto() {
    let result = plan(2000, &[owed(1, 1500, "2026-03-01")]);
    assert_eq!(result.surplus, money(500));
    assert_eq!(result.surplus_rub, money(500));
    let surplus = outcome(&result, Some(id(3))).surplus.unwrap();
    assert_eq!(surplus.amount_e4, money(500));
    assert_eq!(surplus.currency, CurrencyCode::rub());
    assert_eq!(surplus.account_id, Some(id(3)));
}

#[test]
fn theSameCurrencyClosesExactlyAtAnotherRate() {
    let result = plan_with(50, &[usd_owed(1, 4750, "2026-03-01", 50)], usd(4600));
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(amounts(&result), vec![money(4750)]);
    assert_eq!(result.surplus, AmountE4::ZERO);
    assert_eq!(result.surplus_rub, AmountE4::ZERO);
}

#[test]
fn partOfADollarPartComesBackInDollars() {
    let result = plan_with(40, &[usd_owed(1, 9000, "2026-03-01", 100)], usd(3800));
    assert_eq!(amounts(&result), vec![money(3600)]);
    assert!(result.closes.is_empty());
    assert_eq!(result.still_owed, vec![OwedRemainder { part_id: id(1), remaining_rub_e4: money(5400) }]);
}

#[test]
fn dollarsBackForARublePartCountAtTheirOwnRate() {
    let result = plan_with(20, &[owed(1, 1000, "2026-03-01")], usd(2000));
    assert_eq!(amounts(&result), vec![money(1000)]);
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(result.surplus, money(10));
    assert_eq!(result.surplus_rub, money(1000));
}

#[test]
fn theToleranceIsOnlyForForeignMoney() {
    assert_eq!(MoneyBack::tolerance(money(4750), false), AmountE4::ZERO);
    assert_eq!(MoneyBack::tolerance(money(4750), true), m("47.5"));
    assert_eq!(MoneyBack::tolerance(money(50), true), money(1));
    assert_eq!(MoneyBack::tolerance(money(100_000), true), money(50));
}

#[test]
fn aRemainderWithinTheToleranceClosesThePart() {
    let result = plan(4720, &[usd_owed(1, 4750, "2026-03-01", 50)]);
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(amounts(&result), vec![money(4720)]);
    assert!(result.still_owed.is_empty());
}

#[test]
fn inRublesAlonePartOfAPartIsNeverClosedByTolerance() {
    let result = plan(1499, &[owed(1, 1500, "2026-03-01")]);
    assert!(result.closes.is_empty());
    assert_eq!(result.still_owed, vec![OwedRemainder { part_id: id(1), remaining_rub_e4: money(1) }]);
}

#[test]
fn everySurplusIsIncome() {
    let result = plan(4780, &[usd_owed(1, 4750, "2026-03-01", 50)]);
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(result.surplus, money(30));
    assert_eq!(result.surplus_rub, money(30));
    assert_eq!(outcome(&result, None).surplus.map(|s| s.amount_e4), Some(money(30)));
    let mut dollars = usd_owed(2, 5000, "2026-03-01", 55);
    dollars.amount_e4 = m("55.56");
    let from_dollars = plan_with(56, &[dollars], usd(5040));
    assert_eq!(from_dollars.surplus, m("0.44"));
    assert_eq!(from_dollars.surplus_rub, m("39.6"));
}

#[test]
fn aSubKopeckCrumbIsNoIncome() {
    let part = owed(1, 1000, "2026-03-01");
    let exact = |text: &str| {
        MoneyBack::plan(
            m(text),
            CurrencyCode::rub(),
            m(text),
            false,
            anya(),
            std::slice::from_ref(&part),
            &[],
            &HashMap::new(),
        )
    };
    let crumb = exact("1000.0099");
    assert_eq!(crumb.closes, vec![id(1)]);
    assert_eq!(crumb.surplus, AmountE4::ZERO);
    assert_eq!(crumb.surplus_rub, AmountE4::ZERO);
    assert_eq!(exact("1000.01").surplus, m("0.01"));
}

#[test]
fn theOwnersSubscriptionExample() {
    let result = plan(2000, &[usd_owed(1, 1800, "2026-09-01", 20)]);
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(amounts(&result), vec![money(1800)]);
    assert_eq!(result.surplus, money(200));
    assert_eq!(result.surplus_rub, money(200));
}

#[test]
fn theMoneyBacksOwnProvisionalRateIsRefused() {
    let spec = Plan { provisional: true, ..usd(950) };
    assert_eq!(plan_with(10, &[owed(1, 1000, "2026-03-01")], spec).refusal, Some(MoneyBackRefusal::ProvisionalRate));
}

#[test]
fn partsOnAProvisionalRateAreSkippedAndSaidSo() {
    let waiting = owed_with(1, 1000, "2026-03-01", Owed { provisional: true, ..Owed::default() });
    let ready = owed(2, 500, "2026-03-02");
    let result = plan(500, &[waiting.clone(), ready]);
    assert_eq!(result.skipped_provisional, vec![id(1)]);
    assert_eq!(result.closes, vec![id(2)]);
    assert_eq!(result.still_owed.iter().map(|o| o.part_id).collect::<Vec<_>>(), vec![id(1)]);
    assert_eq!(plan(500, &[waiting]).refusal, Some(MoneyBackRefusal::OnlyProvisional));
}

#[test]
fn noSurplusWhilePartsOnAProvisionalRateAreStillOwed() {
    let rubles = owed(1, 1000, "2026-03-01");
    let dollars = owed_with(
        2,
        4500,
        "2026-03-02",
        Owed { currency: CurrencyCode::usd(), amount: Some(50), provisional: true, ..Owed::default() },
    );
    let result = plan(5500, &[rubles.clone(), dollars.clone()]);
    assert_eq!(result.refusal, Some(MoneyBackRefusal::ProvisionalPartsOwed));
    assert_eq!(result.skipped_provisional, vec![id(2)]);
    assert!(result.allocations.is_empty());
    assert_eq!(result.surplus, AmountE4::ZERO);
    assert!(outcome(&result, None).surplus.is_none());
    let exact = plan(1000, &[rubles, dollars]);
    assert_eq!(exact.refusal, None);
    assert_eq!(exact.closes, vec![id(1)]);
    assert_eq!(exact.skipped_provisional, vec![id(2)]);
}

#[test]
fn somebodyWhoOwesNothingIsOfferedIncomeOrARepaymentOfTheirDebt() {
    assert_eq!(plan(500, &[]).refusal, Some(MoneyBackRefusal::OwesNothing));
    let debt = loan_to(200, anya(), "Loan to Anya");
    assert_eq!(
        plan_with(500, &[], Plan { debts: vec![debt.clone()], ..Plan::default() }).refusal,
        Some(MoneyBackRefusal::OwesOnDebt(id(200)))
    );
    let closed = Debt { closed: true, ..debt };
    assert_eq!(
        plan_with(500, &[], Plan { debts: vec![closed], ..Plan::default() }).refusal,
        Some(MoneyBackRefusal::OwesNothing)
    );
}

#[test]
fn owesOnDebtOnlyWhileTheDebtHasABalance() {
    let debt = loan_to(200, anya(), "Loan to Anya");
    let refusal = |balances: HashMap<Uuid, AmountE4>| {
        MoneyBack::plan(
            money(500),
            CurrencyCode::rub(),
            money(500),
            false,
            anya(),
            &[],
            std::slice::from_ref(&debt),
            &balances,
        )
        .refusal
    };
    assert_eq!(refusal(HashMap::from([(id(200), money(300))])), Some(MoneyBackRefusal::OwesOnDebt(id(200))));
    assert_eq!(refusal(HashMap::from([(id(200), AmountE4::ZERO)])), Some(MoneyBackRefusal::OwesNothing));
    assert_eq!(refusal(HashMap::from([(id(200), money(-10))])), Some(MoneyBackRefusal::OwesNothing));
    assert_eq!(refusal(HashMap::new()), Some(MoneyBackRefusal::OwesOnDebt(id(200))));
}

#[test]
fn onlyThePersonsOwnDebtIsOffered() {
    let boris = id(41);
    let debts = vec![loan_to(201, boris, "A loan to Boris"), loan_to(202, anya(), "Loan to Anya")];
    let ask =
        |person: Option<Uuid>| plan_with(500, &[], Plan { person, debts: debts.clone(), ..Plan::default() }).refusal;
    assert_eq!(ask(None), Some(MoneyBackRefusal::OwesOnDebt(id(202))));
    assert_eq!(ask(Some(boris)), Some(MoneyBackRefusal::OwesOnDebt(id(201))));
    assert_eq!(ask(Some(id(42))), Some(MoneyBackRefusal::OwesNothing));
}

#[test]
fn whatIsLeftIsWrittenOffFromThePurchasesAccount() {
    let categories = StartingCategories::new();
    let part = owed_with(1, 1500, "2026-03-01", Owed { returned: 700, ..Owed::default() });
    let entry = MoneyBack::remainder_write_off(
        &part,
        moment("2026-03-10"),
        id(77),
        &categories.tree,
        &ManualQualityHistory::new(&[]),
        moment("2026-03-10"),
        &Zone::moscow(),
    );
    assert_eq!(entry.id(), id(77));
    assert_eq!(entry.transaction.kind, TransactionKind::Expense);
    assert_eq!(entry.transaction.amount_e4, money(800));
    assert_eq!(entry.transaction.amount_rub_e4, money(800));
    assert_eq!(entry.transaction.payment_method_id, Some(id(1)));
    assert_eq!(entry.parts.first().and_then(|p| p.category_id), Some(categories.groceries));
    assert_eq!(entry.parts.first().and_then(|p| p.for_person_id), Some(anya()));
    let link = OperationLink::from_external_id(entry.transaction.external_id.as_deref()).unwrap();
    assert_eq!(link, OperationLink::RemainderWriteOff { part: id(1).to_string(), operation: id(77).to_string() });
    assert!(link.is_bookkeeping());
}

fn reimbursable(part_id: Uuid, amount: AmountE4, category: Option<Uuid>) -> core_kit::model::TransactionPart {
    part_with(part_id, amount, PartSpec { category, reimbursable: true, debtor: Some(id(40)), ..Default::default() })
}

fn link(amount: i64) -> ReimbursementLink {
    ReimbursementLink { reimbursement_tx_id: id(5), part_id: id(11), amount_e4: money(amount), ..Default::default() }
}

fn purchase() -> core_kit::model::TransactionEntry {
    entry_with(
        id(1),
        EntrySpec { on: "2026-03-01", ..Default::default() },
        vec![reimbursable(id(11), money(1500), None)],
    )
}

#[test]
fn noShortfallForMoneyThatAlreadyCameBack() {
    let categories = StartingCategories::new();
    let purchase = entry_with(
        id(1),
        EntrySpec { on: "2026-03-01", ..Default::default() },
        vec![reimbursable(id(11), money(1500), Some(categories.groceries))],
    );
    let owed = MyExpensesRule::owed_to_me(&[purchase], &[link(700)]);
    assert_eq!(owed.iter().map(|o| o.remaining_rub_e4()).collect::<Vec<_>>(), vec![money(800)]);
    let in_rubles: Vec<OwedPart> = owed.iter().map(|o| o.in_rubles()).collect();
    let outcome =
        ReimbursementResolver::resolve(id(9), AmountE4::ZERO, &in_rubles, None, None, &mut Uuid::new_v4).unwrap();
    assert_eq!(outcome.shortfalls.iter().map(|s| s.amount_e4).collect::<Vec<_>>(), vec![money(800)]);
    assert_eq!(outcome.closed_part_ids, vec![id(11)]);
}

#[test]
fn aShareAboveWhatIsStillOwedIsRefused() {
    let owed: Vec<OwedPart> =
        MyExpensesRule::owed_to_me(&[purchase()], &[link(700)]).iter().map(|o| o.in_rubles()).collect();
    let allocation = [ReimbursementAllocation { part_id: id(11), amount_e4: money(900) }];
    assert_eq!(
        ReimbursementResolver::resolve(id(9), money(1000), &owed, Some(&allocation), None, &mut Uuid::new_v4).err(),
        Some(ReimbursementError::AllocationExceedsPart(id(11)))
    );
}

#[test]
fn aShortfallIsSpendingFromThePurchasesAccount() {
    let mut purchase = purchase();
    purchase.transaction.payment_method_id = Some(id(3));
    let owed: Vec<OwedPart> = MyExpensesRule::owed_to_me(&[purchase], &[]).iter().map(|o| o.in_rubles()).collect();
    let outcome =
        ReimbursementResolver::resolve(id(9), money(1000), &owed, None, Some(id(4)), &mut Uuid::new_v4).unwrap();
    assert_eq!(outcome.shortfalls.first().and_then(|s| s.account_id), Some(id(3)));
    assert!(outcome.surplus.is_none());
}

#[test]
fn aLinkOfDeletedMoneyBackGivesNothingBack() {
    let gone = entry_with(
        id(5),
        EntrySpec { kind: TransactionKind::Reimbursement, on: "2026-03-02", deleted: true, ..Default::default() },
        vec![part(id(51), money(700), None)],
    );
    assert_eq!(
        MyExpensesRule::owed_to_me(&[purchase(), gone], &[link(700)])
            .iter()
            .map(|o| o.remaining_rub_e4())
            .collect::<Vec<_>>(),
        vec![money(1500)]
    );
    assert_eq!(MyExpensesRule::total_owed_to_me(&[purchase()], &[link(700)]), money(800));
}
