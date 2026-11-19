//! `CashbackFixture` of `CashbackRuleBookTests.swift`: accounts, cards, categories and rules the
//! cashback tests price purchases with.
#![allow(dead_code)]

use std::collections::HashMap;

use core_accounting::cards::cashback::{CashbackExpectation, CashbackHolders, CashbackRuleBook};
use core_accounting::category_tree::CategoryTree;
use core_kit::kit::decimal_math;
use core_kit::model::{
    CashbackPercent, CashbackRounding, CashbackRule, CategoryKind, PaymentCard, PaymentMethod, PaymentMethodKind,
    Precision, SystemRole, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Money, MonthKey, Uuid};

use super::{category, day, id};

pub struct CashbackFixture {
    pub t_bank: Uuid,
    pub sber: Uuid,
    pub kaspi: Uuid,
    pub cash: Uuid,
    pub alfa: Uuid,
    pub black: Uuid,
    pub virtual_card: Uuid,
    pub sber_card: Uuid,
    pub kaspi_card: Uuid,
    pub alfa_card: Uuid,
    pub alfa_virtual: Uuid,
    pub cafes: Uuid,
    pub coffee: Uuid,
    pub supermarkets: Uuid,
    pub health: Uuid,
    pub pharmacy: Uuid,
    pub home: Uuid,
    pub subscriptions: Uuid,
    pub clothes: Uuid,
    pub loans: Uuid,
    pub cinema: Uuid,
    pub goals: Uuid,
    pub goal_trip: Uuid,
    pub salary: Uuid,
    pub september: MonthKey,
    pub october: MonthKey,
    pub tree: CategoryTree,
    pub accounts: Vec<PaymentMethod>,
    pub cards: Vec<PaymentCard>,
    pub rules: Vec<CashbackRule>,
    pub book: CashbackRuleBook,
}

pub fn kopecks() -> CashbackRounding {
    CashbackRounding { precision: Precision::Cents, ..CashbackRounding::standard() }
}

pub fn percent(text: &str) -> CashbackPercent {
    CashbackPercent::from_decimal(decimal_math::decimal_from_plain(text).unwrap()).unwrap()
}

/// Options of `CashbackFixture::operation` beyond the day, the parts and the account.
#[derive(Clone)]
pub struct Op {
    pub kind: TransactionKind,
    pub currency: CurrencyCode,
    pub card: Option<Uuid>,
    pub leg: Option<Money>,
    pub rubles: Option<AmountE4>,
    pub cashback: Option<Money>,
    pub refund_of: Option<Uuid>,
    pub credit: Option<Uuid>,
    pub external_id: Option<String>,
    pub operation_id: Uuid,
}

impl Default for Op {
    fn default() -> Self {
        Op {
            kind: TransactionKind::Expense,
            currency: CurrencyCode::rub(),
            card: None,
            leg: None,
            rubles: None,
            cashback: None,
            refund_of: None,
            credit: None,
            external_id: None,
            operation_id: id(900),
        }
    }
}

