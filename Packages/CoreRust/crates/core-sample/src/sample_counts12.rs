//! Port of CoreSample/SampleCounts12.swift.

use std::collections::HashMap;

use core_accounting::CategoryTree;
use core_accounting::OperationLink;
use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::accounts::live_counts::{LiveCounts, ReconcileCategories};
use core_accounting::cards::cards_migration::CardsMigration;
use core_kit::model::{
    BalanceKey, CategoryKind, PaymentCard, PaymentMethod, PaymentMethodKind, PlanningSettings, ReconciledBalance,
    Reconciliation, ReconciliationKind, ReconciliationOrigin, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Instant, Uuid};

use crate::sample_data_set::SampleDataSet;
use crate::sample_feature_layers::{Purchase, SampleLayer};

impl SampleDataSet {
    /// The counts a set with accounts adds, after the accounts' own count two weeks before the
    /// last day:
    ///
    /// * a credit card opened thirteen days before the last day with its debt as the starting
    ///   balance, a card named like it, three purchases and one after the later count;
    /// * four days before the last day, a count of the cash and of the credit card at 20:45, which
    ///   records its differences: the cash is short, and the difference is an expense in «Сверка»;
    /// * on that day at 09:30 the credit card paid from the main account;
    /// * groceries paid in cash two days before the count and entered the day after it.
    ///
    /// The count is written as the app keeps a count that follows the books, so opening the set
    /// settles nothing. Without the accounts' own count there is nothing to count after.
    pub fn with_counts_layer(
        &self,
        seed: u64,
        calendar: &CalendarContext,
        language: &str,
        now: Option<Instant>,
    ) -> SampleDataSet {
        let layer = SampleLayer::new(0x0012_C0C0_0000_0012, seed, self, calendar, language, now);
        if !self.reconciliations.iter().any(|r| r.kind == ReconciliationKind::Accounts) {
            return self.clone();
        }
        let Some(main) = self.main_account() else { return self.clone() };
        let Some(cash) = self
            .payment_methods
            .iter()
            .find(|m| m.kind == PaymentMethodKind::Cash && !m.is_default && !m.archived)
            .cloned()
        else {
            return self.clone();
        };
        let Some(expense_id) =
            self.settings.get(PlanningSettings::RECONCILE_EXPENSE_CATEGORY_KEY).and_then(|v| Uuid::parse(v))
        else {
            return self.clone();
        };
        let Some(income_id) =
            self.settings.get(PlanningSettings::RECONCILE_INCOME_CATEGORY_KEY).and_then(|v| Uuid::parse(v))
        else {
            return self.clone();
        };
        let (Some(opened_on), Some(counted_on)) = (layer.days_before_end(13), layer.days_before_end(4)) else {
            return self.clone();
        };
        let mut set = self.clone();

        // The credit card and its starting balance: what the bank said was owed on it.
        let mut account_stream = layer.stream("credit card", None);
        let credit = PaymentMethod {
            id: account_stream.next_uuid(),
            name: layer.word("Credit card", "Кредитная карта"),
            kind: PaymentMethodKind::Card,
            currency: Some(CurrencyCode::rub()),
            group_id: main.group_id,
            ..Default::default()
        };
        set.payment_methods.push(credit.clone());
        set.cards.push(PaymentCard {
            id: CardsMigration::card_id(credit.id),
            account_id: credit.id,
            name: credit.name.clone(),
            ..Default::default()
        });
        let credit_key = BalanceKey { account_id: credit.id, currency: CurrencyCode::rub() };
        let mut opening_stream = layer.stream("credit card opened", Some(opened_on));
        let owed = AmountE4::whole(-opening_stream.int(24, 40) * 500);
        let opened_at = layer.moment(opened_on, 10, 0);
        let opening = Reconciliation {
            id: opening_stream.next_uuid(),
            date: opened_on,
            reconciled_at: Some(opened_at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Opening,
            origin: Some(ReconciliationOrigin::Account),
            ..Default::default()
        };
        set.reconciliations.push(opening.clone());
        set.reconciled_balances.push(ReconciledBalance {
            id: opening_stream.next_uuid(),
            reconciliation_id: opening.id,
            account_id: credit.id,
            currency: CurrencyCode::rub(),
            actual_e4: owed,
            ..Default::default()
        });
        set.account_expectations.insert(credit_key.clone(), owed);

        // What the credit card paid for: three purchases before the count, one after it.
        let buys: [(i64, &str, (&str, &str), (i64, i64)); 4] = [
            (11, "Electronics", ("Online store", "Интернет-магазин"), (15, 40)),
            (8, "Clothing", ("Sneakers", "Кроссовки"), (20, 45)),
            (6, "Restaurants", ("Dinner out", "Ужин в ресторане"), (12, 30)),
            (2, "Groceries", ("Groceries", "Продукты"), (8, 20)),
        ];
        for (days, english, note, (low, high)) in buys {
            let Some(day) = layer.days_before_end(days) else { continue };
            let Some((category, parent)) = self.starter(english, CategoryKind::Expense) else { continue };
            let mut rng = layer.stream("credit card purchase", Some(day));
            let amount = AmountE4::whole(rng.int(low, high) * 100);
            let moment = layer.moment_on(day, &mut rng);
            let details = Purchase { note: Some(layer.word(note.0, note.1)), ..Default::default() };
            let entry = layer.purchase(amount, &category, parent.as_ref(), moment, credit.id, details, &mut rng);
            set.add(entry, calendar, true);
        }

        // The credit card paid off in part, at a time chosen before the count.
        let mut transfer_stream = layer.stream("credit card paid", Some(counted_on));
        let paid_at = layer.moment(counted_on, 9, 30);
        let paid = AmountE4::whole(3_000);
        set.transfers.push(Transfer {
            id: transfer_stream.next_uuid(),
            occurred_at: paid_at,
            from_account_id: main.id,
            from_currency: CurrencyCode::rub(),
            from_amount_e4: paid,
            to_account_id: credit.id,
            to_currency: CurrencyCode::rub(),
            to_amount_e4: paid,
            note: Some(layer.word("Credit card payment", "Погашение кредитной карты")),
            created_at: paid_at,
            updated_at: paid_at,
            external_id: None,
            arrived_at: None,
            time_zone_id: None,
        });
        set.sort_transfers();
        set.move_expected(BalanceKey { account_id: main.id, currency: CurrencyCode::rub() }, -paid);
        set.move_expected(credit_key.clone(), paid);

        // Groceries in cash two days before the count, entered the day after it.
        let counted_at = layer.moment(counted_on, 20, 45);
        if let Some(bought) = layer.days_before_end(6)
            && let Some((groceries, parent)) = self.starter("Groceries", CategoryKind::Expense)
        {
            let mut rng = layer.stream("groceries entered late", Some(bought));
            let entered_on = calendar.adding_days(1, counted_on);
            let amount = AmountE4::whole(rng.int(6, 9) * 100);
            let moment = layer.moment_on(bought, &mut rng);
            let details = Purchase {
                note: Some(layer.word("Farmers market", "Рынок")),
                written_at: Some(layer.moment(entered_on, 10, 0)),
                ..Default::default()
            };
            let entry = layer.purchase(amount, &groceries, parent.as_ref(), moment, cash.id, details, &mut rng);
            set.add(entry, calendar, true);
        }

        // The count: the cash short by what the stream says, the credit card as the books say.
        let mut count_stream = layer.stream("later count", Some(counted_on));
        let sheet = Reconciliation {
            id: count_stream.next_uuid(),
            date: counted_on,
            reconciled_at: Some(counted_at),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: ReconciliationKind::Accounts,
            ..Default::default()
        };
        let cash_key = BalanceKey { account_id: cash.id, currency: CurrencyCode::rub() };
        let short = AmountE4::whole(-count_stream.int(30, 60) * 10);
        let rows: Vec<(BalanceKey, AmountE4, Uuid)> = [(cash_key, short), (credit_key, AmountE4::ZERO)]
            .into_iter()
            .map(|(key, difference)| (key, difference, count_stream.next_uuid()))
            .collect();
        set.reconciliations.push(sheet.clone());
        let placeholders: Vec<ReconciledBalance> = rows
            .iter()
            .map(|(key, _, id)| ReconciledBalance {
                id: *id,
                reconciliation_id: sheet.id,
                account_id: key.account_id,
                currency: key.currency.clone(),
                actual_e4: AmountE4::ZERO,
                ..Default::default()
            })
            .collect();
        let tree = CategoryTree::new(&set.categories);
        let mut debts = HashMap::new();
        for debt in &set.debts {
            debts.entry(debt.id).or_insert_with(|| debt.clone());
        }
        let all_balances: Vec<ReconciledBalance> =
            set.reconciled_balances.iter().cloned().chain(placeholders).collect();
        let balances = AccountBalances::build(
            &set.entries,
            &set.transfers,
            &set.debt_entries,
            &debts,
            &set.reconciliations,
            &all_balances,
            &set.payment_methods,
            &tree,
            counted_at,
            calendar,
        );
        let categories = ReconcileCategories { expense: expense_id, income: income_id };
        for (key, difference, id) in rows {
            let Some(expected) = balances.expected(id) else { continue };
            let mut balance = ReconciledBalance {
                id,
                reconciliation_id: sheet.id,
                account_id: key.account_id,
                currency: key.currency.clone(),
                actual_e4: expected + difference,
                expected_e4: Some(expected),
                difference_e4: Some(difference),
                records_difference: Some(true),
                ..Default::default()
            };
            if !difference.is_zero() {
                let entry = LiveCounts::difference_operation(
                    difference,
                    &key,
                    None,
                    counted_at,
                    &tree,
                    categories,
                    id,
                    &OperationLink::ReconciledBalance { reconciliation: sheet.id, balance: id },
                    counted_at,
                    None,
                );
                balance.transaction_id = Some(entry.transaction.id);
                // The money counted short is gone from cash, without becoming spending.
                set.add(entry, calendar, false);
            }
            set.reconciled_balances.push(balance);
        }
        set
    }
}
