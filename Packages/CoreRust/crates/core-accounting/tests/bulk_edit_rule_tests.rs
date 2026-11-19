//! Port of CoreAccountingTests/BulkEditRuleTests.swift: changing many operations at once.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::*;
use core_accounting::bulk_edit_rule::{BulkEdit, BulkEditPlan, BulkEditRule, BulkSkip, BulkSkipReason};
use core_accounting::category_tree::CategoryTree;
use core_accounting::debt_rules::DebtRules;
use core_accounting::my_expenses_rule::MyExpensesRule;
use core_accounting::quality_resolver::ManualQualityHistory;
use core_accounting::refund_index::RefundIndex;
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::model::{
    CategoryKind, CategorySource, Debt, DebtDirection, DebtOrigin, DebtType, ForWhom, PaymentMethod, PaymentMethodKind,
    Quality, QualitySource, ReimbursementStatus, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal, Uuid};

use BulkSkipReason as R;

fn c() -> StartingCategories {
    StartingCategories::new()
}

fn plan_with(edit: BulkEdit, entries: &[TransactionEntry], history: &ManualQualityHistory) -> BulkEditPlan {
    BulkEditRule::plan(&edit, entries, &c().tree, history, &[], &DayRates::empty(), &CalendarContext::utc())
}

fn plan(edit: BulkEdit, entries: &[TransactionEntry]) -> BulkEditPlan {
    plan_with(edit, entries, &ManualQualityHistory::new(&[]))
}

fn cat(part_id: u64, amount: i64, category: Uuid) -> TransactionPart {
    part(id(part_id), money(amount), Some(category))
}

fn spec_part(part_id: u64, amount: i64, spec: PartSpec) -> TransactionPart {
    part_with(id(part_id), money(amount), spec)
}

fn op(n: u64, parts: Vec<TransactionPart>) -> TransactionEntry {
    entry(id(n), parts)
}

fn op_with(n: u64, spec: EntrySpec, parts: Vec<TransactionPart>) -> TransactionEntry {
    entry_with(id(n), spec, parts)
}

fn of_kind(kind: TransactionKind) -> EntrySpec {
    EntrySpec { kind, ..Default::default() }
}

fn groceries(n: u64) -> TransactionEntry {
    op(n, vec![cat(n * 10 + 1, 100, c().groceries)])
}

fn skip(n: u64, reason: BulkSkipReason) -> BulkSkip {
    BulkSkip::new(id(n), reason)
}

fn partial(n: u64, reason: BulkSkipReason) -> BulkSkip {
    BulkSkip { is_partial: true, ..BulkSkip::new(id(n), reason) }
}

fn ids(list: &[Uuid]) -> Vec<Uuid> {
    list.to_vec()
}

fn reasons(plan: &BulkEditPlan) -> Vec<BulkSkipReason> {
    plan.skipped.iter().map(|s| s.reason).collect()
}

fn salary(n: u64) -> TransactionEntry {
    op_with(n, of_kind(TransactionKind::Income), vec![cat(n * 10 + 1, 5000, c().salary)])
}

fn money_back(n: u64) -> TransactionEntry {
    op_with(n, of_kind(TransactionKind::Reimbursement), vec![part(id(n * 10 + 1), money(300), None)])
}

#[test]
fn aCategoryReachesEveryPartOfASplit() {
    let c = c();
    let mut receipt = op(1, vec![cat(11, 600, c.groceries), cat(12, 400, c.fuel)]);
    receipt.transaction.import_batch_id = Some(id(90));
    receipt.transaction.external_id = Some("bank:1".into());
    let result = plan(BulkEdit::Category(c.education), &[receipt.clone(), groceries(2)]);
    assert_eq!(result.changed_ids(), ids(&[id(1), id(2)]));
    assert_eq!(result.split_count, 1);
    assert!(result.touches_split());
    assert!(result.skipped.is_empty());
    let changed = &result.changed[0];
    assert_eq!(changed.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![Some(c.education); 2]);
    assert_eq!(changed.parts.iter().map(|p| p.category_source).collect::<Vec<_>>(), vec![CategorySource::Manual; 2]);
    assert_eq!(changed.parts.iter().map(|p| p.quality).collect::<Vec<_>>(), vec![Some(Quality::Good); 2]);
    assert_eq!(
        changed.parts.iter().map(|p| p.quality_source).collect::<Vec<_>>(),
        vec![Some(QualitySource::Category); 2]
    );
    assert_eq!(changed.transaction.created_at, receipt.transaction.created_at);
    assert_eq!(changed.transaction.import_batch_id, Some(id(90)));
    assert_eq!(changed.transaction.external_id.as_deref(), Some("bank:1"));
    assert_eq!(
        changed.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>(),
        receipt.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>()
    );
}

