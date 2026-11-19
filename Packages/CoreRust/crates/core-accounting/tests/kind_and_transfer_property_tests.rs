//! Port of CoreAccountingTests/KindAndTransferPropertyTests.swift: the table of fields per kind,
//! transfers and the order of the accounts, on random data.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeSet, HashMap, HashSet};

use common::dice::MoneyDice;
use common::*;
use core_accounting::accounts::account_rules::AccountRules;
use core_accounting::collation::compare_case_insensitive;
use core_accounting::kind_fields::{KindFields, OperationField};
use core_accounting::operation_link::OperationLink;
use core_accounting::transfer_rules::{TransferIssue, TransferRules, TransferSide};
use core_kit::kit::zone::Zone;
use core_kit::model::{
    AccountGroup, ForWhom, PartDraft, PaymentMethod, Quality, QualitySource, ReimbursementStatus, TransactionDraft,
    TransactionKind, Transfer,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, MonthKey, Uuid};

// MARK: fields of each kind

#[test]
fn aGoalNamedOnIncomeDoesNotTakeItsChargeAway() {
    let categories = StartingCategories::new();
    let draft = TransactionDraft {
        kind: TransactionKind::Income,
        occurred_at: moment("2026-03-02"),
        currency: CurrencyCode::usd(),
        amount: money(5000),
        rate: Some(Decimal::from(90)),
        payment_method_id: Some(id(1)),
        account_currency: Some(CurrencyCode::rub()),
        account_amount: Some(money(450_000)),
        parts: vec![PartDraft {
            category_id: Some(categories.salary),
            amount: money(5000),
            goal_id: Some(id(600)),
            ..Default::default()
        }],
        ..Default::default()
    };
    let words = HashMap::from([(OperationField::Goal, vec!["цель".to_string(), "отпуск".to_string()])]);
    let (stripped, to_note) = KindFields::stripped(&draft, &words, &categories.tree);
    assert_eq!(stripped.parts.iter().map(|p| p.goal_id).collect::<Vec<_>>(), vec![None]);
    assert_eq!(to_note, vec!["цель".to_string(), "отпуск".to_string()]);
    assert_eq!(stripped.account_currency, Some(CurrencyCode::rub()));
    assert_eq!(stripped.account_amount, Some(money(450_000)));
}

