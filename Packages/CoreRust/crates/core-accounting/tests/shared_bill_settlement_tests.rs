//! Port of CoreAccountingTests/SharedBillSettlementTests.swift: «Кто кому сколько» for a trip or
//! an event: bills paid by one of the people and shared by some. Synthetic people only.
#![allow(non_snake_case)]

use std::collections::HashSet;

use core_accounting::paying_for::{PayingFor, PayingForRules};
use core_accounting::shared_bill_settlement::{SettlementParty, SettlementTransfer, SharedBill, SharedBillSettlement};
use core_kit::{AmountE4, Uuid};

fn anya() -> Uuid {
    Uuid::parse("00000000-0000-0000-0000-00000000000A").unwrap()
}
fn boris() -> Uuid {
    Uuid::parse("00000000-0000-0000-0000-00000000000B").unwrap()
}
fn money(whole: i64) -> AmountE4 {
    AmountE4::whole(whole)
}
fn person(id: Uuid) -> SettlementParty {
    SettlementParty::Person(id)
}
fn bill(paid_by: SettlementParty, total: AmountE4, shared_by: Vec<SettlementParty>) -> SharedBill {
    SharedBill { paid_by, total, shared_by }
}

#[test]
fn dinnerOfThreePaidByMeLeavesTwoDebtsToMe() {
    let me = SettlementParty::Me;
    let result = SharedBillSettlement::settle(&[bill(me, money(6000), vec![me, person(anya()), person(boris())])]);
    assert_eq!(result.balance(me), money(4000));
    assert_eq!(result.balance(person(anya())), money(-2000));
    assert_eq!(result.balance(person(boris())), money(-2000));
    assert_eq!(
        result.transfers.iter().copied().collect::<HashSet<_>>(),
        HashSet::from([
            SettlementTransfer { from: person(anya()), to: me, amount: money(2000) },
            SettlementTransfer { from: person(boris()), to: me, amount: money(2000) },
        ])
    );
}

#[test]
fn sharesAddUpToTheBillToTheLastUnit() {
    // 1 of 3 cannot split evenly: 0.3333 + 0.3333 + 0.3334 — every unit is somebody's.
    let me = SettlementParty::Me;
    let result = SharedBillSettlement::settle(&[bill(
        person(anya()),
        AmountE4::new(10_000),
        vec![me, person(anya()), person(boris())],
    )]);
    let sum = AmountE4::sum(result.balances.values().copied());
    assert_eq!(sum, AmountE4::ZERO);
    let owed = AmountE4::sum(result.transfers.iter().map(|t| t.amount));
    let negative = AmountE4::sum(result.balances.values().copied().filter(|b| *b < AmountE4::ZERO));
    assert_eq!(owed, -negative);
}

#[test]
fn debtsThatCrossCancelOut() {
    // I paid 3000 for me and Anya; Anya paid 1000 for me and her: she owes me 1000 net.
    let me = SettlementParty::Me;
    let result = SharedBillSettlement::settle(&[
        bill(me, money(3000), vec![me, person(anya())]),
        bill(person(anya()), money(1000), vec![me, person(anya())]),
    ]);
    assert_eq!(result.transfers, vec![SettlementTransfer { from: person(anya()), to: me, amount: money(1000) }]);
}

#[test]
fn transfersAreFewerThanPeopleAndSettleEverybody() {
    let me = SettlementParty::Me;
    let result = SharedBillSettlement::settle(&[
        bill(me, money(9000), vec![me, person(anya()), person(boris())]),
        bill(person(anya()), money(3000), vec![person(boris()), me]),
    ]);
    let mut balances = result.balances.clone();
    for transfer in &result.transfers {
        *balances.entry(transfer.from).or_default() += transfer.amount;
        let to = balances.get(&transfer.to).copied().unwrap_or_default();
        balances.insert(transfer.to, to - transfer.amount);
    }
    assert!(balances.values().all(|b| *b == AmountE4::ZERO));
    assert!(result.transfers.len() <= 2);
}

#[test]
fn aBillOnlyItsPayerSharesOwesNothing() {
    let me = SettlementParty::Me;
    let result = SharedBillSettlement::settle(&[bill(me, money(500), vec![me])]);
    assert!(result.transfers.is_empty());
    assert_eq!(result.balance(me), AmountE4::ZERO);
}

#[test]
fn aBillOfNobodyOrZeroIsLeftOut() {
    let me = SettlementParty::Me;
    let result = SharedBillSettlement::settle(&[
        bill(me, money(500), vec![]),
        bill(me, AmountE4::ZERO, vec![me, person(anya())]),
    ]);
    assert!(result.transfers.is_empty());
}

#[test]
fn theSameBillsGiveTheSameTransfersInTheSameOrder() {
    let me = SettlementParty::Me;
    let bills = vec![
        bill(me, money(7000), vec![me, person(anya()), person(boris())]),
        bill(person(boris()), money(1000), vec![me, person(anya())]),
    ];
    assert_eq!(SharedBillSettlement::settle(&bills), SharedBillSettlement::settle(&bills));
}

#[test]
fn theDinnerOfTheLedgerIsTheSameBillAsTheEntryLineMakes() {
    // «Поровну» of the entry panel gives my share and one equal share owed by each; this is the
    // same arithmetic.
    let me = SettlementParty::Me;
    let total = AmountE4::new(60_001);
    let outcome = PayingForRules::outcome(&PayingFor::Evenly(vec![anya(), boris()]), total);
    let result = SharedBillSettlement::settle(&[bill(me, total, vec![me, person(anya()), person(boris())])]);
    for (who, amount) in &outcome.owed {
        assert_eq!(result.balance(person(*who)), -*amount);
    }
    assert_eq!(result.balance(me), total - outcome.mine);
}