#[test]
fn aRatingIGaveByHandSurvivesACategoryChange() {
    let c = c();
    let rated = op(
        1,
        vec![spec_part(
            11,
            100,
            PartSpec {
                category: Some(c.groceries),
                quality: Some(Quality::Bad),
                quality_source: Some(QualitySource::Manual),
                ..Default::default()
            },
        )],
    );
    let changed = &plan(BulkEdit::Category(c.education), &[rated]).changed[0];
    assert_eq!(changed.parts[0].quality, Some(Quality::Bad));
    assert_eq!(changed.parts[0].quality_source, Some(QualitySource::Manual));
}

#[test]
fn aRatingFromMyHistoryIsKeptAfterACategoryChange() {
    let c = c();
    let taxi = op_with(
        1,
        EntrySpec { note: Some("Taxi home".into()), ..Default::default() },
        vec![spec_part(
            11,
            100,
            PartSpec {
                category: Some(c.groceries),
                quality: Some(Quality::Bad),
                quality_source: Some(QualitySource::History),
                ..Default::default()
            },
        )],
    );
    let history = ManualQualityHistory::new(&[("taxi home".to_string(), Quality::Bad)]);
    let remembered = &plan_with(BulkEdit::Category(c.education), std::slice::from_ref(&taxi), &history).changed[0];
    assert_eq!(remembered.parts[0].quality, Some(Quality::Bad));
    assert_eq!(remembered.parts[0].quality_source, Some(QualitySource::History));
    let forgotten = &plan(BulkEdit::Category(c.education), &[taxi]).changed[0];
    assert_eq!(forgotten.parts[0].quality, Some(Quality::Good));
    assert_eq!(forgotten.parts[0].quality_source, Some(QualitySource::Category));
}

#[test]
fn theCategoryHasToBeOfTheOperationsKind() {
    let c = c();
    let refund = op_with(2, of_kind(TransactionKind::Refund), vec![cat(21, 50, c.groceries)]);
    let all = [salary(1), refund, groceries(3)];
    let to_bonus = plan(BulkEdit::Category(c.bonus), &all);
    assert_eq!(to_bonus.changed_ids(), ids(&[id(1)]));
    assert_eq!(to_bonus.changed[0].parts[0].quality, None);
    assert_eq!(to_bonus.changed[0].parts[0].quality_source, None);
    assert_eq!(
        to_bonus.skipped.iter().map(|s| s.transaction_id).collect::<HashSet<_>>(),
        HashSet::from([id(2), id(3)])
    );
    assert!(to_bonus.skipped.iter().all(|s| s.reason == R::OtherKind && !s.is_partial));
    let to_fuel = plan(BulkEdit::Category(c.fuel), &all);
    assert_eq!(to_fuel.changed_ids(), ids(&[id(2), id(3)]));
    assert_eq!(to_fuel.skipped, vec![skip(1, R::OtherKind)]);
}

#[test]
fn whatTheCategoryChangeLeavesAloneAndWhy() {
    let c = c();
    let loan_payment =
        op_with(2, EntrySpec { debt_id: Some(id(200)), ..Default::default() }, vec![cat(21, 7000, c.loans_car)]);
    let contribution = op(3, vec![cat(31, 1000, c.goals_trip)]);
    let by_goal = op(
        4,
        vec![spec_part(41, 1000, PartSpec { category: Some(c.groceries), goal: Some(id(70)), ..Default::default() })],
    );
    let forgotten = op(5, vec![cat(51, 80, c.unknown)]);
    let result = plan(BulkEdit::Category(c.fuel), &[money_back(1), loan_payment, contribution, by_goal, forgotten]);
    assert!(result.changed.is_empty());
    assert_eq!(
        result.skipped,
        vec![
            skip(1, R::MoneyReturned),
            skip(2, R::DebtPayment),
            skip(3, R::GoalContribution),
            skip(4, R::GoalContribution),
            skip(5, R::SystemCategory),
        ]
    );
}

#[test]
fn aGoalPartOfASplitStaysWhileTheRestChanges() {
    let c = c();
    let mixed = op(1, vec![cat(11, 600, c.groceries), cat(12, 400, c.goals_trip)]);
    let result = plan(BulkEdit::Category(c.fuel), &[mixed]);
    assert_eq!(
        result.changed[0].parts.iter().map(|p| p.category_id).collect::<Vec<_>>(),
        vec![Some(c.fuel), Some(c.goals_trip)]
    );
    assert_eq!(result.skipped, vec![partial(1, R::GoalContribution)]);
    assert_eq!(result.partly_skipped().len(), 1);
    assert!(result.fully_skipped().is_empty());
}

