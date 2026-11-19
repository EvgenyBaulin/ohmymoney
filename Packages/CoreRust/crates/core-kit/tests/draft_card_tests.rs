//! Port of DraftCardTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{TransactionDraft, TransactionEntry};
use core_kit::{AmountE4, CoreError, CurrencyCode, Instant, Money, Uuid, Zone};

const AT: Instant = Instant::from_seconds(1_790_000_000);

fn same(amount: AmountE4) -> Result<AmountE4, CoreError> {
    Ok(amount)
}

fn cashback() -> Money {
    Money::new(AmountE4::whole(45), CurrencyCode::rub())
}

fn carrying(card: Uuid, account: Uuid) -> TransactionEntry {
    let mut draft = TransactionDraft {
        occurred_at: AT,
        amount: AmountE4::whole(350),
        payment_method_id: Some(account),
        card_id: Some(card),
        cashback: Some(cashback()),
        ..Default::default()
    };
    draft.normalize_single_part();
    draft.materialize(Uuid::new_v4(), AT, &Zone::moscow(), &same).unwrap()
}

#[test]
fn aNewDraftCarriesThem() {
    let (card, account) = (Uuid::new_v4(), Uuid::new_v4());
    let entry = carrying(card, account);
    assert_eq!(entry.transaction.card_id, Some(card));
    assert_eq!(entry.transaction.cashback, Some(cashback()));
    assert_eq!(entry.transaction.payment_method_id, Some(account));
}

#[test]
fn aDraftWithoutThemMakesAnOperationWithoutThem() {
    let mut draft = TransactionDraft { occurred_at: AT, amount: AmountE4::whole(350), ..Default::default() };
    draft.normalize_single_part();
    let entry = draft.materialize(Uuid::new_v4(), AT, &Zone::moscow(), &same).unwrap();
    assert_eq!(entry.transaction.card_id, None);
    assert_eq!(entry.transaction.cashback, None);
}

#[test]
fn anEditKeepsTheCardAndTheCashback() {
    let card = Uuid::new_v4();
    let saved = carrying(card, Uuid::new_v4());
    let mut reopened = TransactionDraft::from_entry(&saved);
    assert_eq!(reopened.card_id, Some(card));
    assert_eq!(reopened.cashback, Some(cashback()));
    reopened.note = Some("coffee".into());
    let edited = reopened.materialize_updating(&saved, AT.adding_seconds(60), &Zone::moscow(), &same).unwrap();
    assert_eq!(edited.transaction.card_id, Some(card));
    assert_eq!(edited.transaction.cashback, Some(cashback()));
    assert_eq!(edited.transaction.note.as_deref(), Some("coffee"));
}

#[test]
fn anEditThatClearsThemClearsThem() {
    let saved = carrying(Uuid::new_v4(), Uuid::new_v4());
    let mut reopened = TransactionDraft::from_entry(&saved);
    reopened.card_id = None;
    reopened.cashback = None;
    let edited = reopened.materialize_updating(&saved, AT.adding_seconds(60), &Zone::moscow(), &same).unwrap();
    assert_eq!(edited.transaction.card_id, None);
    assert_eq!(edited.transaction.cashback, None);
}
