//! Port of CoreSample/SampleCards.swift.

use std::collections::HashMap;

use core_accounting::cards::cards_migration::{CardsMigration, MigratingCardAccount};
use core_kit::model::{
    CashbackPercent, CashbackRule, CategoryKind, PaymentCard, PaymentMethod, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Money, MonthKey, Uuid};

use crate::sample_accounts::fnv1a;
use crate::sample_data_set::SampleDataSet;
use crate::sample_feature_layers::SampleLayer;
use crate::seeded_random::SeededRandom;

impl SampleDataSet {
    /// The cards of the accounts and the cashback they earn, over a set with accounts:
    ///
    /// * every live account of the kind «card» has a card named like it, with the id the update
    ///   gives such a card (`CardsMigration`), and the main account a second one, «Virtual»;
    /// * the main account has the bank's rules, which both its cards follow: «Food out» 5 % and
    ///   everything else 1 % always, «Groceries» 3 % in the month of the last day and «Transport»
    ///   5 % in the month before;
    /// * about a third of the main account's own purchases name one of its cards, the own one four
    ///   times in five; the latest one in rubles on the own card has the cashback the bank showed
    ///   typed over the one its rules give;
    /// * the monthly cashback of the history names the card of the account it came to.
    ///
    /// Nothing here moves money or changes what was drawn.
    pub fn with_cards(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> SampleDataSet {
        let layer = SampleLayer::new(0x0012_CA2D_0000_0012, seed, self, calendar, language, now);
        let mut set = self.clone();
        set.cards = CardsMigration::plan(
            &self
                .payment_methods
                .iter()
                .map(|account| MigratingCardAccount {
                    id: account.id,
                    name: account.name.clone(),
                    kind: Some(account.kind),
                    archived: account.archived,
                })
                .collect::<Vec<_>>(),
        )
        .cards;
        let Some(main) = self.main_account() else { return set };
        let Some(own) = set.cards.iter().find(|c| c.account_id == main.id).cloned() else { return set };
        let mut virtual_stream = layer.stream("virtual card", None);
        let virtual_card = PaymentCard {
            id: virtual_stream.next_uuid(),
            account_id: main.id,
            name: layer.word("Virtual", "Виртуальная"),
            ..Default::default()
        };
        set.cards.push(virtual_card.clone());
        set.cashback_rules = self.rules(&main, &layer);

        let mut card_of_account: HashMap<Uuid, Uuid> = HashMap::new();
        for card in set.cards.iter().filter(|c| c.id != virtual_card.id) {
            card_of_account.entry(card.account_id).or_insert(card.id);
        }
        for entry in &mut set.entries {
            let transaction = &entry.transaction;
            let cashback_card = if transaction.kind == TransactionKind::Income
                && !entry.parts.is_empty()
                && entry.parts.iter().all(|p| p.category_id == Some(self.cashback_category_id))
            {
                transaction.payment_method_id.and_then(|a| card_of_account.get(&a)).copied()
            } else {
                None
            };
            if let Some(card) = cashback_card {
                entry.transaction.card_id = Some(card);
                continue;
            }
            if !Self::names_a_card(entry, main.id) {
                continue;
            }
            let mut rng =
                SeededRandom::new(layer.seed ^ fnv1a(&format!("card of {}", entry.transaction.id.uuid_string())));
            if !rng.chance(1, 3) {
                continue;
            }
            entry.transaction.card_id = Some(if rng.chance(1, 5) { virtual_card.id } else { own.id });
        }
        set.type_cashback_over(&own);
        set
    }

    /// A purchase of my own on `account` that a card could have paid: not a line the app wrote for
    /// a payment, a fee or a count, not on credit, not money put into a goal.
    pub fn names_a_card(entry: &TransactionEntry, account: Uuid) -> bool {
        let transaction = &entry.transaction;
        transaction.kind == TransactionKind::Expense
            && transaction.payment_method_id == Some(account)
            && transaction.external_id.is_none()
            && transaction.credit_debt_id.is_none()
            && !entry.parts.is_empty()
            && !entry.parts.iter().any(|p| p.goal_id.is_some())
    }

    /// The bank's rules on the main account: two that always hold, one of this month and one of
    /// the month before.
    fn rules(&self, account: &PaymentMethod, layer: &SampleLayer) -> Vec<CashbackRule> {
        let month = self.last_day.month_key();
        let specs: [(&str, Option<&str>, Option<MonthKey>, i64); 4] = [
            ("always food out", Some("Food out"), None, 5),
            ("always everything else", None, None, 1),
            ("month groceries", Some("Groceries"), Some(month), 3),
            ("month transport", Some("Transport"), Some(month.previous()), 5),
        ];
        specs
            .into_iter()
            .filter_map(|(key, english, month, percent)| {
                let category_id = match english {
                    Some(english) => Some(self.starter(english, CategoryKind::Expense)?.0.id),
                    None => None,
                };
                let mut rng = layer.stream(&format!("cashback rule {key}"), month.map(|m| m.first_day()));
                let percent = CashbackPercent::from_e4(percent * CashbackPercent::UNITS_PER_PERCENT)?;
                Some(CashbackRule {
                    id: rng.next_uuid(),
                    account_id: account.id,
                    category_id,
                    month,
                    percent,
                    ..Default::default()
                })
            })
            .collect()
    }

    /// The cashback the bank showed for the latest purchase in rubles on `card`, typed over what
    /// the rules give: 5 % of it in whole rubles. When no purchase names the card, the latest one
    /// in rubles of its account is taken and named.
    fn type_cashback_over(&mut self, card: &PaymentCard) {
        let candidate = |entry: &TransactionEntry| {
            Self::names_a_card(entry, card.account_id)
                && entry.transaction.deleted_at.is_none()
                && entry.transaction.currency == CurrencyCode::rub()
                && entry.transaction.account_currency.is_none()
                && entry.transaction.amount_e4.raw >= AmountE4::whole(20).raw
        };
        let index = self
            .entries
            .iter()
            .rposition(|e| candidate(e) && e.transaction.card_id == Some(card.id))
            .or_else(|| self.entries.iter().rposition(candidate));
        let Some(index) = index else { return };
        let amount = self.entries[index].transaction.amount_e4;
        let whole = 1.max(amount.raw / AmountE4::UNITS_PER_WHOLE / 20);
        self.entries[index].transaction.card_id = Some(card.id);
        self.entries[index].transaction.cashback = Some(Money::new(AmountE4::whole(whole), CurrencyCode::rub()));
    }
}