#[test]
fn nothingIsMovedIntoASystemCategory() {
    let result = plan(BulkEdit::Category(c().loans_car), &[groceries(1)]);
    assert!(result.changed.is_empty());
    assert_eq!(result.skipped, vec![skip(1, R::SystemCategory)]);
}

#[test]
fn aRetiredOrUnknownCategoryIsNeverATarget() {
    let c = c();
    let (cafe, lunches) = (id(130), id(131));
    let tree = CategoryTree::new(&[
        category(c.groceries, None, CategoryKind::Expense, "Groceries", Some(Quality::Neutral), None),
        core_kit::model::Category {
            archived: true,
            ..category(cafe, None, CategoryKind::Expense, "Cafe", Some(Quality::Neutral), None)
        },
        category(lunches, Some(cafe), CategoryKind::Expense, "Lunches", None, None),
    ]);
    for target in [cafe, lunches, id(999)] {
        let result = BulkEditRule::plan(
            &BulkEdit::Category(target),
            &[groceries(1)],
            &tree,
            &ManualQualityHistory::new(&[]),
            &[],
            &DayRates::empty(),
            &CalendarContext::utc(),
        );
        assert!(result.changed.is_empty());
        assert_eq!(result.skipped, vec![skip(1, R::RetiredCategory)]);
    }
}

#[test]
fn aRefilingMovesOnlyThePartsInTheCategoriesNamed() {
    let c = c();
    let mut receipt = op(1, vec![cat(11, 300, c.groceries), cat(12, 700, c.fuel)]);
    receipt.parts[1].category_source = CategorySource::Model;
    let whole = op(2, vec![cat(21, 100, c.groceries), cat(22, 200, c.groceries)]);
    let elsewhere = op(3, vec![cat(31, 50, c.fuel)]);
    let result = plan(
        BulkEdit::Refile { from: HashSet::from([c.groceries]), to: c.education },
        &[receipt.clone(), whole, elsewhere],
    );
    assert_eq!(result.changed_ids(), ids(&[id(1), id(2)]));
    assert!(result.skipped.is_empty());
    assert_eq!(result.split_count, 1);
    let moved = &result.changed[0];
    assert_eq!(moved.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![Some(c.education), Some(c.fuel)]);
    assert_eq!(
        moved.parts.iter().map(|p| p.category_source).collect::<Vec<_>>(),
        vec![CategorySource::Manual, CategorySource::Model]
    );
    assert_eq!(moved.parts[1], receipt.parts[1]);
    assert_eq!(result.changed[1].parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![Some(c.education); 2]);
}

#[test]
fn anOperationAlreadyThereIsNeitherChangedNorSkipped() {
    let mut there = groceries(1);
    there.parts[0].category_source = CategorySource::Manual;
    there.parts[0].quality = Some(Quality::Neutral);
    there.parts[0].quality_source = Some(QualitySource::Category);
    let result = plan(BulkEdit::Category(c().groceries), &[there]);
    assert!(result.changed.is_empty());
    assert!(result.skipped.is_empty());
}

#[test]
fn aQualityBecomesMineExceptOnGoalsIncomeAndMoneyBack() {
    let c = c();
    let mixed = op(
        1,
        vec![
            spec_part(
                11,
                600,
                PartSpec { category: Some(c.groceries), quality: Some(Quality::Neutral), ..Default::default() },
            ),
            spec_part(
                12,
                400,
                PartSpec { category: Some(c.goals_trip), quality: Some(Quality::Good), ..Default::default() },
            ),
        ],
    );
    let refund = op_with(4, of_kind(TransactionKind::Refund), vec![cat(41, 50, c.groceries)]);
    let result = plan(BulkEdit::Quality(Quality::Bad), &[mixed, salary(2), money_back(3), refund]);
    assert_eq!(result.changed_ids(), ids(&[id(1), id(4)]));
    assert_eq!(
        result.changed[0].parts.iter().map(|p| p.quality).collect::<Vec<_>>(),
        vec![Some(Quality::Bad), Some(Quality::Good)]
    );
    assert_eq!(
        result.changed[0].parts.iter().map(|p| p.quality_source).collect::<Vec<_>>(),
        vec![Some(QualitySource::Manual), None]
    );
    assert_eq!(result.changed[1].parts[0].quality_source, Some(QualitySource::Manual));
    assert_eq!(result.skipped, vec![partial(1, R::GoalContribution), skip(2, R::NoQuality), skip(3, R::NoQuality)]);
}

