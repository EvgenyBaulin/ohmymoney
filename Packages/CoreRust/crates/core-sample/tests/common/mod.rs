//! What the tests of the sample share: the digests the Swift tests pin, written the same way.
#![allow(dead_code)]

use core_archive::sha256;
use core_kit::Uuid;
use core_sample::SampleDataSet;

pub fn lower(id: Uuid) -> String {
    id.uuid_string().to_lowercase()
}

pub fn lower_or_dash(id: Option<Uuid>) -> String {
    id.map(lower).unwrap_or_else(|| "-".into())
}

/// SampleSequenceTests.digest: what the draws of the history decide.
pub fn sequence_digest(set: &SampleDataSet) -> String {
    let mut text = String::new();
    for entry in &set.entries {
        let t = &entry.transaction;
        text += &lower(t.id);
        text += &format!("|{}", t.occurred_at.seconds());
        text += &format!("|{}|{}", t.currency.code, t.amount_e4.raw);
        text += &format!("|{}\n", if t.deleted_at.is_none() { 0 } else { 1 });
        for part in &entry.parts {
            text += &format!("  {}|{}", lower(part.id), part.amount_e4.raw);
            text += &format!("|{}\n", lower_or_dash(part.category_id));
        }
    }
    sha256::hex_digest(text.as_bytes())
}

/// SampleAccountsTests.digest: what the draws of the accounts layer decide — the ids, moments and
/// money of the operations it adds, the charge of every operation, its transfers, its counts and
/// the balances it expects.
pub fn accounts_digest(set: &SampleDataSet, history: &SampleDataSet) -> String {
    let before: std::collections::HashSet<Uuid> = history.entries.iter().map(|e| e.transaction.id).collect();
    let mut text = String::new();
    for entry in &set.entries {
        let t = &entry.transaction;
        if let (Some(charged), Some(amount)) = (&t.account_currency, t.account_amount_e4) {
            text += &format!("leg {}|{}|{}\n", lower(t.id), charged.code, amount.raw);
        }
        if before.contains(&t.id) {
            continue;
        }
        text += &lower(t.id);
        text += &format!("|{}", t.occurred_at.seconds());
        text += &format!("|{}|{}", t.kind.raw_value(), t.currency.code);
        text += &format!("|{}|{}", t.amount_e4.raw, t.amount_rub_e4.raw);
        text += &format!("|{}\n", lower_or_dash(t.payment_method_id));
        for part in &entry.parts {
            text += &format!("  {}|{}", lower(part.id), part.amount_e4.raw);
            text += &format!("|{}\n", lower_or_dash(part.refund_of_part_id));
        }
    }
    for transfer in &set.transfers {
        text += &format!("transfer {}", lower(transfer.id));
        text += &format!("|{}", transfer.occurred_at.seconds());
        text += &format!("|{}|{}", lower(transfer.from_account_id), transfer.from_currency.code);
        text += &format!("|{}", transfer.from_amount_e4.raw);
        text += &format!("|{}|{}", lower(transfer.to_account_id), transfer.to_currency.code);
        text += &format!("|{}\n", transfer.to_amount_e4.raw);
    }
    for balance in &set.reconciled_balances {
        text += &format!("count {}|{}", lower(balance.id), balance.currency.code);
        text += &format!("|{}|{}\n", balance.actual_e4.raw, balance.expected_e4.map(|e| e.raw).unwrap_or(0));
    }
    for (key, amount) in &set.account_expectations {
        text += &format!("end {}|{}|{}\n", lower(key.account_id), key.currency.code, amount.raw);
    }
    for link in &set.links {
        text += &format!("link {}|{}\n", lower(link.id), link.amount_e4.raw);
    }
    sha256::hex_digest(text.as_bytes())
}

pub const FEATURE_SEED: u64 = 20_260_920;

pub fn ending_on() -> core_kit::DateOnly {
    core_kit::DateOnly::new(2026, 9, 18)
}

