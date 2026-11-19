//! Port of CoreAccountingTests/ArchivedLegsTests.swift: the legs a settling of an archived account
//! writes.
#![allow(non_snake_case)]

use core_accounting::accounts::archived_money::{ArchivedLeftover, ArchivedMoney, SettlingWhen};
use core_kit::model::{BalanceKey, Transfer};
use core_kit::{AmountE4, CurrencyCode, Instant, Uuid};

struct Fixture {
    cash: Uuid,
    sber: Uuid,
    now: Instant,
    later: Instant,
}

fn fixture() -> Fixture {
    let now = Instant::from_seconds(1_790_000_000);
    Fixture { cash: Uuid::new_v4(), sber: Uuid::new_v4(), now, later: now.adding_seconds(2 * 86_400) }
}

fn transfer(amount: i64, from: Uuid, to: Uuid, when: Instant) -> Transfer {
    Transfer {
        occurred_at: when,
        from_account_id: from,
        from_currency: CurrencyCode::rub(),
        from_amount_e4: AmountE4::whole(amount),
        to_account_id: to,
        to_currency: CurrencyCode::rub(),
        to_amount_e4: AmountE4::whole(amount),
        ..Default::default()
    }
}

#[test]
fn moneyNowAndMoneyAheadAreTwoLegs() {
    let f = fixture();
    let legs = ArchivedMoney::legs(
        &[transfer(12_000, f.cash, f.sber, f.now), transfer(30_000, f.sber, f.cash, f.later)],
        f.cash,
        f.now,
    );
    assert_eq!(legs.len(), 2);
    assert_eq!(legs[0].when, SettlingWhen::Now);
    assert_eq!(legs[0].amount, AmountE4::whole(12_000));
    assert!(legs[0].from == f.cash && legs[0].to == f.sber);
    assert!(!legs[0].returns_to_archived);
    assert_eq!(legs[1].when, SettlingWhen::Later);
    assert_eq!(legs[1].at, f.later);
    assert_eq!(legs[1].amount, AmountE4::whole(30_000));
    assert!(legs[1].from == f.sber && legs[1].to == f.cash);
    assert!(legs[1].returns_to_archived);
    assert!(legs.iter().all(|l| l.currency == CurrencyCode::rub()));
}

#[test]
fn oneTransferDatedNowIsOneLegNow() {
    let f = fixture();
    let legs = ArchivedMoney::legs(&[transfer(1_000, f.cash, f.sber, f.now)], f.cash, f.now);
    assert_eq!(legs.iter().map(|l| l.when).collect::<Vec<_>>(), vec![SettlingWhen::Now]);
    assert_eq!(legs.iter().map(|l| l.returns_to_archived).collect::<Vec<_>>(), vec![false]);
}

#[test]
fn oneTransferDatedAheadIsOneLegLater() {
    let f = fixture();
    let legs = ArchivedMoney::legs(&[transfer(30_000, f.sber, f.cash, f.later)], f.cash, f.now);
    assert_eq!(legs.iter().map(|l| l.when).collect::<Vec<_>>(), vec![SettlingWhen::Later]);
    assert_eq!(legs.iter().map(|l| l.returns_to_archived).collect::<Vec<_>>(), vec![true]);
}

#[test]
fn moneyAheadThatLeavesTheArchivedAccountDoesNotReturnToIt() {
    let f = fixture();
    let legs = ArchivedMoney::legs(
        &[transfer(12_000, f.cash, f.sber, f.now), transfer(5_000, f.cash, f.sber, f.later)],
        f.cash,
        f.now,
    );
    assert_eq!(legs.iter().map(|l| l.when).collect::<Vec<_>>(), vec![SettlingWhen::Now, SettlingWhen::Later]);
    assert_eq!(legs.iter().map(|l| l.returns_to_archived).collect::<Vec<_>>(), vec![false, false]);
}

#[test]
fn aTransferDatedInThePastIsAnEarlierLeg() {
    let f = fixture();
    let before = f.now.adding_seconds(-3 * 86_400);
    let legs = ArchivedMoney::legs(&[transfer(1_000, f.cash, f.sber, before)], f.cash, f.now);
    assert_eq!(legs.iter().map(|l| l.when).collect::<Vec<_>>(), vec![SettlingWhen::Earlier]);
    assert_eq!(legs.iter().map(|l| l.at).collect::<Vec<_>>(), vec![before]);
    assert_eq!(legs.iter().map(|l| l.returns_to_archived).collect::<Vec<_>>(), vec![false]);
}

#[test]
fn noTransferIsNoLeg() {
    let f = fixture();
    assert!(ArchivedMoney::legs(&[], f.cash, f.now).is_empty());
}

#[test]
fn theLegsFollowSettlingTransfers() {
    let f = fixture();
    let leftover = ArchivedLeftover {
        held_now: Some(AmountE4::whole(12_000)),
        ..ArchivedLeftover::new(BalanceKey::new(f.cash, CurrencyCode::rub()), AmountE4::whole(-18_000), f.later)
    };
    let transfers = ArchivedMoney::settling_transfers(&leftover, f.sber, None, f.now, None, &mut Uuid::new_v4);
    let legs = ArchivedMoney::legs(&transfers, f.cash, f.now);
    assert_eq!(legs.len(), 2);
    assert_eq!(
        legs.iter().map(|l| l.amount).collect::<Vec<_>>(),
        vec![AmountE4::whole(12_000), AmountE4::whole(30_000)]
    );
    assert_eq!(legs.iter().map(|l| l.returns_to_archived).collect::<Vec<_>>(), vec![false, true]);
    assert_eq!(legs.iter().map(|l| l.at).collect::<Vec<_>>(), vec![f.now, f.later]);
}