#[test]
fn aGroupDropsThePersonAndAPersonTurnsMeIntoOther() {
    let mut with_person = groceries(1);
    with_person.parts[0].for_whom = ForWhom::Friends;
    with_person.parts[0].for_person_id = Some(id(60));
    let mine = groceries(2);
    let mut partner = groceries(3);
    partner.parts[0].for_whom = ForWhom::Partner;
    let to_family = plan(BulkEdit::ForWhom(ForWhom::Family), &[with_person, mine.clone()]);
    assert_eq!(to_family.changed.iter().map(|e| e.parts[0].for_whom).collect::<Vec<_>>(), vec![ForWhom::Family; 2]);
    assert_eq!(to_family.changed.iter().map(|e| e.parts[0].for_person_id).collect::<Vec<_>>(), vec![None, None]);
    let to_person = plan(BulkEdit::ForPerson(id(61)), &[mine, partner]);
    assert_eq!(to_person.changed.iter().map(|e| e.parts[0].for_person_id).collect::<Vec<_>>(), vec![Some(id(61)); 2]);
    assert_eq!(
        to_person.changed.iter().map(|e| e.parts[0].for_whom).collect::<Vec<_>>(),
        vec![ForWhom::Other, ForWhom::Partner]
    );
}

#[test]
fn forWhomLeavesPartsPaidForOthersAndMoneyBackAlone() {
    let c = c();
    let dinner = op(
        1,
        vec![
            cat(11, 200, c.groceries),
            spec_part(
                12,
                400,
                PartSpec {
                    category: Some(c.groceries),
                    for_whom: ForWhom::Friends,
                    reimbursable: true,
                    debtor: Some(id(50)),
                    ..Default::default()
                },
            ),
        ],
    );
    let theirs = op(
        2,
        vec![spec_part(
            21,
            400,
            PartSpec { category: Some(c.groceries), reimbursable: true, debtor: Some(id(50)), ..Default::default() },
        )],
    );
    let result = plan(BulkEdit::ForWhom(ForWhom::Partner), &[dinner, theirs, money_back(3)]);
    assert_eq!(result.changed_ids(), ids(&[id(1)]));
    assert_eq!(
        result.changed[0].parts.iter().map(|p| p.for_whom).collect::<Vec<_>>(),
        vec![ForWhom::Partner, ForWhom::Friends]
    );
    assert_eq!(
        result.skipped,
        vec![partial(1, R::PaidForSomebodyElse), skip(2, R::PaidForSomebodyElse), skip(3, R::MoneyReturned)]
    );
    assert_eq!(reasons(&plan(BulkEdit::ForPerson(id(61)), &[money_back(3)])), vec![R::MoneyReturned]);
}

#[test]
fn anEventGoesOnSpendingOnlyAndCanBeTakenAway() {
    let c = c();
    let split = op(3, vec![cat(31, 600, c.groceries), cat(32, 400, c.goals_trip)]);
    let refund = op_with(4, of_kind(TransactionKind::Refund), vec![cat(41, 100, c.groceries)]);
    let result = plan(BulkEdit::Event(Some(id(80))), &[salary(1), money_back(2), split, refund]);
    assert_eq!(result.changed_ids(), ids(&[id(3), id(4)]));
    assert_eq!(result.changed[0].parts.iter().map(|p| p.event_id).collect::<Vec<_>>(), vec![Some(id(80)); 2]);
    assert_eq!(result.skipped.iter().map(|s| s.transaction_id).collect::<Vec<_>>(), vec![id(1), id(2)]);
    assert!(result.skipped.iter().all(|s| s.reason == R::FieldNotForKind && !s.is_partial));
    assert_eq!(result.split_count, 1);
    let cleared = plan(BulkEdit::Event(None), &result.changed);
    assert!(cleared.changed.iter().all(|e| e.parts.iter().all(|p| p.event_id.is_none())));
}

#[test]
fn incomeHasNoForWhomAndMoneyBackHasNoPlace() {
    assert_eq!(reasons(&plan(BulkEdit::ForWhom(ForWhom::Family), &[salary(1)])), vec![R::FieldNotForKind]);
    assert_eq!(reasons(&plan(BulkEdit::ForPerson(id(61)), &[salary(1)])), vec![R::FieldNotForKind]);
    assert_eq!(reasons(&plan(BulkEdit::Place(Some(id(51))), &[money_back(2)])), vec![R::FieldNotForKind]);
    assert_eq!(reasons(&plan(BulkEdit::Place(Some(id(51))), &[salary(1)])), vec![R::IncomeHasNoPlace]);
    assert_eq!(reasons(&plan(BulkEdit::ForWhom(ForWhom::Family), &[money_back(2)])), vec![R::MoneyReturned]);
}

