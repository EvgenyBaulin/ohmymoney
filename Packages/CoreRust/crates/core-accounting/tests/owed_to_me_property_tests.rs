//! Port of CoreAccountingTests/OwedToMePropertyTests.swift: «Мне должны» and «Списать остаток» on
//! random books: purchases with parts paid for other people in every status, money back live and
//! deleted, links to money back the caller did not pass — against a plain model.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::dice::MoneyDice;
use common::*;
use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::money_back::MoneyBack;
use core_accounting::my_expenses_rule::MyExpensesRule;
use core_accounting::operation_link::OperationLink;
use core_accounting::quality_resolver::ManualQualityHistory;
use core_kit::kit::zone::Zone;
use core_kit::model::{
    ForWhom, ReimbursementLink, ReimbursementStatus, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant, Uuid};

#[derive(Default)]
struct Book {
    entries: Vec<TransactionEntry>,
    links: Vec<ReimbursementLink>,
}

fn book(seed: u64) -> Book {
    let c = StartingCategories::new();
    let mut dice = MoneyDice::new(seed);
    let mut book = Book::default();
    let mut owed_parts: Vec<TransactionPart> = Vec::new();
    let count = dice.int(3, 25);
    for number in 1..=count as u64 {
        let days = dice.below(60);
        let seconds = dice.below(86_400);
        let at = moment("2026-02-01").adding_seconds(days * 86_400 + seconds);
        match dice.below(4) {
            0 | 1 => {
                let part_count = dice.int(1, 3);
                let mut parts = Vec::new();
                for index in 0..part_count as u64 {
                    let for_others = dice.chance(60);
                    let amount = dice.amount(5000);
                    let rub =
                        if dice.chance(30) { MoneyDice::rounded(amount.decimal() * Decimal::from(90)) } else { amount };
                    let status = if for_others {
                        dice.pick(&[
                            None,
                            Some(ReimbursementStatus::Expected),
                            Some(ReimbursementStatus::Expected),
                            Some(ReimbursementStatus::Returned),
                            Some(ReimbursementStatus::WrittenOff),
                        ])
                    } else {
                        None
                    };
                    parts.push(TransactionPart {
                        id: id(number * 10 + index),
                        transaction_id: id(number),
                        category_id: Some(c.groceries),
                        amount_rub_e4: rub,
                        for_whom: if for_others { ForWhom::Friends } else { ForWhom::Me },
                        reimbursable: for_others,
                        debtor_person_id: for_others.then_some(id(300)),
                        reimbursement_status: status,
                        ..TransactionPart::new(id(number), amount)
                    });
                }
                owed_parts.extend(parts.iter().filter(|p| p.reimbursable).cloned());
                let kind = if dice.chance(85) { TransactionKind::Expense } else { TransactionKind::Refund };
                let deleted = dice.chance(10);
                book.entries.push(TransactionEntry {
                    transaction: Transaction {
                        id: id(number),
                        payment_method_id: Some(id(1)),
                        created_at: at,
                        updated_at: at,
                        deleted_at: deleted.then_some(at),
                        ..Transaction::new(
                            kind,
                            at,
                            CurrencyCode::rub(),
                            AmountE4::sum(parts.iter().map(|p| p.amount_e4)),
                        )
                    },
                    parts,
                });
            }
            _ => {
                let amount = dice.amount(3000);
                if dice.chance(85) {
                    let kind = if dice.chance(90) { TransactionKind::Reimbursement } else { TransactionKind::Income };
                    let deleted = dice.chance(20);
                    book.entries.push(TransactionEntry {
                        transaction: Transaction {
                            id: id(number),
                            payment_method_id: Some(id(1)),
                            created_at: at,
                            updated_at: at,
                            deleted_at: deleted.then_some(at),
                            ..Transaction::new(kind, at, CurrencyCode::rub(), amount)
                        },
                        parts: vec![TransactionPart::new(id(number), amount)],
                    });
                }
                if owed_parts.is_empty() {
                    continue;
                }
                let part = dice.pick(&owed_parts);
                book.links.push(ReimbursementLink {
                    id: id(90_000 + number),
                    reimbursement_tx_id: id(number),
                    part_id: part.id,
                    amount_e4: AmountE4::new(dice.int(1, part.amount_rub_e4.raw)),
                });
            }
        }
    }
    book
}