#[test]
fn aSplitMoneyBackLosesNoWordOfItsSecondPart() {
    let categories = StartingCategories::new();
    let draft = TransactionDraft {
        kind: TransactionKind::Reimbursement,
        occurred_at: moment("2026-03-02"),
        amount: money(500),
        payment_method_id: Some(id(1)),
        parts: vec![
            PartDraft { amount: money(300), for_person_id: Some(id(300)), ..Default::default() },
            PartDraft {
                amount: money(200),
                for_person_id: Some(id(300)),
                event_id: Some(id(400)),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let words = HashMap::from([(OperationField::Event, vec!["на".to_string(), "свадьбу".to_string()])]);
    let (stripped, to_note) = KindFields::stripped(&draft, &words, &categories.tree);
    assert_eq!(stripped.parts.len(), 1);
    assert_eq!(stripped.parts[0].amount, money(500));
    assert_eq!(stripped.parts[0].event_id, None);
    assert_eq!(stripped.parts[0].for_person_id, Some(id(300)));
    assert_eq!(to_note, vec!["на".to_string(), "свадьбу".to_string()]);
}

/// A draft of `kind` with every field set, whatever the kind allows.
fn crowded(kind: TransactionKind, dice: &mut MoneyDice, categories: &StartingCategories) -> TransactionDraft {
    let count = dice.int(1, 3);
    let mut parts = Vec::new();
    for index in 0..count as u64 {
        let category = dice.pick(&[categories.groceries, categories.salary, categories.goals_trip, categories.goals]);
        let quality = dice.pick(Quality::ALL);
        let amount = dice.amount(900);
        let for_whom = dice.pick(&[ForWhom::Partner, ForWhom::Friends, ForWhom::Other]);
        let goal = if dice.chance(50) { Some(id(600)) } else { None };
        parts.push(PartDraft {
            id: id(10 + index),
            category_id: Some(category),
            quality: Some(quality),
            quality_source: Some(QualitySource::Manual),
            amount,
            for_whom,
            for_person_id: Some(id(300)),
            reimbursable: true,
            debtor_person_id: Some(id(301)),
            reimbursement_status: Some(ReimbursementStatus::Expected),
            event_id: Some(id(400)),
            goal_id: goal,
            refund_of_part_id: Some(id(700 + index)),
            ..Default::default()
        });
    }
    let account_amount = dice.amount(90_000);
    TransactionDraft {
        kind,
        occurred_at: moment("2026-03-02"),
        currency: CurrencyCode::usd(),
        amount: AmountE4::sum(parts.iter().map(|p| p.amount)),
        rate: Some(Decimal::from(90)),
        place_id: Some(id(500)),
        payment_method_id: Some(id(1)),
        account_currency: Some(CurrencyCode::rub()),
        account_amount: Some(account_amount),
        period_month: Some(MonthKey { year: 2026, month: 3 }),
        debt_id: Some(id(200)),
        credit_debt_id: Some(id(201)),
        parts,
        ..Default::default()
    }
}

/// What each field of the draft holds, by the field.
fn present(draft: &TransactionDraft) -> BTreeSet<OperationField> {
    use OperationField as F;
    let mut fields = BTreeSet::from([F::Account, F::Note]);
    if draft.account_currency.is_some() || draft.account_amount.is_some() {
        fields.insert(F::AccountCharge);
    }
    if draft.place_id.is_some() {
        fields.insert(F::Place);
    }
    if draft.credit_debt_id.is_some() {
        fields.insert(F::Credit);
    }
    if draft.debt_id.is_some() {
        fields.insert(F::Debt);
    }
    if draft.period_month.is_some() {
        fields.insert(F::PeriodMonth);
    }
    if draft.parts.len() > 1 {
        fields.insert(F::Split);
    }
    for part in &draft.parts {
        if part.event_id.is_some() {
            fields.insert(F::Event);
        }
        if part.for_whom != ForWhom::Me {
            fields.insert(F::ForWhom);
        }
        if part.for_person_id.is_some() {
            fields.insert(if draft.kind == TransactionKind::Reimbursement { F::FromPerson } else { F::ForPerson });
        }
        if part.reimbursable {
            fields.insert(F::Reimbursable);
        }
        if part.debtor_person_id.is_some() {
            fields.insert(F::Debtor);
        }
        if part.goal_id.is_some() {
            fields.insert(F::Goal);
        }
        if part.category_id.is_some() {
            fields.insert(F::Category);
        }
        if part.quality.is_some() {
            fields.insert(F::Quality);
        }
        if part.refund_of_part_id.is_some() {
            fields.insert(F::RefundOf);
        }
    }
    fields
}

#[test]
fn strippingLeavesExactlyWhatTheKindHas() {
    let categories = StartingCategories::new();
    for seed in 1..=40u64 {
        let mut dice = MoneyDice::new(seed);
        for kind in TransactionKind::ALL.iter().copied() {
            let draft = crowded(kind, &mut dice, &categories);
            let mut words: HashMap<OperationField, Vec<String>> = HashMap::new();
            for field in OperationField::ALL {
                words.insert(*field, vec![format!("w-{}", field.raw_value())]);
            }
            let (stripped, to_note) = KindFields::stripped(&draft, &words, &categories.tree);
            // Only a kind that has goals can be all goals: every part names a goal or is filed
            // under Goals.
            let goal_only = (kind == TransactionKind::Expense || kind == TransactionKind::Refund)
                && draft.parts.iter().all(|p| {
                    p.goal_id.is_some()
                        || p.category_id == Some(categories.goals)
                        || p.category_id == Some(categories.goals_trip)
                });
            // Money back keeps its person, as the person it came from, and its «на кого».
            let kept: BTreeSet<OperationField> = if kind == TransactionKind::Reimbursement {
                BTreeSet::from([OperationField::FromPerson, OperationField::ForWhom])
            } else {
                BTreeSet::new()
            };
            let allowed: BTreeSet<OperationField> =
                KindFields::fields_goal_only(kind, goal_only).union(&kept).copied().collect();
            let left = present(&stripped);
            assert!(left.is_subset(&allowed), "seed {seed}, {kind:?}: {:?}", left.difference(&allowed));
            let before = present(&draft);
            let removed: BTreeSet<OperationField> = before.difference(&allowed).copied().collect();
            assert!(before.intersection(&allowed).all(|f| left.contains(f)), "seed {seed}, {kind:?}");
            assert_eq!(stripped.amount, draft.amount, "seed {seed}, {kind:?}");
            assert_eq!(AmountE4::sum(stripped.parts.iter().map(|p| p.amount)), draft.amount, "seed {seed}, {kind:?}");
            let expected: Vec<String> = OperationField::ALL
                .iter()
                .filter(|f| removed.contains(f))
                .map(|f| format!("w-{}", f.raw_value()))
                .collect();
            assert_eq!(to_note, expected, "seed {seed}, {kind:?}");
            let (again, again_note) = KindFields::stripped(&stripped, &words, &categories.tree);
            assert!(again == stripped && again_note.is_empty(), "seed {seed}, {kind:?}");
        }
    }
}

#[test]
fn maskingHidesOnlyFromIncome() {
    let categories = StartingCategories::new();
    for seed in 1..=40u64 {
        let mut dice = MoneyDice::new(seed);
        for kind in TransactionKind::ALL.iter().copied() {
            let entry = crowded(kind, &mut dice, &categories)
                .materialize(id(1), moment("2026-03-02"), &Zone::utc(), &|a| Ok(a))
                .unwrap();
            let masked = KindFields::masked(&entry).into_owned();
            assert_eq!(*KindFields::masked(&masked), masked, "seed {seed}, {kind:?}");
            if kind != TransactionKind::Income {
                assert_eq!(masked, entry, "seed {seed}, {kind:?}");
                continue;
            }
            assert!(masked.transaction.place_id.is_none() && masked.transaction.credit_debt_id.is_none());
            assert_eq!(masked.transaction.amount_e4, entry.transaction.amount_e4);
            assert_eq!(masked.transaction.payment_method_id, entry.transaction.payment_method_id);
            assert_eq!(masked.transaction.debt_id, entry.transaction.debt_id);
            for (part, was) in masked.parts.iter().zip(entry.parts.iter()) {
                assert!(part.event_id.is_none() && part.for_whom == ForWhom::Me && part.for_person_id.is_none());
                assert!(!part.reimbursable && part.reimbursement_status.is_none() && part.debtor_person_id.is_none());
                assert!(part.amount_e4 == was.amount_e4 && part.category_id == was.category_id);
            }
        }
    }
}

// MARK: transfers

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

fn transfer_accounts() -> Vec<PaymentMethod> {
    vec![
        PaymentMethod {
            id: id(1),
            name: "Card".into(),
            currency: Some(CurrencyCode::rub()),
            is_default: true,
            ..Default::default()
        },
        PaymentMethod {
            id: id(2),
            name: "Freedom".into(),
            currency: Some(kzt()),
            other_currencies: vec![CurrencyCode::rub(), CurrencyCode::usd()],
            ..Default::default()
        },
        PaymentMethod {
            id: id(3),
            name: "Old".into(),
            currency: Some(CurrencyCode::rub()),
            archived: true,
            ..Default::default()
        },
    ]
}

#[test]
fn theFirstThingWrongIsSaid() {
    let accounts = transfer_accounts();
    for seed in 1..=200u64 {
        let mut dice = MoneyDice::new(seed);
        let ids = [id(1), id(2), id(3), id(4)];
        let currencies = [CurrencyCode::rub(), CurrencyCode::usd(), kzt()];
        let sent = if dice.chance(10) { AmountE4::ZERO } else { dice.amount(1000) };
        let from_account = dice.pick(&ids);
        let from_currency = dice.pick(&currencies);
        let to_account = dice.pick(&ids);
        let to_currency = dice.pick(&currencies);
        let received = if dice.chance(50) {
            sent
        } else if dice.chance(10) {
            AmountE4::ZERO
        } else {
            dice.amount(1000)
        };
        let transfer = Transfer {
            id: id(70),
            occurred_at: moment("2026-03-02"),
            from_account_id: from_account,
            from_currency,
            from_amount_e4: sent,
            to_account_id: to_account,
            to_currency,
            to_amount_e4: received,
            ..Default::default()
        };
        let by_id: HashMap<Uuid, &PaymentMethod> = accounts.iter().map(|a| (a.id, a)).collect();
        let expected = if transfer.from_amount_e4.raw <= 0 || transfer.to_amount_e4.raw <= 0 {
            Some(TransferIssue::NotPositive)
        } else if transfer.from() == transfer.to() {
            Some(TransferIssue::SameKey)
        } else if let (Some(from), Some(to)) =
            (by_id.get(&transfer.from_account_id), by_id.get(&transfer.to_account_id))
            && !from.archived
            && !to.archived
        {
            if !from.holds(&transfer.from_currency) {
                Some(TransferIssue::CurrencyNotHeld(TransferSide::From))
            } else if !to.holds(&transfer.to_currency) {
                Some(TransferIssue::CurrencyNotHeld(TransferSide::To))
            } else if transfer.from_currency == transfer.to_currency && transfer.from_amount_e4 != transfer.to_amount_e4
            {
                Some(TransferIssue::AmountsDiffer)
            } else {
                None
            }
        } else {
            Some(TransferIssue::ArchivedAccount)
        };
        assert_eq!(TransferRules::validate(&transfer, &accounts, &HashSet::new()), expected, "seed {seed}");
    }
}

#[test]
fn theFeeLeavesWithTheMoney() {
    for seed in 1..=40u64 {
        let mut dice = MoneyDice::new(seed);
        let categories = StartingCategories::new();
        let transfer_id = id(dice.int(70, 90) as u64);
        let seconds = dice.below(86_400);
        let sent = dice.amount(900);
        let received = dice.amount(90_000);
        let transfer = Transfer {
            id: transfer_id,
            occurred_at: moment("2026-03-02").adding_seconds(seconds),
            from_account_id: id(2),
            from_currency: CurrencyCode::usd(),
            from_amount_e4: sent,
            to_account_id: id(1),
            to_currency: CurrencyCode::rub(),
            to_amount_e4: received,
            ..Default::default()
        };
        let fee = dice.amount(30);
        let draft = TransferRules::fee_draft(&transfer, fee, categories.fees, &categories.tree);
        assert!(draft.kind == TransactionKind::Expense && draft.amount == fee && draft.currency == CurrencyCode::usd());
        assert!(draft.payment_method_id == Some(id(2)) && draft.occurred_at == transfer.occurred_at);
        assert_eq!(draft.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![Some(categories.fees)]);
        assert_eq!(draft.parts.iter().map(|p| p.quality).collect::<Vec<_>>(), vec![Some(Quality::Bad)]);
        let key = TransferRules::fee_key(transfer.id);
        let link = OperationLink::from_external_id(Some(&key));
        assert_eq!(link, Some(OperationLink::TransferFee(transfer.id)));
        assert_eq!(link.map(|l| l.is_bookkeeping()), Some(false));
    }
}

// MARK: the order of the accounts

const NAMES: [&str; 12] =
    ["Сбер", "сбер плюс", "Т-Банк", "Альфа", "ВТБ", "Kaspi", "halyk", "Freedom", "Ёлка", "Наличные", "альфа", "Озон"];

fn random_accounts(dice: &mut MoneyDice) -> (Vec<PaymentMethod>, Vec<AccountGroup>) {
    let groups = vec![
        AccountGroup { id: id(90), name: "Россия".into(), sort: dice.int(0, 2), ..Default::default() },
        AccountGroup {
            id: id(91),
            name: "Казахстан".into(),
            in_summary: false,
            sort: dice.int(0, 2),
            ..Default::default()
        },
        AccountGroup { id: id(92), name: "Архив".into(), archived: true, ..Default::default() },
    ];
    let count = dice.int(1, 9);
    let main_index = dice.below(count);
    let mut accounts = Vec::new();
    for index in 0..count {
        let name = dice.pick(&NAMES);
        let is_default = index == main_index;
        let archived = index != main_index && dice.chance(15);
        let group = if dice.chance(60) { Some(dice.pick(&[id(90), id(91), id(92), id(93)])) } else { None };
        let sort = if dice.chance(30) { dice.int(0, 4) } else { 0 };
        accounts.push(PaymentMethod {
            id: id(index as u64 + 1),
            name: name.to_string(),
            is_default,
            archived,
            group_id: group,
            sort,
            ..Default::default()
        });
    }
    // The main account never sits in a group left out of the summary.
    for account in accounts.iter_mut() {
        if account.is_default && account.group_id == Some(id(91)) {
            account.group_id = None;
        }
    }
    (accounts, groups)
}

#[test]
fn theMainAccountLeadsAndTheRestFollowTheirPlaceAndName() {
    for seed in 1..=100u64 {
        let mut dice = MoneyDice::new(seed);
        let (accounts, _) = random_accounts(&mut dice);
        let ordered = AccountRules::ordered(&accounts, false);
        let live: Vec<&PaymentMethod> = accounts.iter().filter(|a| !a.archived).collect();
        assert_eq!(
            ordered.iter().map(|a| a.id).collect::<HashSet<_>>(),
            live.iter().map(|a| a.id).collect::<HashSet<_>>()
        );
        assert_eq!(ordered.len(), live.len());
        assert!(ordered.first().is_some_and(|a| a.is_default), "seed {seed}");
        assert_eq!(AccountRules::ordered(&dice.shuffled(&accounts), false), ordered, "seed {seed}");
        for pair in ordered.windows(2).skip(1) {
            let (left, right) = (&pair[0], &pair[1]);
            assert!(left.sort <= right.sort, "seed {seed}");
            if left.sort == right.sort {
                assert_ne!(
                    compare_case_insensitive(&left.name, &right.name),
                    std::cmp::Ordering::Greater,
                    "seed {seed}"
                );
            }
        }
        let flat = AccountRules::ordered(&AccountRules::alphabetized(&accounts), false);
        assert!(flat.iter().skip(1).all(|a| a.sort == 0));
    }
}

#[test]
fn theSidebarListsEveryLiveAccountOnce() {
    for seed in 1..=100u64 {
        let mut dice = MoneyDice::new(seed);
        let (accounts, groups) = random_accounts(&mut dice);
        let sections = AccountRules::sidebar_sections(&accounts, &groups);
        let listed: Vec<&PaymentMethod> = sections.iter().flat_map(|s| s.accounts.iter()).collect();
        assert_eq!(listed.len(), listed.iter().map(|a| a.id).collect::<HashSet<_>>().len(), "seed {seed}");
        assert_eq!(
            listed.iter().map(|a| a.id).collect::<HashSet<_>>(),
            accounts.iter().filter(|a| !a.archived).map(|a| a.id).collect::<HashSet<_>>(),
            "seed {seed}"
        );
        assert!(listed.first().is_some_and(|a| a.is_default), "seed {seed}");
        let in_summary: Vec<bool> =
            sections.iter().map(|s| s.group.as_ref().map(|g| g.in_summary).unwrap_or(true)).collect();
        let mut sorted = in_summary.clone();
        sorted.sort_by(|l, r| r.cmp(l));
        assert_eq!(in_summary, sorted, "seed {seed}: left out last");
        for section in &sections {
            assert!(section.group.as_ref().is_none_or(|g| !g.archived), "seed {seed}");
            assert!(!section.accounts.is_empty() || section.group.is_some(), "seed {seed}");
            for account in &section.accounts {
                let live = groups.iter().find(|g| Some(g.id) == account.group_id && !g.archived);
                assert_eq!(section.group.as_ref().map(|g| g.id), live.map(|g| g.id), "seed {seed}");
            }
        }
    }
}