pub fn moscow() -> core_kit::CalendarContext {
    core_kit::CalendarContext::moscow()
}

/// SampleAccountsTests.history.
pub fn history(seed: u64, language: &str) -> SampleDataSet {
    core_sample::SampleDataGenerator::new(seed).generate(6, ending_on(), None, &moscow(), language, 1)
}

/// SampleFeatureLayersTests.layered.
pub fn every_feature(language: &str, now: Option<core_kit::Instant>, demo: bool) -> SampleDataSet {
    history(FEATURE_SEED, language).with_every_feature(FEATURE_SEED, &moscow(), language, now, demo)
}

/// SampleFeatureLayersTests.throughTheCounts.
pub fn through_the_counts(language: &str, demo: bool) -> SampleDataSet {
    history(FEATURE_SEED, language)
        .with_accounts(FEATURE_SEED, &moscow(), language, None)
        .with_layers_through_the_counts(FEATURE_SEED, &moscow(), language, None, demo)
}

/// SampleLoanAndSavingsTests.layered.
pub fn through_the_loan_and_savings(language: &str) -> SampleDataSet {
    history(FEATURE_SEED, language)
        .with_accounts(FEATURE_SEED, &moscow(), language, None)
        .with_layers_through_the_loan_and_savings(FEATURE_SEED, &moscow(), language, None, false)
}

/// SampleFeatureLayersTests.digest: what the layers' draws decide.
pub fn layers_digest(set: &SampleDataSet, accounts: &SampleDataSet) -> String {
    let before: std::collections::HashSet<Uuid> = accounts.entries.iter().map(|e| e.transaction.id).collect();
    let mut text = String::new();
    for card in &set.cards {
        text += &format!("card {}|{}\n", lower(card.id), lower(card.account_id));
    }
    for rule in &set.cashback_rules {
        let upper = |id: Option<Uuid>| id.map(|i| i.uuid_string()).unwrap_or_else(|| "-".into());
        text += &format!("rule {}|{}", lower(rule.id), upper(rule.card_id));
        text += &format!("|{}|{}", upper(rule.category_id), rule.month.map(|m| m.iso()).unwrap_or_else(|| "-".into()));
        text += &format!("|{}\n", rule.percent.e4());
    }
    for entry in &set.entries {
        let t = &entry.transaction;
        if let Some(card) = t.card_id {
            text += &format!("named {}|{}", lower(t.id), lower(card));
            text += &format!("|{}\n", t.cashback.as_ref().map(|c| c.amount.raw).unwrap_or(-1));
        }
        if before.contains(&t.id) {
            continue;
        }
        text += &lower(t.id);
        text += &format!("|{}", t.occurred_at.seconds());
        text += &format!("|{}", t.created_at.seconds());
        text += &format!("|{}", t.amount_e4.raw);
        text += &format!("|{}\n", lower_or_dash(t.payment_method_id));
        for part in &entry.parts {
            text += &format!("  {}|{}\n", lower(part.id), part.amount_e4.raw);
        }
    }
    let transfers: std::collections::HashSet<Uuid> = accounts.transfers.iter().map(|t| t.id).collect();
    for transfer in set.transfers.iter().filter(|t| !transfers.contains(&t.id)) {
        text += &format!("transfer {}", lower(transfer.id));
        text += &format!("|{}|{}\n", transfer.occurred_at.seconds(), transfer.from_amount_e4.raw);
    }
    for balance in set.reconciled_balances.iter().skip(accounts.reconciled_balances.len()) {
        text += &format!("count {}|{}", lower(balance.id), balance.actual_e4.raw);
        text += &format!(
            "|{}|{}\n",
            balance.expected_e4.map(|e| e.raw).unwrap_or(0),
            balance.transaction_id.map(|i| i.uuid_string()).unwrap_or_else(|| "-".into())
        );
    }
    let planning = set.planning();
    for payment in &planning.scheduled {
        text += &format!("payment {}|{}", lower(payment.id), payment.amount_e4.raw);
        text += &format!("|{}\n", payment.next_date.map(|d| d.iso()).unwrap_or_else(|| "-".into()));
    }
    for income in &planning.expected {
        text += &format!(
            "expected {}|{}\n",
            lower(income.id),
            income.due_date.map(|d| d.iso()).unwrap_or_else(|| "-".into())
        );
    }
    for place in set.places.iter().skip(accounts.places.len()) {
        text += &format!("place {}\n", lower(place.id));
    }
    for event in set.events.iter().filter(|e| !accounts.events.iter().any(|a| a.id == e.id)) {
        text += &format!("event {}|{}\n", lower(event.id), event.start_date.iso());
    }
    for (key, amount) in &set.account_expectations {
        text += &format!("end {}|{}|{}\n", lower(key.account_id), key.currency.code, amount.raw);
    }
    sha256::hex_digest(text.as_bytes())
}