/// Each part paid for somebody else of a live purchase, still waiting — no status or `expected` —,
/// with what came back through links of live money back — a link whose money back the caller did
/// not pass counts as given — and what is left above zero; oldest first.
#[test]
fn whatIsOwedIsEveryWaitingPartLessWhatCameBack() {
    for seed in 1..=80u64 {
        let book = book(seed);
        let mut gone: HashSet<Uuid> = HashSet::new();
        for entry in &book.entries {
            if entry.transaction.is_deleted() || entry.transaction.kind != TransactionKind::Reimbursement {
                gone.insert(entry.id());
            }
        }
        let mut expected: Vec<(Instant, TransactionPart, AmountE4)> = Vec::new();
        for entry in &book.entries {
            if entry.transaction.is_deleted() || entry.transaction.kind != TransactionKind::Expense {
                continue;
            }
            for part in &entry.parts {
                if part.reimbursable
                    && part.reimbursement_status.unwrap_or(ReimbursementStatus::Expected)
                        == ReimbursementStatus::Expected
                {
                    let back = AmountE4::sum(
                        book.links
                            .iter()
                            .filter(|l| l.part_id == part.id && !gone.contains(&l.reimbursement_tx_id))
                            .map(|l| l.amount_e4),
                    );
                    if part.amount_rub_e4 <= back {
                        continue;
                    }
                    expected.push((entry.transaction.occurred_at, part.clone(), back));
                }
            }
        }
        expected.sort_by_key(|l| (l.0, l.1.id.uuid_string()));
        let owed = MyExpensesRule::owed_to_me(&book.entries, &book.links);
        assert_eq!(
            owed.iter().map(|o| o.part_id).collect::<Vec<_>>(),
            expected.iter().map(|e| e.1.id).collect::<Vec<_>>(),
            "seed {seed}"
        );
        assert_eq!(
            owed.iter().map(|o| o.returned_rub_e4).collect::<Vec<_>>(),
            expected.iter().map(|e| e.2).collect::<Vec<_>>(),
            "seed {seed}"
        );
        assert_eq!(
            owed.iter().map(|o| o.remaining_rub_e4()).collect::<Vec<_>>(),
            expected.iter().map(|e| e.1.amount_rub_e4 - e.2).collect::<Vec<_>>(),
            "seed {seed}"
        );
        assert_eq!(
            MyExpensesRule::total_owed_to_me(&book.entries, &book.links),
            AmountE4::sum(expected.iter().map(|e| e.1.amount_rub_e4 - e.2)),
            "seed {seed}"
        );
        // «Вручную…» works on what is still owed, in rubles.
        for part in &owed {
            let rubles = part.in_rubles();
            assert!(rubles.amount_e4 == part.remaining_rub_e4() && rubles.currency == CurrencyCode::rub());
        }
    }
}

/// «Списать остаток» of any part still waiting: a purchase in rubles of exactly what is left, in
/// the part's category, on the purchase's account, for the part's person, with the key
/// `writeoff:<part>:<operation>`. It is my spending, and a line of the books — it moves no money,
/// since that money left at the purchase.
#[test]
fn whatIsLeftWrittenOffIsMySpendingThatMovesNoMoney() {
    let c = StartingCategories::new();
    for seed in 1..=80u64 {
        let book = book(seed);
        for part in MyExpensesRule::owed_to_me(&book.entries, &book.links) {
            let operation = id(70_000 + seed);
            let entry = MoneyBack::remainder_write_off(
                &part,
                moment("2026-04-01"),
                operation,
                &c.tree,
                &ManualQualityHistory::default(),
                moment("2026-04-01"),
                &Zone::utc(),
            );
            let transaction = &entry.transaction;
            assert!(
                transaction.kind == TransactionKind::Expense && transaction.currency == CurrencyCode::rub(),
                "seed {seed}"
            );
            assert_eq!(transaction.amount_e4, part.remaining_rub_e4(), "seed {seed}");
            assert_eq!(
                entry.parts.iter().map(|p| p.amount_rub_e4).collect::<Vec<_>>(),
                vec![part.remaining_rub_e4()],
                "seed {seed}"
            );
            assert_eq!(entry.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), vec![part.category_id]);
            assert_eq!(
                entry.parts.iter().map(|p| p.for_person_id).collect::<Vec<_>>(),
                vec![part.for_person_id.or(part.debtor_person_id)]
            );
            assert_eq!(transaction.payment_method_id, part.account_id, "seed {seed}");
            let expected_key = format!(
                "writeoff:{}:{}",
                part.part_id.uuid_string().to_lowercase(),
                operation.uuid_string().to_lowercase()
            );
            assert_eq!(transaction.external_id.as_deref(), Some(expected_key.as_str()));
            assert_eq!(
                OperationLink::from_external_id(transaction.external_id.as_deref()).map(|l| l.is_bookkeeping()),
                Some(true)
            );
            assert_eq!(
                MyExpensesRule::total(std::slice::from_ref(&entry), &Default::default()),
                part.remaining_rub_e4(),
                "seed {seed}"
            );
            assert!(AccountBalances::movement(&entry, Some(id(1)), &c.tree).is_none(), "seed {seed}");
        }
    }
}