#[test]
fn placeAndPaymentMethodAreFieldsOfTheOperation() {
    let c = c();
    let split = op(1, vec![cat(11, 600, c.groceries), cat(12, 400, c.fuel)]);
    let both = [split, salary(2)];
    let place = plan(BulkEdit::Place(Some(id(81))), &both);
    assert_eq!(place.changed.iter().map(|e| e.transaction.place_id).collect::<Vec<_>>(), vec![Some(id(81))]);
    assert_eq!(place.split_count, 0);
    assert_eq!(place.skipped, vec![skip(2, R::IncomeHasNoPlace)]);
    let card = plan(BulkEdit::PaymentMethod(Some(id(82))), &both);
    assert_eq!(card.changed.iter().map(|e| e.transaction.payment_method_id).collect::<Vec<_>>(), vec![Some(id(82)); 2]);
    assert!(card.skipped.is_empty());
}

fn deletion(entries: &[TransactionEntry], deleted: &[Uuid], paid: &HashSet<Uuid>) -> BulkEditPlan {
    BulkEditRule::deletion(
        entries,
        &RefundIndex::new(entries, &HashMap::new()),
        &deleted.iter().copied().collect(),
        paid,
    )
}

fn on_credit(n: u64, amount: i64) -> TransactionEntry {
    op_with(
        n,
        EntrySpec { credit_debt_id: Some(id(201)), ..Default::default() },
        vec![cat(n * 10 + 1, amount, c().groceries)],
    )
}

#[test]
fn aPurchaseOnCreditIsNotDeletedFromTheList() {
    let loan_payment =
        op_with(2, EntrySpec { debt_id: Some(id(200)), ..Default::default() }, vec![cat(21, 7000, c().loans_car)]);
    let result = deletion(&[on_credit(1, 90000), loan_payment, groceries(3)], &[], &HashSet::new());
    assert_eq!(result.changed_ids(), ids(&[id(2), id(3)]));
    assert_eq!(result.skipped, vec![skip(1, R::CreditPurchase)]);
}

#[test]
fn aCreditPurchaseOfADeletedDebtCanBeDeleted() {
    let laptop = on_credit(1, 90000);
    let result = deletion(std::slice::from_ref(&laptop), &[id(201)], &HashSet::new());
    assert_eq!(result.changed_ids(), ids(&[id(1)]));
    assert!(result.skipped.is_empty());
    assert_eq!(deletion(&[laptop], &[id(202)], &HashSet::new()).skipped, vec![skip(1, R::CreditPurchase)]);
}

#[test]
fn aPaidCreditPurchaseOfADeletedDebtStays() {
    let phone = on_credit(1, 60000);
    let payments: Vec<TransactionEntry> = (2..=4)
        .map(|n| {
            op_with(
                n,
                EntrySpec { debt_id: Some(id(201)), ..Default::default() },
                vec![cat(n * 10, 5000, c().groceries)],
            )
        })
        .collect();
    let paid = DebtRules::paid_debts(&payments, &[]);
    assert_eq!(paid, HashSet::from([id(201)]));
    let result = deletion(std::slice::from_ref(&phone), &[id(201)], &paid);
    assert!(result.changed_ids().is_empty());
    assert_eq!(result.skipped, vec![skip(1, R::CreditPurchasePaid)]);
    let debt = Debt {
        id: id(201),
        payments_are_expenses: false,
        origin: DebtOrigin::Purchase,
        deleted_at: Some(moment("2026-09-27")),
        ..Debt::new(DebtDirection::IOwe, DebtType::Installment, "Phone")
    };
    let mut all = vec![phone];
    all.extend(payments);
    assert_eq!(MyExpensesRule::total(&all, &HashMap::from([(id(201), debt)])), money(60000));
}

#[test]
fn aPurchaseAReimbursementClosedAPartOfIsNotDeletedFromUnderIt() {
    let dinner = |n: u64, status: ReimbursementStatus| {
        op(
            n,
            vec![
                cat(n * 10, 600, c().groceries),
                spec_part(
                    n * 10 + 1,
                    400,
                    PartSpec {
                        category: Some(c().groceries),
                        reimbursable: true,
                        status: Some(status),
                        debtor: Some(id(50)),
                        ..Default::default()
                    },
                ),
            ],
        )
    };
    let result = deletion(
        &[
            dinner(1, ReimbursementStatus::Returned),
            dinner(2, ReimbursementStatus::Expected),
            dinner(3, ReimbursementStatus::WrittenOff),
        ],
        &[],
        &HashSet::new(),
    );
    assert_eq!(result.changed_ids(), ids(&[id(2), id(3)]));
    assert_eq!(result.skipped, vec![skip(1, R::ClosedByReimbursement)]);
}

