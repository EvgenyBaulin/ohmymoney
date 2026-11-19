//! Port of CoreAccountingTests/PayingForTests.swift: «За кого» — Себе, За другого (вернёт или
//! подарок), Пополам, Поровну на N — laid out as the parts the ledger already understands, and
//! read back from them.
#![allow(non_snake_case)]

use std::collections::HashMap;

use core_accounting::paying_for::{PayingFor, PayingForRules};
use core_accounting::refund_index::RefundIndex;
use core_accounting::row_totals::RowTotals;
use core_kit::kit::zone::Zone;
use core_kit::model::{ForWhom, TransactionDraft, TransactionKind};
use core_kit::{AmountE4, Instant, Uuid};

struct Fixture {
    masha: Uuid,
    petya: Uuid,
    cafe: Uuid,
}

fn fixture() -> Fixture {
    Fixture { masha: Uuid::new_v4(), petya: Uuid::new_v4(), cafe: Uuid::new_v4() }
}

fn whole(n: i64) -> AmountE4 {
    AmountE4::whole(n)
}

fn dinner(f: &Fixture, amount: i64) -> TransactionDraft {
    let mut draft = TransactionDraft {
        kind: TransactionKind::Expense,
        occurred_at: Instant::now(),
        amount: whole(amount),
        note: Some("ужин".into()),
        ..Default::default()
    };
    draft.normalize_single_part();
    draft.parts[0].category_id = Some(f.cafe);
    draft
}

fn totals(draft: &TransactionDraft) -> RowTotals {
    let entry = draft.materialize(Uuid::new_v4(), Instant::now(), &Zone::utc(), &|a| Ok(a)).unwrap();
    RowTotals::from_entries([&entry], &HashMap::new(), &RefundIndex::default())
}

#[test]
fn meIsOnePartOfMine() {
    let f = fixture();
    let laid = PayingForRules::laying(&PayingFor::Me, &dinner(&f, 1_200));
    assert!(laid.parts.len() == 1 && !laid.parts[0].reimbursable);
    assert_eq!(PayingForRules::reading(&laid), Some(PayingFor::Me));
}

#[test]
fn forSomebodyWhoPaysBackIsOwedToMe() {
    let f = fixture();
    let choice = PayingFor::Somebody(f.masha, true);
    let laid = PayingForRules::laying(&choice, &dinner(&f, 1_200));
    assert_eq!(laid.parts.len(), 1);
    assert!(laid.parts[0].reimbursable && laid.parts[0].debtor_person_id == Some(f.masha));
    assert_eq!(PayingForRules::reading(&laid), Some(choice.clone()));
    let outcome = PayingForRules::outcome(&choice, whole(1_200));
    assert!(outcome.mine == AmountE4::ZERO && outcome.owed.first().map(|o| o.1) == Some(whole(1_200)));
}

#[test]
fn aGiftIsForThePersonAndOwesNothing() {
    let f = fixture();
    let choice = PayingFor::Somebody(f.masha, false);
    let laid = PayingForRules::laying(&choice, &dinner(&f, 1_200));
    assert!(!laid.parts[0].reimbursable && laid.parts[0].for_person_id == Some(f.masha));
    assert_eq!(laid.parts[0].for_whom, ForWhom::Other);
    assert_eq!(PayingForRules::reading(&laid), Some(choice.clone()));
    assert_eq!(PayingForRules::outcome(&choice, whole(1)).gift_for, Some(f.masha));
}

#[test]
fn halfIsMyHalfAndTheOtherOwed() {
    let f = fixture();
    let laid = PayingForRules::laying(&PayingFor::Half(f.masha), &dinner(&f, 1_200));
    assert_eq!(laid.parts.iter().map(|p| p.amount).collect::<Vec<_>>(), vec![whole(600), whole(600)]);
    assert!(!laid.parts[0].reimbursable && laid.parts[1].reimbursable);
    assert!(laid.parts[1].debtor_person_id == Some(f.masha) && laid.parts[1].category_id == Some(f.cafe));
    assert_eq!(PayingForRules::reading(&laid), Some(PayingFor::Half(f.masha)));
}

/// A total that does not divide: the shares still add up to it, the extra going to mine.
#[test]
fn evenlyAddsUpToTheLastUnit() {
    let f = fixture();
    let choice = PayingFor::Evenly(vec![f.masha, f.petya]);
    let laid = PayingForRules::laying(&choice, &dinner(&f, 1_000));
    assert_eq!(laid.parts.len(), 3);
    assert_eq!(AmountE4::sum(laid.parts.iter().map(|p| p.amount)), whole(1_000));
    assert!(laid.parts[0].amount >= laid.parts[1].amount);
    assert_eq!(PayingForRules::reading(&laid), Some(choice.clone()));
    assert_eq!(choice.share_count(), 3);
}

/// What each choice puts into «my spending»: only my share; the parts owed stay out until they
/// are written off; a gift is spending «на кого» the person, mine all the same.
#[test]
fn mySpendingIsMyShare() {
    let f = fixture();
    let half = totals(&PayingForRules::laying(&PayingFor::Half(f.masha), &dinner(&f, 1_200)));
    assert!(half.my_expenses == whole(600) && half.for_others == whole(600));
    let owed = totals(&PayingForRules::laying(&PayingFor::Somebody(f.masha, true), &dinner(&f, 1_200)));
    assert!(owed.my_expenses == AmountE4::ZERO && owed.for_others == whole(1_200));
    let gift = totals(&PayingForRules::laying(&PayingFor::Somebody(f.masha, false), &dinner(&f, 1_200)));
    assert!(gift.my_expenses == whole(1_200) && gift.for_others == AmountE4::ZERO);
    let me = totals(&PayingForRules::laying(&PayingFor::Me, &dinner(&f, 1_200)));
    assert_eq!(me.my_expenses, whole(1_200));
}

/// Back to «Себе» from a half: one part of the whole amount again.
#[test]
fn choosingAgainLaysTheWholeAnew() {
    let f = fixture();
    let half = PayingForRules::laying(&PayingFor::Half(f.masha), &dinner(&f, 1_200));
    let back = PayingForRules::laying(&PayingFor::Me, &half);
    assert!(back.parts.len() == 1 && back.parts[0].amount == whole(1_200));
    assert!(!back.parts[0].reimbursable && back.parts[0].debtor_person_id.is_none());
}

#[test]
fn onlyAnExpenseIsPaidForSomebody() {
    let f = fixture();
    let mut income = dinner(&f, 1_200);
    income.kind = TransactionKind::Income;
    assert_eq!(PayingForRules::laying(&PayingFor::Half(f.masha), &income), income);
}

/// Parts split by hand in another way are not one of the four.
#[test]
fn unequalPartsAreNotReadAsAChoice() {
    let f = fixture();
    let mut laid = PayingForRules::laying(&PayingFor::Half(f.masha), &dinner(&f, 1_200));
    laid.parts[0].amount = whole(700);
    laid.parts[1].amount = whole(500);
    assert_eq!(PayingForRules::reading(&laid), None);
}