/// SampleLoanAndSavingsTests.digest: what the education loan and the savings account decide.
pub fn loan_and_savings_digest(set: &SampleDataSet, earlier: &SampleDataSet) -> String {
    let id = lower_or_dash;
    let mut text = String::new();
    for account in set.payment_methods.iter().skip(earlier.payment_methods.len()) {
        let opened = account.interest.as_ref().and_then(|i| i.opened_on).map(|d| d.iso()).unwrap_or_else(|| "-".into());
        text += &format!("account {}|{}|{}\n", id(Some(account.id)), account.sort, opened);
    }
    for count in set.reconciled_balances.iter().skip(earlier.reconciled_balances.len()) {
        text +=
            &format!("count {}|{}|{}\n", id(Some(count.id)), id(Some(count.reconciliation_id)), count.actual_e4.raw);
    }
    for category in set.categories.iter().skip(earlier.categories.len()) {
        text += &format!("category {}|{}|{}\n", id(Some(category.id)), id(category.parent_id), category.sort);
    }
    for debt in set.debts.iter().skip(earlier.debts.len()) {
        let main_from = debt.grace.as_ref().map(|g| g.main_from.iso()).unwrap_or_else(|| "-".into());
        text += &format!("debt {}|{}|{}\n", id(Some(debt.id)), debt.payment_day.unwrap_or(0), main_from);
    }
    for line in set.debt_entries.iter().skip(earlier.debt_entries.len()) {
        text += &format!("line {}|{}|{}", id(Some(line.id)), line.kind.raw_value(), line.amount_e4.raw);
        text += &format!(
            "|{}|{}|{}\n",
            line.date.map(|d| d.iso()).unwrap_or_else(|| "-".into()),
            id(line.transaction_id),
            line.tranche
        );
    }
    let before: std::collections::HashSet<Uuid> = earlier.entries.iter().map(|e| e.transaction.id).collect();
    for entry in set.entries.iter().filter(|e| !before.contains(&e.transaction.id)) {
        let t = &entry.transaction;
        text += &format!("{}|{}", id(Some(t.id)), t.kind.raw_value());
        text += &format!("|{}|{}", t.occurred_at.seconds(), t.amount_e4.raw);
        text += &format!("|{}|{}", id(t.payment_method_id), id(t.debt_id));
        text += &format!("|{}|{}\n", id(t.credit_debt_id), t.external_id.clone().unwrap_or_else(|| "-".into()));
        for part in &entry.parts {
            text += &format!("  {}|{}|{}\n", id(Some(part.id)), id(part.category_id), part.amount_e4.raw);
        }
    }
    let transfers: std::collections::HashSet<Uuid> = earlier.transfers.iter().map(|t| t.id).collect();
    for transfer in set.transfers.iter().filter(|t| !transfers.contains(&t.id)) {
        text += &format!("transfer {}", id(Some(transfer.id)));
        text += &format!("|{}|{}\n", transfer.occurred_at.seconds(), transfer.from_amount_e4.raw);
    }
    for (key, amount) in &set.account_expectations {
        text += &format!("end {}|{}|{}\n", id(Some(key.account_id)), key.currency.code, amount.raw);
    }
    sha256::hex_digest(text.as_bytes())
}