#[test]
fn revertingPutsBackOnlyWhatTheChangeTouched() {
    let c = c();
    let mut before = op(
        1,
        vec![
            spec_part(
                11,
                600,
                PartSpec {
                    category: Some(c.groceries),
                    quality: Some(Quality::Neutral),
                    quality_source: Some(QualitySource::Category),
                    ..Default::default()
                },
            ),
            spec_part(
                12,
                400,
                PartSpec { category: Some(c.fuel), reimbursable: true, debtor: Some(id(50)), ..Default::default() },
            ),
        ],
    );
    before.transaction.place_id = Some(id(81));
    let mut now = plan(BulkEdit::Category(c.education), std::slice::from_ref(&before)).changed[0].clone();
    now.parts[1].reimbursement_status = Some(ReimbursementStatus::WrittenOff);
    now.parts[0].amount_rub_e4 = money(612);
    now.transaction.place_id = Some(id(99));
    let reverted = BulkEditRule::revert(&now, &before);
    assert_eq!(reverted.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![Some(c.groceries), Some(c.fuel)]);
    assert_eq!(reverted.parts[0].quality, Some(Quality::Neutral));
    assert_eq!(reverted.parts[0].quality_source, Some(QualitySource::Category));
    assert_eq!(reverted.parts[1].reimbursement_status, Some(ReimbursementStatus::WrittenOff));
    assert_eq!(reverted.parts[0].amount_rub_e4, money(612));
    assert_eq!(reverted.transaction.place_id, Some(id(81)));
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
        PaymentMethod {
            id: id(84),
            name: "Tenge".into(),
            currency: Some(CurrencyCode::new("KZT")),
            ..Default::default()
        },
    ]
}

fn rates() -> DayRates {
    DayRates::new(HashMap::from([
        (CurrencyCode::usd(), vec![DayRate::new(day("2026-03-01"), Decimal::from(90))]),
        (CurrencyCode::new("KZT"), vec![DayRate::new(day("2026-03-01"), Decimal::from(2))]),
    ]))
}

fn dollar_dinner(n: u64, leg: Option<(CurrencyCode, i64)>) -> TransactionEntry {
    let mut dinner = op(n, vec![cat(n * 10, 50, c().groceries)]);
    dinner.transaction.currency = CurrencyCode::usd();
    dinner.transaction.rate = Some(Decimal::from(90));
    dinner.transaction.amount_rub_e4 = money(4500);
    dinner.parts[0].amount_rub_e4 = money(4500);
    dinner.transaction.payment_method_id = Some(id(83));
    dinner.transaction.account_currency = leg.as_ref().map(|l| l.0.clone());
    dinner.transaction.account_amount_e4 = leg.map(|l| money(l.1));
    dinner
}

fn account_plan(edit: BulkEdit, entries: &[TransactionEntry], rates: Option<DayRates>) -> BulkEditPlan {
    BulkEditRule::plan(
        &edit,
        entries,
        &c().tree,
        &ManualQualityHistory::new(&[]),
        &accounts(),
        &rates.unwrap_or_else(self::rates),
        &CalendarContext::utc(),
    )
}

fn first_leg(plan: &BulkEditPlan) -> (Option<CurrencyCode>, Option<AmountE4>) {
    let t = &plan.changed[0].transaction;
    (t.account_currency.clone(), t.account_amount_e4)
}

#[test]
fn anAccountThatDoesNotHoldTheCurrencyIsChargedItsRubles() {
    let moved = account_plan(BulkEdit::PaymentMethod(Some(id(82))), &[dollar_dinner(1, None)], None);
    assert_eq!(moved.changed[0].transaction.payment_method_id, Some(id(82)));
    assert_eq!(first_leg(&moved), (Some(CurrencyCode::rub()), Some(money(4500))));
    assert_eq!(moved.changed[0].transaction.amount_rub_e4, money(4500));
    let back = account_plan(BulkEdit::PaymentMethod(Some(id(83))), &moved.changed, None);
    assert_eq!(first_leg(&back), (None, None));
}

#[test]
fn aChargeGoesThroughRublesAtTheRatesOfItsDay() {
    let moved = account_plan(BulkEdit::PaymentMethod(Some(id(84))), &[dollar_dinner(1, None)], None);
    assert_eq!(first_leg(&moved), (Some(CurrencyCode::new("KZT")), Some(money(2250))));
}

#[test]
fn aChargeAlreadyInTheRightCurrencyIsKept() {
    let moved = account_plan(
        BulkEdit::PaymentMethod(Some(id(82))),
        &[dollar_dinner(1, Some((CurrencyCode::rub(), 4620)))],
        None,
    );
    assert_eq!(moved.changed[0].transaction.account_amount_e4, Some(money(4620)));
}