impl CashbackFixture {
    pub fn new() -> Self {
        let (t_bank, sber, kaspi, cash, alfa) = (id(1), id(2), id(3), id(4), id(5));
        let (black, virtual_card, sber_card, kaspi_card, alfa_card, alfa_virtual) =
            (id(11), id(12), id(21), id(31), id(41), id(42));
        let (
            cafes,
            coffee,
            supermarkets,
            health,
            pharmacy,
            home,
            subscriptions,
            clothes,
            loans,
            cinema,
            goals,
            goal_trip,
            salary,
        ) = (
            id(200),
            id(201),
            id(202),
            id(203),
            id(204),
            id(205),
            id(206),
            id(207),
            id(208),
            id(209),
            id(210),
            id(211),
            id(212),
        );
        let e = CategoryKind::Expense;
        let tree = CategoryTree::new(&[
            category(cafes, None, e, "Cafes", None, None),
            category(coffee, Some(cafes), e, "Coffee", None, None),
            category(supermarkets, None, e, "Supermarkets", None, None),
            category(health, None, e, "Health", None, None),
            category(pharmacy, Some(health), e, "Pharmacy", None, None),
            category(home, None, e, "Home", None, None),
            category(subscriptions, None, e, "Subscriptions", None, None),
            category(clothes, None, e, "Clothes", None, None),
            category(loans, None, e, "Loans", None, Some(SystemRole::Loans)),
            category(cinema, None, e, "Cinema", None, None),
            category(goals, None, e, "Goals", None, Some(SystemRole::Goals)),
            category(goal_trip, Some(goals), e, "Trip", None, None),
            category(salary, None, CategoryKind::Income, "Salary", None, None),
        ]);
        let account = |account_id: Uuid, name: &str, kind: PaymentMethodKind| PaymentMethod {
            id: account_id,
            name: name.to_string(),
            kind,
            cashback_rounding: kopecks(),
            ..Default::default()
        };
        let accounts = vec![
            account(t_bank, "T-Bank", PaymentMethodKind::Card),
            PaymentMethod { is_default: true, ..account(sber, "Sber", PaymentMethodKind::Card) },
            PaymentMethod {
                currency: Some(CurrencyCode::new("KZT")),
                ..account(kaspi, "Kaspi", PaymentMethodKind::Card)
            },
            account(cash, "Cash", PaymentMethodKind::Cash),
            PaymentMethod { id: alfa, name: "Alfa".into(), kind: PaymentMethodKind::Card, ..Default::default() },
        ];
        let card = |card_id: Uuid, account_id: Uuid, name: &str| PaymentCard {
            id: card_id,
            account_id,
            name: name.to_string(),
            ..Default::default()
        };
        let cards = vec![
            card(black, t_bank, "Black"),
            PaymentCard { aliases: vec!["virt".into()], ..card(virtual_card, t_bank, "Virtual") },
            card(sber_card, sber, "Sber"),
            card(kaspi_card, kaspi, "Kaspi"),
            card(alfa_card, alfa, "Alfa"),
            card(alfa_virtual, alfa, "Alfa Virtual"),
        ];
        let september = MonthKey::new(2026, 9);
        let rule = |number: u64,
                    account_id: Uuid,
                    card_id: Option<Uuid>,
                    category_id: Option<Uuid>,
                    month: Option<MonthKey>,
                    p: &str| {
            CashbackRule {
                id: id(number),
                account_id,
                card_id,
                category_id,
                month,
                percent: percent(p),
                monthly_cap_e4: None,
            }
        };
        let rules = vec![
            rule(301, t_bank, Some(black), Some(cafes), None, "5"),
            rule(302, t_bank, Some(black), Some(coffee), None, "3"),
            rule(303, t_bank, Some(black), Some(cafes), Some(september), "10"),
            rule(304, t_bank, Some(black), Some(supermarkets), Some(september), "3"),
            rule(305, t_bank, Some(black), Some(loans), None, "0"),
            rule(306, t_bank, Some(black), None, None, "1"),
            rule(311, t_bank, Some(virtual_card), Some(pharmacy), None, "7"),
            rule(312, t_bank, Some(virtual_card), None, Some(september), "3"),
            rule(313, t_bank, Some(virtual_card), None, None, "1.5"),
            rule(321, sber, None, None, None, "0.5"),
            rule(331, kaspi, None, None, None, "2"),
            rule(341, alfa, None, Some(cafes), None, "5"),
            rule(342, alfa, None, Some(supermarkets), Some(september), "3"),
            rule(343, alfa, None, None, None, "1"),
            rule(344, alfa, Some(alfa_virtual), Some(cafes), None, "10"),
        ];
        let book = CashbackRuleBook::new(&rules, tree.clone(), &cards, &accounts, &[]);
        CashbackFixture {
            t_bank,
            sber,
            kaspi,
            cash,
            alfa,
            black,
            virtual_card,
            sber_card,
            kaspi_card,
            alfa_card,
            alfa_virtual,
            cafes,
            coffee,
            supermarkets,
            health,
            pharmacy,
            home,
            subscriptions,
            clothes,
            loans,
            cinema,
            goals,
            goal_trip,
            salary,
            september,
            october: MonthKey::new(2026, 10),
            tree,
            accounts,
            cards,
            rules,
            book,
        }
    }

    pub fn at(&self, day_and_month: &str) -> Instant {
        CalendarContext::utc().noon(day(&format!("2026-{day_and_month}")))
    }

    pub fn operation(
        &self,
        on: &str,
        parts: &[(Option<Uuid>, AmountE4)],
        account: Option<Uuid>,
        op: Op,
    ) -> TransactionEntry {
        let total = AmountE4::sum(parts.iter().map(|p| p.1));
        let rub = op
            .rubles
            .or_else(|| op.leg.as_ref().and_then(|l| (l.currency == CurrencyCode::rub()).then_some(l.amount)))
            .unwrap_or(total);
        let transaction = Transaction {
            id: op.operation_id,
            amount_rub_e4: rub,
            payment_method_id: account,
            account_currency: op.leg.as_ref().map(|l| l.currency.clone()),
            account_amount_e4: op.leg.as_ref().map(|l| l.amount),
            credit_debt_id: op.credit,
            external_id: op.external_id.clone(),
            card_id: op.card,
            cashback: op.cashback.clone(),
            ..Transaction::new(op.kind, self.at(on), op.currency.clone(), total)
        };
        let weights: Vec<AmountE4> = parts.iter().map(|p| p.1).collect();
        let shares = rub.allocated(&weights, total);
        let built = parts
            .iter()
            .enumerate()
            .map(|(index, (category_id, amount))| TransactionPart {
                id: id(1000 + index as u64),
                transaction_id: op.operation_id,
                category_id: *category_id,
                amount_e4: *amount,
                amount_rub_e4: shares[index],
                refund_of_part_id: if index == 0 { op.refund_of } else { None },
                ..TransactionPart::new(op.operation_id, *amount)
            })
            .collect();
        TransactionEntry { transaction, parts: built }
    }

    pub fn expected_with(
        &self,
        entry: &TransactionEntry,
        refunded: &HashMap<Uuid, AmountE4>,
        book: Option<&CashbackRuleBook>,
    ) -> Option<CashbackExpectation> {
        let holder =
            CashbackHolders::holder(entry.transaction.payment_method_id, entry.transaction.card_id, Some(self.sber));
        core_accounting::cards::cashback::CashbackMath::expected(
            entry,
            holder,
            book.unwrap_or(&self.book),
            &self.tree,
            &CalendarContext::utc(),
            &|part| refunded.get(&part).copied().unwrap_or_default(),
        )
    }

    pub fn expected(&self, entry: &TransactionEntry) -> Option<CashbackExpectation> {
        self.expected_with(entry, &HashMap::new(), None)
    }
}