/// SampleAccountsTests.layered.
pub fn accounts_layered(language: &str) -> SampleDataSet {
    history(FEATURE_SEED, language).with_accounts(FEATURE_SEED, &moscow(), language, None)
}

/// SampleCapitalTests.layered.
pub fn through_the_capital(language: &str) -> SampleDataSet {
    accounts_layered(language).with_layers_through_the_capital(FEATURE_SEED, &moscow(), language, None, false)
}

/// The set through the credit layer, without the allocation layer after it.
pub fn through_the_credit(language: &str) -> SampleDataSet {
    through_the_capital(language).with_credit_layer(FEATURE_SEED, &moscow(), language, None)
}

/// How Swift prints a `CreditGrace` in a string.
fn grace_text(grace: &core_kit::model::CreditGrace) -> String {
    match grace {
        core_kit::model::CreditGrace::Statement { day, pay_days } => {
            format!("statement(day: {day}, payDays: {pay_days})")
        }
        core_kit::model::CreditGrace::FromPurchase { days } => format!("fromPurchase(days: {days})"),
    }
}

/// SampleCredit19Tests.digest: every row a layer adds, the main cards, and the money of every
/// account at the end that changed.
pub fn credit_digest(set: &SampleDataSet, earlier: &SampleDataSet) -> String {
    use std::collections::HashSet;
    let id = lower_or_dash;
    let one = |value: Uuid| lower(value);
    let mut text = String::new();
    let accounts: HashSet<Uuid> = earlier.payment_methods.iter().map(|m| m.id).collect();
    for account in &set.payment_methods {
        if !accounts.contains(&account.id) {
            text += &format!("account {}|{}|{}", one(account.id), account.name, id(account.bank_id));
            let credit = account
                .credit
                .as_ref()
                .map(|c| format!("{}|{}", c.limit_e4.raw, grace_text(&c.grace)))
                .unwrap_or_else(|| "-".into());
            text += &format!("|{credit}\n");
        }
        let before = earlier.payment_methods.iter().find(|m| m.id == account.id).and_then(|m| m.main_card_id);
        if let Some(card) = account.main_card_id
            && Some(card) != before
        {
            text += &format!("main {}|{}\n", one(account.id), one(card));
        }
    }
    for bank in set.banks.iter().filter(|b| !earlier.banks.contains(b)) {
        text += &format!("bank {}|{}\n", one(bank.id), bank.name);
    }
    for card in set.cards.iter().filter(|c| !earlier.cards.contains(c)) {
        text += &format!("card {}|{}\n", one(card.id), one(card.account_id));
    }
    let entries: HashSet<Uuid> = earlier.entries.iter().map(|e| e.transaction.id).collect();
    for entry in set.entries.iter().filter(|e| !entries.contains(&e.transaction.id)) {
        let t = &entry.transaction;
        text += &format!("op {}|{}|{}", one(t.id), t.kind.raw_value(), t.occurred_at.seconds());
        text += &format!("|{}|{}", t.created_at.seconds(), t.amount_e4.raw);
        text += &format!("|{}|{}", id(t.payment_method_id), id(t.debt_id));
        text += &format!("|{}|{}\n", id(t.credit_debt_id), t.external_id.clone().unwrap_or_else(|| "-".into()));
        for part in &entry.parts {
            text +=
                &format!("  {}|{}|{}|{}\n", one(part.id), id(part.category_id), part.amount_e4.raw, id(part.goal_id));
        }
    }
    let transfers: HashSet<Uuid> = earlier.transfers.iter().map(|t| t.id).collect();
    for transfer in set.transfers.iter().filter(|t| !transfers.contains(&t.id)) {
        text += &format!("transfer {}|{}", one(transfer.id), transfer.occurred_at.seconds());
        text += &format!(
            "|{}|{}|{}",
            one(transfer.from_account_id),
            one(transfer.to_account_id),
            transfer.from_amount_e4.raw
        );
        text += &format!("|{}\n", transfer.external_id.clone().unwrap_or_else(|| "-".into()));
    }
    for count in set.reconciliations.iter().filter(|r| !earlier.reconciliations.contains(r)) {
        text += &format!("count {}|{}\n", one(count.id), count.date.iso());
    }
    for balance in set.reconciled_balances.iter().filter(|b| !earlier.reconciled_balances.contains(b)) {
        text += &format!("balance {}|{}|{}\n", one(balance.id), one(balance.account_id), balance.actual_e4.raw);
    }
    let debts: HashSet<Uuid> = earlier.debts.iter().map(|d| d.id).collect();
    for debt in set.debts.iter().filter(|d| !debts.contains(&d.id)) {
        text += &format!("debt {}|{}|{}", one(debt.id), debt.direction.raw_value(), debt.parts.unwrap_or(0));
        let steps = debt
            .steps
            .as_ref()
            .map(|s| format!("{}|{}", s.every_days, s.first_due.iso()))
            .unwrap_or_else(|| "-".into());
        text += &format!("|{steps}");
        text += &format!("|{}|{}\n", debt.pledge, debt.return_by.map(|d| d.iso()).unwrap_or_else(|| "-".into()));
    }
    let lines: HashSet<Uuid> = earlier.debt_entries.iter().map(|e| e.id).collect();
    for line in set.debt_entries.iter().filter(|e| !lines.contains(&e.id)) {
        text +=
            &format!("line {}|{}|{}|{}", one(line.id), one(line.debt_id), line.kind.raw_value(), line.amount_e4.raw);
        text += &format!(
            "|{}|{}|{}\n",
            line.date.map(|d| d.iso()).unwrap_or_else(|| "-".into()),
            id(line.transaction_id),
            line.prepay.map(|p| p.raw_value().to_string()).unwrap_or_else(|| "-".into())
        );
    }
    for cost in set.debt_costs.iter().filter(|c| !earlier.debt_costs.contains(c)) {
        text += &format!("cost {}|{}|{}|{}\n", one(cost.id), one(cost.debt_id), cost.amount_e4.raw, cost.day.iso());
    }
    for category in set.categories.iter().filter(|c| !earlier.categories.iter().any(|e| e.id == c.id)) {
        text += &format!("category {}|{}|{}\n", one(category.id), id(category.parent_id), category.name);
    }
    for goal in set.goals.iter().filter(|g| !earlier.goals.contains(g)) {
        text += &format!("goal {}|{}\n", one(goal.id), goal.target_e4.raw);
    }
    for rule in set.allocation_rules.iter().filter(|r| !earlier.allocation_rules.contains(r)) {
        text += &format!("rule {}|{}|{}\n", one(rule.id), rule.target.stored_kind(), rule.sort);
    }
    for currency in set.custom_currencies.iter().filter(|c| !earlier.custom_currencies.contains(c)) {
        text += &format!("currency {}\n", currency.code.code);
    }
    for rate in set.rates.iter().filter(|r| !earlier.rates.contains(r)) {
        text += &format!("rate {}|{}\n", rate.date.iso(), rate.rub_per_unit.normalize());
    }
    for (key, value) in &set.settings {
        if earlier.settings.get(key) != Some(value) {
            text += &format!("setting {key}\n");
        }
    }
    for (key, amount) in &set.account_expectations {
        if earlier.account_expectations.get(key) != Some(amount) {
            text += &format!("end {}|{}|{}\n", one(key.account_id), key.currency.code, amount.raw);
        }
    }
    sha256::hex_digest(text.as_bytes())
}