#[test]
fn withoutTheRateOfTheDayTheOperationIsLeftAsItIs() {
    let moved = account_plan(BulkEdit::PaymentMethod(Some(id(84))), &[dollar_dinner(1, None)], Some(DayRates::empty()));
    assert!(moved.changed.is_empty());
    assert_eq!(moved.skipped, vec![skip(1, R::NoRateForCharge)]);
}

#[test]
fn aRefundMovedToARubleCardIsCreditedAtTheRateOfItsDay() {
    let mut refund = op_with(
        5,
        EntrySpec { kind: TransactionKind::Refund, on: "2026-03-20", ..Default::default() },
        vec![cat(51, 40, c().groceries)],
    );
    refund.transaction.currency = CurrencyCode::usd();
    refund.transaction.rate = Some(Decimal::from(90));
    refund.transaction.amount_rub_e4 = money(3600);
    refund.parts[0].amount_rub_e4 = money(3600);
    refund.parts[0].refund_of_part_id = Some(id(99));
    refund.transaction.payment_method_id = Some(id(83));
    let day_rates = DayRates::new(HashMap::from([(
        CurrencyCode::usd(),
        vec![DayRate::new(day("2026-03-01"), Decimal::from(90)), DayRate::new(day("2026-03-20"), Decimal::from(95))],
    )]));
    let moved = account_plan(BulkEdit::PaymentMethod(Some(id(82))), std::slice::from_ref(&refund), Some(day_rates));
    assert_eq!(first_leg(&moved), (Some(CurrencyCode::rub()), Some(money(3800))));
    assert_eq!(moved.changed[0].transaction.amount_rub_e4, money(3600));
    let no_rate = account_plan(BulkEdit::PaymentMethod(Some(id(82))), &[refund], Some(DayRates::empty()));
    assert_eq!(no_rate.skipped, vec![skip(5, R::NoRateForCharge)]);
}

#[test]
fn aContributionToAGoalIsChargedNothing() {
    let mut contribution = dollar_dinner(1, None);
    contribution.parts[0].category_id = Some(c().goals_trip);
    let moved = account_plan(BulkEdit::PaymentMethod(Some(id(82))), &[contribution], None);
    assert_eq!(moved.changed[0].transaction.payment_method_id, Some(id(82)));
    assert_eq!(moved.changed[0].transaction.account_currency, None);
}

#[test]
fn noAccountMeansTheMainAccount() {
    let moved = account_plan(BulkEdit::PaymentMethod(None), &[dollar_dinner(1, None)], None);
    assert_eq!(moved.changed[0].transaction.payment_method_id, Some(id(82)));
    assert_eq!(moved.changed[0].transaction.account_currency, Some(CurrencyCode::rub()));
}

#[test]
fn revertingPutsTheChargeBackWithTheAccount() {
    let before = dollar_dinner(1, None);
    let moved =
        account_plan(BulkEdit::PaymentMethod(Some(id(82))), std::slice::from_ref(&before), None).changed[0].clone();
    let reverted = BulkEditRule::revert(&moved, &before);
    assert_eq!(reverted.transaction.payment_method_id, Some(id(83)));
    assert_eq!(reverted.transaction.account_currency, None);
    assert_eq!(reverted.transaction.account_amount_e4, None);
}

fn card_accounts() -> Vec<PaymentMethod> {
    let mut all = accounts();
    all.push(PaymentMethod {
        id: id(85),
        name: "Other card".into(),
        currency: Some(CurrencyCode::rub()),
        ..Default::default()
    });
    all
}

fn card_purchase(n: u64) -> TransactionEntry {
    let mut purchase = op(n, vec![cat(n * 10, 1000, c().groceries)]);
    purchase.transaction.payment_method_id = Some(id(82));
    purchase.transaction.card_id = Some(id(700));
    purchase.transaction.cashback = Some(core_kit::Money::new(money(35), CurrencyCode::rub()));
    purchase
}

fn card_plan(edit: BulkEdit, entries: &[TransactionEntry]) -> BulkEditPlan {
    BulkEditRule::plan(
        &edit,
        entries,
        &c().tree,
        &ManualQualityHistory::new(&[]),
        &card_accounts(),
        &rates(),
        &CalendarContext::utc(),
    )
}

#[test]
fn movingToAnotherAccountDropsTheCard() {
    let moved = card_plan(BulkEdit::PaymentMethod(Some(id(85))), &[card_purchase(1)]).changed[0].clone();
    assert_eq!(moved.transaction.payment_method_id, Some(id(85)));
    assert_eq!(moved.transaction.card_id, None);
    assert_eq!(moved.transaction.cashback, Some(core_kit::Money::new(money(35), CurrencyCode::rub())));
}

#[test]
fn sameAccountKeepsTheCard() {
    let purchase = card_purchase(1);
    let outcome = BulkEditRule::apply(
        &BulkEdit::PaymentMethod(Some(id(82))),
        &purchase,
        &c().tree,
        &ManualQualityHistory::new(&[]),
        &card_accounts(),
        &rates(),
        &CalendarContext::utc(),
    );
    assert_eq!(outcome, core_accounting::bulk_edit_rule::BulkEditOutcome::Unchanged);
    assert!(card_plan(BulkEdit::PaymentMethod(Some(id(82))), &[purchase]).changed.is_empty());
}

#[test]
fn movingDropsAnOverrideInTheOldCurrency() {
    let moved = card_plan(BulkEdit::PaymentMethod(Some(id(83))), &[card_purchase(1)]).changed[0].clone();
    assert_eq!(moved.transaction.account_currency, Some(CurrencyCode::usd()));
    assert_eq!(moved.transaction.card_id, None);
    assert_eq!(moved.transaction.cashback, None);
}

#[test]
fn revertBringsBackTheCardAndTheCashback() {
    let before = card_purchase(1);
    let moved = card_plan(BulkEdit::PaymentMethod(Some(id(83))), std::slice::from_ref(&before)).changed[0].clone();
    let reverted = BulkEditRule::revert(&moved, &before);
    assert_eq!(reverted.transaction.payment_method_id, Some(id(82)));
    assert_eq!(reverted.transaction.card_id, Some(id(700)));
    assert_eq!(reverted.transaction.cashback, Some(core_kit::Money::new(money(35), CurrencyCode::rub())));
    assert_eq!(reverted.transaction.account_currency, None);
    assert_eq!(reverted, before);
}

#[test]
fn aPurchaseWithRefundsIsNotDeletedFromUnderThem() {
    let purchase = op(1, vec![cat(11, 600, c().groceries)]);
    let mut refund = op_with(2, of_kind(TransactionKind::Refund), vec![cat(21, 100, c().groceries)]);
    refund.parts[0].refund_of_part_id = Some(purchase.parts[0].id);
    let index = RefundIndex::new(&[purchase.clone(), refund.clone()], &HashMap::new());
    let none = HashSet::new();
    let alone = BulkEditRule::deletion(std::slice::from_ref(&purchase), &index, &none, &none);
    assert_eq!(alone.skipped, vec![skip(1, R::HasRefunds)]);
    let together = BulkEditRule::deletion(&[purchase, refund], &index, &none, &none);
    assert_eq!(together.changed_ids(), ids(&[id(1), id(2)]));
}

#[test]
fn theReasonsAreListedOnceInAFixedOrder() {
    let skips = [skip(1, R::SystemCategory), skip(2, R::OtherKind), skip(3, R::SystemCategory)];
    assert_eq!(BulkEditPlan::reasons(&skips), vec![R::OtherKind, R::SystemCategory]);
}

#[test]
fn aDifferenceKeepsItsAccountAndStaysOutOfTheAppsCategories() {
    let c = c();
    let mut lost = op(1, vec![cat(11, 8_000, c.groceries)]);
    lost.transaction.external_id = Some(
        core_accounting::operation_link::OperationLink::ReconciledBalance { reconciliation: id(6), balance: id(7) }
            .external_id(),
    );
    let other = PaymentMethod {
        id: id(301),
        name: "Cash".into(),
        kind: PaymentMethodKind::Cash,
        currency: Some(CurrencyCode::rub()),
        ..Default::default()
    };
    let moved = BulkEditRule::plan(
        &BulkEdit::PaymentMethod(Some(other.id)),
        &[lost.clone(), groceries(2)],
        &c.tree,
        &ManualQualityHistory::new(&[]),
        &[other],
        &DayRates::empty(),
        &CalendarContext::utc(),
    );
    assert_eq!(moved.changed_ids(), ids(&[id(2)]));
    assert_eq!(moved.skipped, vec![skip(1, R::ReconciliationDifference)]);
    let lost = [lost];
    for target in [c.goals_trip, c.loans] {
        assert_eq!(plan(BulkEdit::Category(target), &lost).skipped, vec![skip(1, R::ReconciliationDifference)]);
    }
    let refiled = plan(BulkEdit::Refile { from: HashSet::from([c.groceries]), to: c.goals }, &lost);
    assert_eq!(refiled.skipped, vec![skip(1, R::ReconciliationDifference)]);
    assert_eq!(plan(BulkEdit::Category(c.education), &lost).changed_ids(), ids(&[id(1)]));
    assert_eq!(plan(BulkEdit::Quality(Quality::Bad), &lost).changed_ids(), ids(&[id(1)]));
    assert_eq!(plan(BulkEdit::Place(Some(id(600))), &lost).changed_ids(), ids(&[id(1)]));
}
