//! The files of Export: each table's file name and column order, and the row every record of
//! the core turns into. This is the one description for both Export and the `data/csv/` folder
//! of the transfer archive, so a column order never changes once a table ships — old exports and
//! old archives keep meaning the same thing. Column names are the field names of the SQL schema
//! in snake_case, in the order the schema declares them; a column a later migration adds goes
//! last, and a table it adds goes at the end of the list.
//!
//! Column names drop the `_e4` suffix of the schema: the files carry amounts as decimal strings
//! with a dot, not stored units of 1/10000. The way back is plain: the CSV value times 10 000,
//! rounded, is what the `*_e4` column of the database holds.
#![allow(clippy::needless_borrow, clippy::needless_borrows_for_generic_args)]

use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, Decimal, Uuid};

use crate::cell;
use crate::reconciliation_breakdown;

/// One CSV file: its name and its column order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExportTable {
    pub file_name: &'static str,
    pub columns: &'static [&'static str],
}

/// A record of the core that is one row of an export file, in the column order of its table.
pub trait ExportRow {
    fn export_row(&self) -> Vec<String>;
}

/// The row of a record (`ExportTables.row(_:)` of the Swift core).
pub fn row<T: ExportRow + ?Sized>(record: &T) -> Vec<String> {
    record.export_row()
}

/// One row of the `settings` table, its value as the database keeps it.
pub fn setting_row(key: &str, value: &str) -> Vec<String> {
    vec![key.to_string(), value.to_string()]
}

fn statement_day(grace: Option<&CreditGrace>) -> Option<i64> {
    match grace {
        Some(CreditGrace::Statement { day, .. }) => Some(*day),
        _ => None,
    }
}

fn pay_days(grace: Option<&CreditGrace>) -> Option<i64> {
    match grace {
        Some(CreditGrace::Statement { pay_days, .. }) => Some(*pay_days),
        _ => None,
    }
}

fn grace_days(grace: Option<&CreditGrace>) -> Option<i64> {
    match grace {
        Some(CreditGrace::FromPurchase { days }) => Some(*days),
        _ => None,
    }
}

impl ExportRow for AllocationRule {
    fn export_row(&self) -> Vec<String> {
        let rule = self;
        let (goal, account): (Option<Uuid>, Option<Uuid>) = match &rule.target {
            AllocationTarget::Goal(id) => (Some(*id), None),
            AllocationTarget::Account(id) => (None, Some(*id)),
            AllocationTarget::Cushion(id) => (None, *id),
        };
        let (percent, amount, currency): (Option<Decimal>, Option<AmountE4>, Option<&CurrencyCode>) = match &rule.amount
        {
            AllocationAmount::Percent(value) => (Some(*value), None, None),
            AllocationAmount::Fixed(value, code) => (None, Some(*value), Some(code)),
        };
        vec![
            rule.id.uuid_string(),
            rule.target.stored_kind().to_string(),
            cell::plain(goal),
            cell::plain(account),
            if percent.is_none() { "fixed" } else { "percent" }.to_string(),
            cell::decimal(percent),
            cell::amount(amount),
            cell::plain(currency.map(|c| &c.code)),
            rule.sort.to_string(),
            cell::bool(rule.active),
        ]
    }
}

pub const TRANSACTIONS: ExportTable = ExportTable {
    file_name: "transactions.csv",
    columns: &[
        "id",
        "kind",
        "occurred_at",
        "currency",
        "amount",
        "amount_expr",
        "rate",
        "rate_date",
        "rate_source",
        "rate_provisional",
        "amount_rub",
        "note",
        "place_id",
        "payment_method_id",
        "period_month",
        "debt_id",
        "credit_debt_id",
        "import_batch_id",
        "external_id",
        "created_at",
        "updated_at",
        "deleted_at",
        "account_currency",
        "account_amount",
        "card_id",
        "cashback_currency",
        "cashback",
        "time_zone",
        "one_off",
        "source",
        "bank_status",
        "posted_on",
        "dedup_key",
        "warranty_until",
        "warranty_where",
        "return_until",
        "discount",
        "regret",
        "regret_asked_on",
        "refund_waiting_until",
        "odometer_km",
        "receipt_fn",
        "receipt_i",
        "receipt_fp",
        "receipt_n",
        "mcc",
        "fee",
    ],
};

pub const TRANSACTION_PARTS: ExportTable = ExportTable {
    file_name: "transaction_parts.csv",
    columns: &[
        "id",
        "transaction_id",
        "category_id",
        "category_source",
        "quality",
        "quality_source",
        "amount",
        "amount_rub",
        "for_whom",
        "for_person_id",
        "reimbursable",
        "debtor_person_id",
        "reimbursement_status",
        "event_id",
        "goal_id",
        "note",
        "refund_of_part_id",
        "tax_deduction",
    ],
};

pub const REIMBURSEMENT_LINKS: ExportTable =
    ExportTable { file_name: "reimbursement_links.csv", columns: &["id", "reimbursement_tx_id", "part_id", "amount"] };

pub const PEOPLE: ExportTable = ExportTable {
    file_name: "people.csv",
    columns: &[
        "id",
        "name",
        "relation",
        "aliases",
        "archived",
        "birthday_month",
        "birthday_day",
        "birthday_year",
        "gift_budget",
    ],
};

pub const PAYMENT_METHODS: ExportTable = ExportTable {
    file_name: "payment_methods.csv",
    columns: &[
        "id",
        "name",
        "kind",
        "currency",
        "aliases",
        "is_default",
        "archived",
        "group_id",
        "sort",
        "other_currencies",
        "bank_id",
        "cashback_precision",
        "cashback_direction",
        "cashback_payout",
        "cashback_payout_day",
        "cashback_points_account_id",
        "interest_rate",
        "interest_period",
        "interest_day",
        "interest_account_id",
        "deposit_opened_on",
        "deposit_ends_on",
        "cushion",
        "credit_limit",
        "credit_grace",
        "credit_statement_day",
        "credit_pay_days",
        "credit_grace_days",
        "credit_purchase_rate",
        "credit_cash_rate",
        "credit_min_percent",
        "credit_min_floor",
        "credit_cash_fee_percent",
        "credit_cash_fee_fixed",
        "credit_cash_no_grace",
        "main_card_id",
        "accent",
        "hidden",
        "cashback_monthly_cap",
        "cashback_choice_day",
        "borrowed",
        "borrowed_person_id",
        "borrowed_income_category_id",
        "interest_base",
        "interest_next_rate",
        "interest_next_rate_on",
        "points_burn_on",
        "points_burn",
        "digital_ruble",
        "piggy",
        "tax_deduction",
        "points_scope_place_id",
        "points_scope_category_id",
    ],
};

pub const PLACES: ExportTable =
    ExportTable { file_name: "places.csv", columns: &["id", "name", "aliases", "archived"] };

pub const EVENTS: ExportTable = ExportTable {
    file_name: "events.csv",
    columns: &[
        "id",
        "name",
        "kind",
        "start_date",
        "end_date",
        "budget",
        "recurring_yearly",
        "series_id",
        "archived",
        "trip_currency",
        "budget_currency",
    ],
};

pub const CATEGORIES: ExportTable = ExportTable {
    file_name: "categories.csv",
    columns: &[
        "id",
        "parent_id",
        "kind",
        "name",
        "sort",
        "archived",
        "quality",
        "system_role",
        "essential",
        "tax_rate",
        "tax_npd",
        "basket",
        "name_en",
        "name_en_source",
        "icon",
        "color",
    ],
};

pub const TEMPLATES: ExportTable = ExportTable {
    file_name: "templates.csv",
    columns: &["id", "text", "category_id", "amount", "currency", "pinned", "use_count", "archived"],
};

pub const SCHEDULED_PAYMENTS: ExportTable = ExportTable {
    file_name: "scheduled_payments.csv",
    columns: &[
        "id",
        "name",
        "kind",
        "amount",
        "currency",
        "category_id",
        "payment_method_id",
        "for_whom",
        "for_person_id",
        "reimbursable",
        "debtor_person_id",
        "reimbursement_amount",
        "reimbursement_currency",
        "freq",
        "interval",
        "day",
        "month",
        "next_date",
        "end_date",
        "trial_end",
        "cancel_url",
        "remind_days_before",
        "active",
        "card_id",
        "event_id",
    ],
};

pub const SUBSCRIPTION_PRICES: ExportTable =
    ExportTable { file_name: "subscription_prices.csv", columns: &["id", "payment_id", "date", "amount"] };

pub const EXPECTED_INCOME: ExportTable = ExportTable {
    file_name: "expected_income.csv",
    columns: &[
        "id",
        "name",
        "category_id",
        "person_id",
        "kind",
        "total",
        "currency",
        "due_date",
        "freq",
        "day",
        "parts_expected",
        "closed",
        "payment_method_id",
        "payout_kind",
        "asset_id",
    ],
};

pub const BUDGETS: ExportTable = ExportTable {
    file_name: "budgets.csv",
    columns: &["id", "scope", "category_id", "for_whom", "amount", "rollover", "start_month"],
};

pub const GOALS: ExportTable = ExportTable {
    file_name: "goals.csv",
    columns: &[
        "id",
        "name",
        "target",
        "target_date",
        "monthly_plan",
        "subcategory_id",
        "archived",
        "currency",
        "plan_start_month",
        "account_id",
        "transfer_on_contribution",
        "sort",
        "why_note",
    ],
};

pub const DEBTS: ExportTable = ExportTable {
    file_name: "debts.csv",
    columns: &[
        "id",
        "direction",
        "type",
        "name",
        "person_id",
        "currency",
        "interest_rate",
        "monthly_payment",
        "payment_day",
        "remind_days_before",
        "payments_are_expenses",
        "origin",
        "note",
        "closed",
        "loans_subcategory_id",
        "deleted_at",
        "accrues_interest",
        "main_from",
        "grace_kind",
        "grace_payment",
        "repay_months",
        "step_days",
        "first_due_on",
        "parts",
        "markup",
        "psk",
        "prepay_any_day",
        "prepay_notice_days",
        "planned_prepay_on",
        "planned_prepay",
        "in_ladder",
        "pledge",
        "return_by",
        "terms_reviewed",
        "pause_from",
        "pause_to",
        "pause_kind",
        "tax_deduction",
        "opened_on",
        "original_amount",
    ],
};

pub const DEBT_ENTRIES: ExportTable = ExportTable {
    file_name: "debt_entries.csv",
    columns: &[
        "id",
        "debt_id",
        "group_name",
        "date",
        "description",
        "full_amount",
        "share",
        "amount",
        "kind",
        "transaction_id",
        "note",
        "payment_method_id",
        "occurred_at",
        "account_currency",
        "account_amount",
        "closes_term",
        "tranche",
        "prepay",
    ],
};

pub const RECONCILIATIONS: ExportTable = ExportTable {
    file_name: "reconciliations.csv",
    columns: &[
        "id",
        "date",
        "actual_total_rub",
        "expected_total_rub",
        "difference",
        "transaction_id",
        "reconciled_at",
        "breakdown",
        "kind",
        "origin",
        "time_zone",
    ],
};

pub const RATES: ExportTable = ExportTable {
    file_name: "rates.csv",
    columns: &["date", "currency", "rub_per_unit", "nominal", "source", "fetched_at"],
};

pub const ACCOUNT_GROUPS: ExportTable =
    ExportTable { file_name: "account_groups.csv", columns: &["id", "name", "in_summary", "sort", "archived"] };

pub const TRANSFERS: ExportTable = ExportTable {
    file_name: "transfers.csv",
    columns: &[
        "id",
        "occurred_at",
        "from_payment_method_id",
        "from_currency",
        "from_amount",
        "to_payment_method_id",
        "to_currency",
        "to_amount",
        "note",
        "created_at",
        "updated_at",
        "external_id",
        "arrived_at",
        "time_zone",
    ],
};

pub const RECONCILIATION_BALANCES: ExportTable = ExportTable {
    file_name: "reconciliation_balances.csv",
    columns: &[
        "id",
        "reconciliation_id",
        "payment_method_id",
        "currency",
        "actual",
        "expected",
        "difference",
        "transaction_id",
        "records_difference",
    ],
};

pub const CARDS: ExportTable = ExportTable {
    file_name: "cards.csv",
    columns: &[
        "id",
        "payment_method_id",
        "name",
        "aliases",
        "sort",
        "archived",
        "fx_fee",
        "atm_fee_percent",
        "atm_fee_fixed",
        "atm_fee_fixed_currency",
        "last4",
        "details",
        "expires_on",
    ],
};

pub const CASHBACK_RULES: ExportTable = ExportTable {
    file_name: "cashback_rules.csv",
    columns: &["id", "payment_method_id", "card_id", "category_id", "month", "percent", "monthly_cap"],
};

pub const BANKS: ExportTable = ExportTable { file_name: "banks.csv", columns: &["id", "name", "sort", "archived"] };

pub const ASSETS: ExportTable = ExportTable {
    file_name: "assets.csv",
    columns: &["id", "name", "kind", "currency", "note", "disposed_on", "sort", "purchased_on", "purchase_price"],
};

pub const ASSET_VALUATIONS: ExportTable =
    ExportTable { file_name: "asset_valuations.csv", columns: &["id", "asset_id", "day", "value", "note"] };

pub const DEBT_INSTALMENTS: ExportTable =
    ExportTable { file_name: "debt_instalments.csv", columns: &["id", "debt_id", "from_index", "amount", "due_on"] };

pub const DEBT_COSTS: ExportTable = ExportTable {
    file_name: "debt_costs.csv",
    columns: &["id", "debt_id", "kind", "name", "amount", "every", "day", "in_loan", "transaction_id", "sort"],
};

pub const ALLOCATION_RULES: ExportTable = ExportTable {
    file_name: "allocation_rules.csv",
    columns: &[
        "id",
        "target",
        "goal_id",
        "payment_method_id",
        "mode",
        "percent",
        "amount",
        "currency",
        "sort",
        "active",
    ],
};

pub const CUSTOM_CURRENCIES: ExportTable = ExportTable {
    file_name: "custom_currencies.csv",
    columns: &["code", "name", "symbol", "fraction_digits", "archived", "sort", "rate_source", "coin_id"],
};

pub const SETTINGS: ExportTable = ExportTable { file_name: "settings.csv", columns: &["key", "value"] };

pub const TAGS: ExportTable = ExportTable { file_name: "tags.csv", columns: &["id", "name", "archived", "created_at"] };

pub const PART_TAGS: ExportTable = ExportTable { file_name: "part_tags.csv", columns: &["id", "part_id", "tag_id"] };

pub const RULES: ExportTable = ExportTable {
    file_name: "rules.csv",
    columns: &["id", "name", "position", "enabled", "origin", "conditions", "actions", "created_at", "updated_at"],
};

pub const DAY_NOTES: ExportTable =
    ExportTable { file_name: "day_notes.csv", columns: &["id", "day", "text", "created_at", "updated_at"] };

pub const BUDGET_MONTH_EXCEPTIONS: ExportTable =
    ExportTable { file_name: "budget_month_exceptions.csv", columns: &["id", "budget_id", "month", "amount"] };

pub const EVENT_BUDGET_ITEMS: ExportTable =
    ExportTable { file_name: "event_budget_items.csv", columns: &["id", "event_id", "title", "planned", "sort"] };

pub const EVENT_TEMPLATES: ExportTable = ExportTable {
    file_name: "event_templates.csv",
    columns: &["id", "name", "event_kind", "total", "lines", "created_at", "updated_at"],
};

pub const SUBSCRIPTION_TERMS: ExportTable = ExportTable {
    file_name: "subscription_terms.csv",
    columns: &[
        "payment_id",
        "yearly_plan",
        "monthly_plan",
        "floating",
        "tolerance_percent",
        "service_type",
        "needed",
        "yearly_reminder_off",
        "owner_uses",
        "bank_benefit",
        "bank_cashback_share",
    ],
};

pub const SUBSCRIPTION_USAGE: ExportTable =
    ExportTable { file_name: "subscription_usage.csv", columns: &["id", "payment_id", "day"] };

pub const SUBSCRIPTION_USERS: ExportTable =
    ExportTable { file_name: "subscription_users.csv", columns: &["id", "payment_id", "person_id"] };

pub const SUBSCRIPTION_KEEP_GROUPS: ExportTable =
    ExportTable { file_name: "subscription_keep_groups.csv", columns: &["id", "type", "payment_ids"] };

pub const BANK_CONDITIONS: ExportTable = ExportTable {
    file_name: "bank_conditions.csv",
    columns: &[
        "id",
        "payment_method_id",
        "card_id",
        "currency",
        "free_cash",
        "free_sbp",
        "free_interbank",
        "service_free_spend",
        "service_free_balance",
        "min_balance",
        "note",
        "no_card_fee",
    ],
};

pub const DEPOSIT_OFFERS: ExportTable = ExportTable {
    file_name: "deposit_offers.csv",
    columns: &[
        "id",
        "bank_name",
        "rate_percent",
        "term_months",
        "min_amount",
        "max_amount",
        "new_client_only",
        "needs_subscription",
        "topup",
        "rate_on",
        "note",
        "archived",
    ],
};

pub const ATTACHMENTS: ExportTable = ExportTable {
    file_name: "attachments.csv",
    columns: &[
        "id",
        "owner_kind",
        "owner_id",
        "content_hash",
        "file_name",
        "byte_size",
        "media_type",
        "kind",
        "added_at",
        "trashed_at",
        "keep_forever",
        "note",
    ],
};

pub const WISHES: ExportTable = ExportTable {
    file_name: "wishes.csv",
    columns: &[
        "id",
        "name",
        "price",
        "currency",
        "priority",
        "url",
        "note",
        "created_on",
        "bought_transaction_id",
        "expected",
        "archived",
        "sort",
        "image_url",
    ],
};

pub const WISH_PRICES: ExportTable =
    ExportTable { file_name: "wish_prices.csv", columns: &["id", "wish_id", "on_date", "price"] };

pub const SHOPPING_ITEMS: ExportTable =
    ExportTable { file_name: "shopping_items.csv", columns: &["id", "name", "note", "done", "created_on", "sort"] };

pub const OWNED_ITEMS: ExportTable = ExportTable {
    file_name: "owned_items.csv",
    columns: &[
        "id",
        "name",
        "bought_on",
        "price",
        "currency",
        "tag_id",
        "sold_on",
        "sale_transaction_id",
        "note",
        "archived",
    ],
};

pub const HABIT_BADGES: ExportTable =
    ExportTable { file_name: "habit_badges.csv", columns: &["key", "kind", "period", "earned_on", "earned_at"] };

pub const NO_SPEND_DAYS: ExportTable = ExportTable { file_name: "no_spend_days.csv", columns: &["day", "marked_at"] };

pub const BANK_CASHBACK_CATEGORIES: ExportTable = ExportTable {
    file_name: "bank_cashback_categories.csv",
    columns: &["id", "bank_id", "label", "category_id", "include_mcc", "exclude_mcc"],
};

pub const CASHBACK_OFFERS: ExportTable = ExportTable {
    file_name: "cashback_offers.csv",
    columns: &["id", "payment_method_id", "card_id", "month", "label", "percent", "chosen"],
};

pub const CREDIT_STATEMENTS: ExportTable = ExportTable {
    file_name: "credit_statements.csv",
    columns: &["id", "payment_method_id", "statement_on", "minimum", "pay_by"],
};

pub const THING_VALUATIONS: ExportTable = ExportTable {
    file_name: "thing_valuations.csv",
    columns: &["id", "owner_kind", "owner_id", "valued_on", "value", "currency", "note", "recorded_at"],
};

pub const UTILITY_METERS: ExportTable = ExportTable {
    file_name: "utility_meters.csv",
    columns: &[
        "id",
        "name",
        "kind",
        "unit",
        "tariff",
        "currency",
        "submit_from",
        "submit_to",
        "provider",
        "scheduled_payment_id",
        "archived",
        "sort",
        "note",
    ],
};

pub const UTILITY_READINGS: ExportTable = ExportTable {
    file_name: "utility_readings.csv",
    columns: &["id", "meter_id", "read_on", "value", "restart", "tariff", "submitted_at", "recorded_at"],
};

pub const UTILITY_BILLS: ExportTable = ExportTable {
    file_name: "utility_bills.csv",
    columns: &[
        "id",
        "provider",
        "period",
        "total",
        "currency",
        "pay_by",
        "transaction_id",
        "scheduled_payment_id",
        "note",
        "recorded_at",
    ],
};

pub const UTILITY_CHARGES: ExportTable = ExportTable {
    file_name: "utility_charges.csv",
    columns: &["id", "bill_id", "service", "amount", "quantity", "tariff", "meter_id", "sort"],
};

pub const EXPECTED_INCOME_DUES: ExportTable =
    ExportTable { file_name: "expected_income_dues.csv", columns: &["id", "expected_income_id", "due_on", "moved_to"] };

/// Columns match `Schema/0036_challenges_and_import_status_changes.sql`: a challenge the owner took
/// on. `limit` and `baseline` are decimal strings, empty for none; the lists are the JSON arrays of
/// the database; `sort` is the place in the list, oldest first.
pub const CHALLENGES: ExportTable = ExportTable {
    file_name: "challenges.csv",
    columns: &[
        "id",
        "title",
        "kind",
        "start_on",
        "end_on",
        "category_ids",
        "keywords",
        "limit",
        "baseline",
        "known_subscription_ids",
        "stopped_on",
        "created_on",
        "sort",
    ],
};

/// The 61 files of Export, always in the same order.
pub const ALL: &[ExportTable] = &[
    TRANSACTIONS,
    TRANSACTION_PARTS,
    REIMBURSEMENT_LINKS,
    PEOPLE,
    PAYMENT_METHODS,
    PLACES,
    EVENTS,
    CATEGORIES,
    TEMPLATES,
    SCHEDULED_PAYMENTS,
    SUBSCRIPTION_PRICES,
    EXPECTED_INCOME,
    BUDGETS,
    GOALS,
    DEBTS,
    DEBT_ENTRIES,
    RECONCILIATIONS,
    RATES,
    ACCOUNT_GROUPS,
    TRANSFERS,
    RECONCILIATION_BALANCES,
    CARDS,
    CASHBACK_RULES,
    BANKS,
    ASSETS,
    ASSET_VALUATIONS,
    DEBT_INSTALMENTS,
    DEBT_COSTS,
    ALLOCATION_RULES,
    CUSTOM_CURRENCIES,
    SETTINGS,
    TAGS,
    PART_TAGS,
    RULES,
    DAY_NOTES,
    BUDGET_MONTH_EXCEPTIONS,
    EVENT_BUDGET_ITEMS,
    EVENT_TEMPLATES,
    SUBSCRIPTION_TERMS,
    SUBSCRIPTION_USAGE,
    SUBSCRIPTION_USERS,
    SUBSCRIPTION_KEEP_GROUPS,
    BANK_CONDITIONS,
    DEPOSIT_OFFERS,
    ATTACHMENTS,
    WISHES,
    WISH_PRICES,
    SHOPPING_ITEMS,
    OWNED_ITEMS,
    HABIT_BADGES,
    NO_SPEND_DAYS,
    BANK_CASHBACK_CATEGORIES,
    CASHBACK_OFFERS,
    CREDIT_STATEMENTS,
    THING_VALUATIONS,
    UTILITY_METERS,
    UTILITY_READINGS,
    UTILITY_BILLS,
    UTILITY_CHARGES,
    EXPECTED_INCOME_DUES,
    CHALLENGES,
];

impl ExportRow for Transaction {
    fn export_row(&self) -> Vec<String> {
        let transaction = self;
        vec![
            transaction.id.uuid_string(),
            transaction.kind.raw_value().to_string(),
            cell::instant(&transaction.occurred_at),
            transaction.currency.code.clone(),
            cell::amount(&transaction.amount_e4),
            cell::plain(&transaction.amount_expr),
            cell::decimal(&transaction.rate),
            cell::day(&transaction.rate_date),
            cell::plain(transaction.rate_source.as_ref().map(|v| v.raw_value())),
            cell::bool(&transaction.rate_provisional),
            cell::amount(&transaction.amount_rub_e4),
            cell::plain(&transaction.note),
            cell::plain(&transaction.place_id),
            cell::plain(&transaction.payment_method_id),
            cell::month(&transaction.period_month),
            cell::plain(&transaction.debt_id),
            cell::plain(&transaction.credit_debt_id),
            cell::plain(&transaction.import_batch_id),
            cell::plain(&transaction.external_id),
            cell::instant(&transaction.created_at),
            cell::instant(&transaction.updated_at),
            cell::instant(&transaction.deleted_at),
            cell::plain(transaction.account_currency.as_ref().map(|v| &v.code)),
            cell::amount(&transaction.account_amount_e4),
            cell::plain(&transaction.card_id),
            cell::plain(transaction.cashback.as_ref().map(|v| &v.currency.code)),
            cell::amount(transaction.cashback.as_ref().map(|v| &v.amount)),
            cell::plain(&transaction.time_zone_id),
            cell::bool(&transaction.is_one_off),
            cell::plain(&transaction.source),
            cell::plain(&transaction.bank_status),
            cell::plain(transaction.posted_on.as_ref().map(|v| v.iso())),
            cell::plain(&transaction.dedup_key),
            cell::plain(transaction.warranty_until.as_ref().map(|v| v.iso())),
            cell::plain(&transaction.warranty_where),
            cell::plain(transaction.return_until.as_ref().map(|v| v.iso())),
            cell::amount(&transaction.discount_e4),
            cell::plain(transaction.regret.as_ref().map(|v| v.raw_value())),
            cell::plain(transaction.regret_asked_on.as_ref().map(|v| v.iso())),
            cell::plain(transaction.refund_waiting_until.as_ref().map(|v| v.iso())),
            cell::plain(&transaction.odometer_km),
            cell::plain(transaction.receipt.as_ref().map(|v| &v.fiscal_drive)),
            cell::plain(transaction.receipt.as_ref().map(|v| &v.document_number)),
            cell::plain(transaction.receipt.as_ref().map(|v| &v.fiscal_sign)),
            cell::plain(transaction.receipt.as_ref().map(|v| &v.operation)),
            cell::plain(&transaction.mcc),
            cell::amount(&transaction.fee_e4),
        ]
    }
}

impl ExportRow for TransactionPart {
    fn export_row(&self) -> Vec<String> {
        let part = self;
        vec![
            part.id.uuid_string(),
            part.transaction_id.uuid_string(),
            cell::plain(&part.category_id),
            part.category_source.raw_value().to_string(),
            cell::plain(part.quality.as_ref().map(|v| v.raw_value())),
            cell::plain(part.quality_source.as_ref().map(|v| v.raw_value())),
            cell::amount(&part.amount_e4),
            cell::amount(&part.amount_rub_e4),
            part.for_whom.raw_value().to_string(),
            cell::plain(&part.for_person_id),
            cell::bool(&part.reimbursable),
            cell::plain(&part.debtor_person_id),
            cell::plain(part.reimbursement_status.as_ref().map(|v| v.raw_value())),
            cell::plain(&part.event_id),
            cell::plain(&part.goal_id),
            cell::plain(&part.note),
            cell::plain(&part.refund_of_part_id),
            cell::plain(part.tax_deduction.as_ref().map(|v| v.raw_value())),
        ]
    }
}

impl ExportRow for ReimbursementLink {
    fn export_row(&self) -> Vec<String> {
        let link = self;
        vec![
            link.id.uuid_string(),
            link.reimbursement_tx_id.uuid_string(),
            link.part_id.uuid_string(),
            cell::amount(&link.amount_e4),
        ]
    }
}

impl ExportRow for Person {
    fn export_row(&self) -> Vec<String> {
        let person = self;
        vec![
            person.id.uuid_string(),
            person.name.clone(),
            person.relation.raw_value().to_string(),
            cell::joining(&person.aliases),
            cell::bool(&person.archived),
            cell::plain(person.birthday.as_ref().map(|v| &v.month)),
            cell::plain(person.birthday.as_ref().map(|v| &v.day)),
            cell::plain(person.birthday.as_ref().map(|v| &v.year)),
            cell::amount(&person.gift_budget_e4),
        ]
    }
}

impl ExportRow for PaymentMethod {
    fn export_row(&self) -> Vec<String> {
        let method = self;
        vec![
            method.id.uuid_string(),
            method.name.clone(),
            method.kind.raw_value().to_string(),
            cell::plain(method.currency.as_ref().map(|v| &v.code)),
            cell::joining(&method.aliases),
            cell::bool(&method.is_default),
            cell::bool(&method.archived),
            cell::plain(&method.group_id),
            method.sort.to_string(),
            method.other_currencies.iter().map(|c| c.code.as_str()).collect::<Vec<_>>().join(","),
            cell::plain(&method.bank_id),
            method.cashback_rounding.precision.raw_value().to_string(),
            method.cashback_rounding.direction.raw_value().to_string(),
            method.cashback_payout.as_ref().map(|p| p.timing.raw_value()).unwrap_or_default().to_string(),
            method.cashback_payout.as_ref().and_then(|p| p.day).map(|d| d.to_string()).unwrap_or_default(),
            cell::plain(&method.cashback_points_account_id),
            cell::decimal(method.interest.as_ref().map(|v| &v.rate)),
            cell::plain(method.interest.as_ref().map(|v| v.period.raw_value())),
            cell::plain(method.interest.as_ref().map(|v| &v.day)),
            cell::plain(method.interest.as_ref().map(|v| &v.payout_account_id)),
            cell::day(method.interest.as_ref().map(|v| &v.opened_on)),
            cell::day(method.interest.as_ref().map(|v| &v.ends_on)),
            cell::bool(&method.cushion),
            cell::amount(method.credit.as_ref().map(|v| &v.limit_e4)),
            cell::plain(method.credit.as_ref().map(|v| v.grace.stored_kind())),
            cell::plain(statement_day(method.credit.as_ref().map(|c| &c.grace))),
            cell::plain(pay_days(method.credit.as_ref().map(|c| &c.grace))),
            cell::plain(grace_days(method.credit.as_ref().map(|c| &c.grace))),
            cell::decimal(method.credit.as_ref().map(|v| &v.purchase_rate)),
            cell::decimal(method.credit.as_ref().map(|v| &v.cash_rate)),
            cell::decimal(method.credit.as_ref().map(|v| &v.min_percent)),
            cell::amount(method.credit.as_ref().map(|v| &v.min_floor_e4)),
            cell::decimal(method.credit.as_ref().map(|v| &v.cash_fee_percent)),
            cell::amount(method.credit.as_ref().map(|v| &v.cash_fee_fixed_e4)),
            cell::bool(method.credit.as_ref().is_some_and(|c| c.cash_without_grace)),
            cell::plain(&method.main_card_id),
            cell::plain(&method.accent),
            cell::bool(&method.hidden),
            cell::amount(&method.cashback_monthly_cap_e4),
            cell::plain(&method.cashback_choice_day),
            cell::bool(method.is_borrowed()),
            cell::plain(method.borrowed.as_ref().map(|v| &v.person_id)),
            cell::plain(method.borrowed.as_ref().map(|v| &v.income_category_id)),
            cell::plain(
                method.interest.as_ref().and_then(|i| (i.base != InterestBase::Daily).then(|| i.base.raw_value())),
            ),
            cell::decimal(method.interest.as_ref().map(|v| &v.next_rate)),
            cell::day(method.interest.as_ref().map(|v| &v.next_rate_on)),
            cell::day(method.points_burn.as_ref().map(|v| &v.on)),
            cell::amount(method.points_burn.as_ref().map(|v| &v.amount_e4)),
            cell::bool(&method.digital_ruble),
            cell::bool(&method.piggy),
            cell::plain(method.tax_deduction.as_ref().map(|v| v.raw_value())),
            cell::plain(&method.points_scope.as_ref().and_then(|v| v.place_id)),
            cell::plain(&method.points_scope.as_ref().and_then(|v| v.category_id)),
        ]
    }
}

impl ExportRow for Place {
    fn export_row(&self) -> Vec<String> {
        let place = self;
        vec![place.id.uuid_string(), place.name.clone(), cell::joining(&place.aliases), cell::bool(&place.archived)]
    }
}

impl ExportRow for Event {
    fn export_row(&self) -> Vec<String> {
        let event = self;
        vec![
            event.id.uuid_string(),
            event.name.clone(),
            event.kind.raw_value().to_string(),
            cell::day(&event.start_date),
            cell::day(&event.end_date),
            cell::amount(&event.budget_e4),
            cell::bool(&event.recurring_yearly),
            cell::plain(&event.series_id),
            cell::bool(&event.archived),
            cell::plain(event.trip_currency.as_ref().map(|v| &v.code)),
            cell::plain(event.budget_currency.as_ref().map(|v| &v.code)),
        ]
    }
}

impl ExportRow for Category {
    fn export_row(&self) -> Vec<String> {
        let category = self;
        vec![
            category.id.uuid_string(),
            cell::plain(&category.parent_id),
            category.kind.raw_value().to_string(),
            category.name.clone(),
            category.sort.to_string(),
            cell::bool(&category.archived),
            cell::plain(category.quality.as_ref().map(|v| v.raw_value())),
            cell::plain(category.system_role.as_ref().map(|v| v.raw_value())),
            cell::bool(&category.essential),
            cell::decimal(category.tax.as_ref().map(|v| &v.rate)),
            cell::bool(category.tax.as_ref().is_some_and(|t| t.npd)),
            cell::plain(category.basket.as_ref().map(|v| v.raw_value())),
            cell::plain(category.translation.as_ref().map(|v| &v.english)),
            cell::plain(category.translation.as_ref().map(|v| &v.source)),
            cell::plain(&category.icon),
            cell::plain(&category.color),
        ]
    }
}

impl ExportRow for Template {
    fn export_row(&self) -> Vec<String> {
        let template = self;
        vec![
            template.id.uuid_string(),
            template.text.clone(),
            cell::plain(&template.category_id),
            cell::amount(&template.amount_e4),
            cell::plain(template.currency.as_ref().map(|v| &v.code)),
            cell::bool(&template.pinned),
            template.use_count.to_string(),
            cell::bool(&template.archived),
        ]
    }
}

impl ExportRow for Goal {
    fn export_row(&self) -> Vec<String> {
        let goal = self;
        vec![
            goal.id.uuid_string(),
            goal.name.clone(),
            cell::amount(&goal.target_e4),
            cell::day(&goal.target_date),
            cell::amount(&goal.monthly_plan_e4),
            cell::plain(&goal.subcategory_id),
            cell::bool(&goal.archived),
            goal.currency.code.clone(),
            cell::month(&goal.plan_start_month),
            cell::plain(&goal.account_id),
            cell::bool(&goal.transfers_on_contribution),
            goal.sort.to_string(),
            cell::plain(&goal.why_note),
        ]
    }
}

impl ExportRow for Debt {
    fn export_row(&self) -> Vec<String> {
        let debt = self;
        vec![
            debt.id.uuid_string(),
            debt.direction.raw_value().to_string(),
            debt.type_.raw_value().to_string(),
            debt.name.clone(),
            cell::plain(&debt.person_id),
            debt.currency.code.clone(),
            cell::decimal(&debt.interest_rate),
            cell::amount(&debt.monthly_payment_e4),
            cell::plain(&debt.payment_day),
            cell::plain(&debt.remind_days_before),
            cell::bool(&debt.payments_are_expenses),
            debt.origin.raw_value().to_string(),
            cell::plain(&debt.note),
            cell::bool(&debt.closed),
            cell::plain(&debt.loans_subcategory_id),
            cell::instant(&debt.deleted_at),
            cell::bool(&debt.accrues_interest),
            cell::day(debt.grace.as_ref().map(|v| &v.main_from)),
            cell::plain(debt.grace.as_ref().map(|v| v.payment.stored_kind())),
            cell::amount(debt.grace.as_ref().map(|v| v.payment.fixed_amount())),
            cell::plain(&debt.repay_months),
            cell::plain(debt.steps.as_ref().map(|v| &v.every_days)),
            cell::day(debt.steps.as_ref().map(|v| &v.first_due)),
            cell::plain(&debt.parts),
            cell::amount(&debt.markup_e4),
            cell::decimal(&debt.psk),
            cell::bool(&debt.prepay_any_day),
            cell::plain(&debt.prepay_notice_days),
            cell::day(debt.planned_prepay.as_ref().map(|v| &v.day)),
            cell::amount(debt.planned_prepay.as_ref().map(|v| &v.amount_e4)),
            cell::bool(&debt.in_ladder),
            cell::bool(&debt.pledge),
            cell::day(&debt.return_by),
            cell::bool(&debt.terms_reviewed),
            cell::day(debt.pause.as_ref().map(|v| &v.from)),
            cell::day(debt.pause.as_ref().map(|v| &v.to)),
            cell::plain(debt.pause.as_ref().map(|v| v.kind.raw_value())),
            cell::plain(debt.tax_deduction.as_ref().map(|v| v.raw_value())),
            cell::day(&debt.opened_on),
            cell::amount(&debt.original_amount_e4),
        ]
    }
}

impl ExportRow for DebtEntry {
    fn export_row(&self) -> Vec<String> {
        let entry = self;
        vec![
            entry.id.uuid_string(),
            entry.debt_id.uuid_string(),
            cell::plain(&entry.group_name),
            cell::day(&entry.date),
            cell::plain(&entry.description),
            cell::amount(&entry.full_amount_e4),
            cell::decimal(&entry.share),
            cell::amount(&entry.amount_e4),
            entry.kind.raw_value().to_string(),
            cell::plain(&entry.transaction_id),
            cell::plain(&entry.note),
            cell::plain(&entry.payment_method_id),
            cell::instant(&entry.occurred_at),
            cell::plain(entry.account_currency.as_ref().map(|v| &v.code)),
            cell::amount(&entry.account_amount_e4),
            cell::bool(&entry.closes_term),
            cell::bool(&entry.tranche),
            cell::plain(entry.prepay.as_ref().map(|v| v.raw_value())),
        ]
    }
}

impl ExportRow for ScheduledPayment {
    fn export_row(&self) -> Vec<String> {
        let payment = self;
        vec![
            payment.id.uuid_string(),
            payment.name.clone(),
            payment.kind.raw_value().to_string(),
            cell::amount(&payment.amount_e4),
            payment.currency.code.clone(),
            cell::plain(&payment.category_id),
            cell::plain(&payment.payment_method_id),
            payment.for_whom.raw_value().to_string(),
            cell::plain(&payment.for_person_id),
            cell::bool(&payment.reimbursable),
            cell::plain(&payment.debtor_person_id),
            cell::amount(&payment.reimbursement_amount_e4),
            cell::plain(payment.reimbursement_currency.as_ref().map(|v| &v.code)),
            payment.freq.raw_value().to_string(),
            payment.interval.to_string(),
            cell::plain(&payment.day),
            cell::plain(&payment.month),
            cell::day(&payment.next_date),
            cell::day(&payment.end_date),
            cell::day(&payment.trial_end),
            cell::plain(&payment.cancel_url),
            cell::plain(&payment.remind_days_before),
            cell::bool(&payment.active),
            cell::plain(&payment.card_id),
            cell::plain(&payment.event_id),
        ]
    }
}

impl ExportRow for SubscriptionPrice {
    fn export_row(&self) -> Vec<String> {
        let price = self;
        vec![
            price.id.uuid_string(),
            price.payment_id.uuid_string(),
            cell::day(&price.date),
            cell::amount(&price.amount_e4),
        ]
    }
}

impl ExportRow for ExpectedIncome {
    fn export_row(&self) -> Vec<String> {
        let income = self;
        vec![
            income.id.uuid_string(),
            income.name.clone(),
            cell::plain(&income.category_id),
            cell::plain(&income.person_id),
            income.kind.raw_value().to_string(),
            cell::amount(&income.total_e4),
            income.currency.code.clone(),
            cell::day(&income.due_date),
            cell::plain(income.freq.as_ref().map(|v| v.raw_value())),
            cell::plain(&income.day),
            income.parts_expected.to_string(),
            cell::bool(&income.closed),
            cell::plain(&income.payment_method_id),
            cell::plain(income.payout_kind.as_ref().map(|v| v.raw_value())),
            cell::plain(&income.asset_id),
        ]
    }
}

impl ExportRow for Budget {
    fn export_row(&self) -> Vec<String> {
        let budget = self;
        vec![
            budget.id.uuid_string(),
            budget.scope.raw_value().to_string(),
            cell::plain(&budget.category_id),
            cell::plain(budget.for_whom.as_ref().map(|v| v.raw_value())),
            cell::amount(&budget.amount_e4),
            cell::bool(&budget.rollover),
            cell::month(&budget.start_month),
        ]
    }
}

impl ExportRow for Reconciliation {
    fn export_row(&self) -> Vec<String> {
        let reconciliation = self;
        vec![
            reconciliation.id.uuid_string(),
            cell::day(&reconciliation.date),
            cell::amount(&reconciliation.actual_total_rub_e4),
            cell::amount(&reconciliation.expected_total_rub_e4),
            cell::amount(&reconciliation.difference_e4),
            cell::plain(&reconciliation.transaction_id),
            cell::instant(&reconciliation.reconciled_at),
            cell::plain(reconciliation_breakdown::json(&reconciliation.breakdown)),
            reconciliation.kind.raw_value().to_string(),
            cell::plain(reconciliation.origin.as_ref().map(|v| v.raw_value())),
            cell::plain(&reconciliation.time_zone_id),
        ]
    }
}

impl ExportRow for Rate {
    fn export_row(&self) -> Vec<String> {
        let rate = self;
        vec![
            cell::day(&rate.date),
            rate.currency.code.clone(),
            cell::decimal(&rate.rub_per_unit),
            rate.nominal.to_string(),
            rate.source.raw_value().to_string(),
            cell::instant(&rate.fetched_at),
        ]
    }
}

impl ExportRow for AccountGroup {
    fn export_row(&self) -> Vec<String> {
        let group = self;
        vec![
            group.id.uuid_string(),
            group.name.clone(),
            cell::bool(&group.in_summary),
            group.sort.to_string(),
            cell::bool(&group.archived),
        ]
    }
}

impl ExportRow for Transfer {
    fn export_row(&self) -> Vec<String> {
        let transfer = self;
        vec![
            transfer.id.uuid_string(),
            cell::instant(&transfer.occurred_at),
            transfer.from_account_id.uuid_string(),
            transfer.from_currency.code.clone(),
            cell::amount(&transfer.from_amount_e4),
            transfer.to_account_id.uuid_string(),
            transfer.to_currency.code.clone(),
            cell::amount(&transfer.to_amount_e4),
            cell::plain(&transfer.note),
            cell::instant(&transfer.created_at),
            cell::instant(&transfer.updated_at),
            cell::plain(&transfer.external_id),
            cell::instant(&transfer.arrived_at),
            cell::plain(&transfer.time_zone_id),
        ]
    }
}

impl ExportRow for ReconciledBalance {
    fn export_row(&self) -> Vec<String> {
        let balance = self;
        vec![
            balance.id.uuid_string(),
            balance.reconciliation_id.uuid_string(),
            balance.account_id.uuid_string(),
            balance.currency.code.clone(),
            cell::amount(&balance.actual_e4),
            cell::amount(&balance.expected_e4),
            cell::amount(&balance.difference_e4),
            cell::plain(&balance.transaction_id),
            cell::bool(&balance.records_difference),
        ]
    }
}

impl ExportRow for PaymentCard {
    fn export_row(&self) -> Vec<String> {
        let card = self;
        vec![
            card.id.uuid_string(),
            card.account_id.uuid_string(),
            card.name.clone(),
            cell::joining(&card.aliases),
            card.sort.to_string(),
            cell::bool(&card.archived),
            cell::decimal(card.foreign.conversion_fee.as_ref().map(|v| v.decimal())),
            cell::decimal(card.foreign.atm_fee_percent.as_ref().map(|v| v.decimal())),
            cell::amount(card.foreign.atm_fee_fixed.as_ref().map(|v| &v.amount)),
            cell::plain(card.foreign.atm_fee_fixed.as_ref().map(|v| &v.currency.code)),
            cell::plain(&card.last4),
            cell::plain(&card.details),
            cell::month(&card.expires_on),
        ]
    }
}

impl ExportRow for Tag {
    fn export_row(&self) -> Vec<String> {
        let tag = self;
        vec![tag.id.uuid_string(), tag.name.clone(), cell::bool(&tag.archived), cell::instant(&tag.created_at)]
    }
}

impl ExportRow for PartTag {
    fn export_row(&self) -> Vec<String> {
        let link = self;
        vec![
            format!("{}:{}", link.part_id.uuid_string(), link.tag_id.uuid_string()),
            link.part_id.uuid_string(),
            link.tag_id.uuid_string(),
        ]
    }
}

impl ExportRow for Rule {
    fn export_row(&self) -> Vec<String> {
        let rule = self;
        vec![
            rule.id.uuid_string(),
            rule.name.clone(),
            rule.position.to_string(),
            cell::bool(&rule.enabled),
            rule.origin.raw_value().to_string(),
            RuleStorage::conditions_json(&rule.conditions),
            RuleStorage::actions_json(&rule.actions),
            cell::instant(&rule.created_at),
            cell::instant(&rule.updated_at),
        ]
    }
}

impl ExportRow for DayNote {
    fn export_row(&self) -> Vec<String> {
        let note = self;
        vec![
            note.id.uuid_string(),
            note.day.iso().clone(),
            note.text.clone(),
            cell::instant(&note.created_at),
            cell::instant(&note.updated_at),
        ]
    }
}

impl ExportRow for CashbackRule {
    fn export_row(&self) -> Vec<String> {
        let rule = self;
        vec![
            rule.id.uuid_string(),
            rule.account_id.uuid_string(),
            cell::plain(&rule.card_id),
            cell::plain(&rule.category_id),
            cell::month(&rule.month),
            cell::decimal(rule.percent.decimal()),
            cell::amount(&rule.monthly_cap_e4),
        ]
    }
}

impl ExportRow for BankCategoryMapping {
    fn export_row(&self) -> Vec<String> {
        let mapping = self;
        vec![
            mapping.id.uuid_string(),
            mapping.bank_id.uuid_string(),
            mapping.label.clone(),
            mapping.category_id.uuid_string(),
            mapping.include_codes.text(),
            mapping.exclude_codes.text(),
        ]
    }
}

impl ExportRow for CashbackOffer {
    fn export_row(&self) -> Vec<String> {
        let offer = self;
        vec![
            offer.id.uuid_string(),
            offer.account_id.uuid_string(),
            cell::plain(&offer.card_id),
            offer.month.iso().clone(),
            offer.label.clone(),
            cell::decimal(offer.percent.decimal()),
            cell::bool(&offer.chosen),
        ]
    }
}

impl ExportRow for Bank {
    fn export_row(&self) -> Vec<String> {
        let bank = self;
        vec![bank.id.uuid_string(), bank.name.clone(), bank.sort.to_string(), cell::bool(&bank.archived)]
    }
}

impl ExportRow for Asset {
    fn export_row(&self) -> Vec<String> {
        let asset = self;
        vec![
            asset.id.uuid_string(),
            asset.name.clone(),
            asset.kind.raw_value().to_string(),
            asset.currency.code.clone(),
            cell::plain(&asset.note),
            cell::day(&asset.disposed_on),
            asset.sort.to_string(),
            cell::day(&asset.purchased_on),
            cell::amount(&asset.purchase_price_e4),
        ]
    }
}

impl ExportRow for AssetValuation {
    fn export_row(&self) -> Vec<String> {
        let valuation = self;
        vec![
            valuation.id.uuid_string(),
            valuation.asset_id.uuid_string(),
            cell::day(&valuation.day),
            cell::amount(&valuation.value_e4),
            cell::plain(&valuation.note),
        ]
    }
}

impl ExportRow for DebtInstalmentStep {
    fn export_row(&self) -> Vec<String> {
        let step = self;
        vec![
            step.id.uuid_string(),
            step.debt_id.uuid_string(),
            step.from_index.to_string(),
            cell::amount(&step.amount_e4),
            cell::day(&step.due_on),
        ]
    }
}

impl ExportRow for UtilityMeter {
    fn export_row(&self) -> Vec<String> {
        let meter = self;
        vec![
            meter.id.uuid_string(),
            meter.name.clone(),
            meter.kind_key.clone(),
            meter.unit.clone(),
            cell::amount(&meter.tariff_e4),
            meter.currency.code.clone(),
            cell::plain(meter.submit_from),
            cell::plain(meter.submit_to),
            cell::plain(&meter.provider),
            cell::plain(&meter.scheduled_payment_id),
            cell::bool(&meter.archived),
            meter.sort.to_string(),
            cell::plain(&meter.note),
        ]
    }
}

impl ExportRow for UtilityReading {
    fn export_row(&self) -> Vec<String> {
        let reading = self;
        vec![
            reading.id.uuid_string(),
            reading.meter_id.uuid_string(),
            reading.day.iso().clone(),
            cell::amount(&reading.value_e4),
            cell::bool(&reading.restart),
            cell::amount(&reading.tariff_e4),
            cell::instant(&reading.submitted_at),
            cell::instant(&reading.recorded_at),
        ]
    }
}

/// A list of a challenge as the column of `challenges` keeps it: a JSON array of strings, slashes
/// not escaped (`ChallengeBook.storedList` of the Swift core).
pub fn challenge_list(values: &[String]) -> String {
    serde_json::to_string(values).unwrap_or_else(|_| "[]".to_string())
}

/// The row of a challenge; `sort` is its place in the book (`ExportTables.row(_:sort:)` of the
/// Swift core).
pub fn challenge_row(challenge: &Challenge, sort: i64) -> Vec<String> {
    let ids = |values: &[Uuid]| challenge_list(&values.iter().map(|v| v.uuid_string()).collect::<Vec<_>>());
    vec![
        challenge.id.uuid_string(),
        challenge.title.clone(),
        challenge.kind_text.clone(),
        challenge.start.iso(),
        challenge.end.iso(),
        ids(&challenge.category_ids),
        challenge_list(&challenge.keywords),
        cell::amount(&challenge.limit),
        cell::amount(&challenge.baseline),
        ids(&challenge.known_subscription_ids),
        cell::day(&challenge.stopped_on),
        challenge.created_on.iso(),
        sort.to_string(),
    ]
}

impl ExportRow for UtilityBill {
    fn export_row(&self) -> Vec<String> {
        let bill = self;
        vec![
            bill.id.uuid_string(),
            bill.provider.clone(),
            bill.period.iso().clone(),
            cell::amount(&bill.total_e4),
            bill.currency.code.clone(),
            cell::day(&bill.pay_by),
            cell::plain(&bill.transaction_id),
            cell::plain(&bill.scheduled_payment_id),
            cell::plain(&bill.note),
            cell::instant(&bill.recorded_at),
        ]
    }
}

impl ExportRow for ExpectedIncomeDue {
    fn export_row(&self) -> Vec<String> {
        let due = self;
        vec![
            due.id.uuid_string(),
            due.expected_income_id.uuid_string(),
            due.due.iso().clone(),
            cell::day(&due.moved_to),
        ]
    }
}

impl ExportRow for UtilityCharge {
    fn export_row(&self) -> Vec<String> {
        let charge = self;
        vec![
            charge.id.uuid_string(),
            charge.bill_id.uuid_string(),
            charge.service.clone(),
            cell::amount(&charge.amount_e4),
            cell::amount(&charge.quantity_e4),
            cell::amount(&charge.tariff_e4),
            cell::plain(&charge.meter_id),
            charge.sort.to_string(),
        ]
    }
}

impl ExportRow for ThingValuation {
    fn export_row(&self) -> Vec<String> {
        let value = self;
        vec![
            value.id.uuid_string(),
            value.owner.raw_value().to_string(),
            value.owner_id.uuid_string(),
            value.day.iso().clone(),
            cell::amount(&value.amount_e4),
            value.currency.code.clone(),
            cell::plain(&value.note),
            cell::instant(&value.recorded_at),
        ]
    }
}

impl ExportRow for CreditStatementOverride {
    fn export_row(&self) -> Vec<String> {
        let statement = self;
        vec![
            statement.id.uuid_string(),
            statement.account_id.uuid_string(),
            cell::day(&statement.closes_on),
            cell::amount(&statement.minimum_e4),
            cell::day(&statement.due),
        ]
    }
}

impl ExportRow for DebtCost {
    fn export_row(&self) -> Vec<String> {
        let cost = self;
        vec![
            cost.id.uuid_string(),
            cost.debt_id.uuid_string(),
            cost.kind.raw_value().to_string(),
            cell::plain(&cost.name),
            cell::amount(&cost.amount_e4),
            cost.every.raw_value().to_string(),
            cell::day(&cost.day),
            cell::bool(&cost.in_loan),
            cell::plain(&cost.transaction_id),
            cost.sort.to_string(),
        ]
    }
}

impl ExportRow for CustomCurrency {
    fn export_row(&self) -> Vec<String> {
        let currency = self;
        vec![
            currency.code.code.clone(),
            currency.name.clone(),
            cell::plain(&currency.symbol),
            currency.fraction_digits.to_string(),
            cell::bool(&currency.archived),
            currency.sort.to_string(),
            cell::plain(currency.rate_source.as_ref().map(|v| v.raw_value())),
            cell::plain(&currency.coin_id),
        ]
    }
}

impl ExportRow for BankConditions {
    fn export_row(&self) -> Vec<String> {
        let conditions = self;
        vec![
            conditions.id.uuid_string(),
            conditions.account_id.uuid_string(),
            cell::plain(&conditions.card_id),
            conditions.currency.code.clone(),
            cell::amount(&conditions.free_cash_e4),
            cell::amount(&conditions.free_sbp_e4),
            cell::amount(&conditions.free_interbank_e4),
            cell::amount(&conditions.service_free_spend_e4),
            cell::amount(&conditions.service_free_balance_e4),
            cell::amount(&conditions.min_balance_e4),
            cell::plain(&conditions.note),
            cell::amount(&conditions.no_card_fee_e4),
        ]
    }
}

impl ExportRow for AttachedFile {
    fn export_row(&self) -> Vec<String> {
        let attachment = self;
        vec![
            attachment.id.uuid_string(),
            attachment.owner_kind.raw_value().to_string(),
            attachment.owner_id.uuid_string(),
            attachment.content_hash.clone(),
            attachment.file_name.clone(),
            attachment.byte_size.to_string(),
            cell::plain(&attachment.media_type),
            attachment.kind.raw_value().to_string(),
            cell::instant(&attachment.added_at),
            cell::instant(&attachment.trashed_at),
            cell::bool(&attachment.keep_forever),
            cell::plain(&attachment.note),
        ]
    }
}

impl ExportRow for Wish {
    fn export_row(&self) -> Vec<String> {
        let wish = self;
        vec![
            wish.id.uuid_string(),
            wish.name.clone(),
            cell::amount(&wish.price_e4),
            wish.currency.code.clone(),
            wish.priority.to_string(),
            cell::plain(&wish.url),
            cell::plain(&wish.note),
            wish.created_on.iso().clone(),
            cell::plain(&wish.bought_transaction_id),
            cell::amount(&wish.expected_e4),
            cell::bool(&wish.archived),
            wish.sort.to_string(),
            cell::plain(&wish.image_url),
        ]
    }
}

impl ExportRow for WishPrice {
    fn export_row(&self) -> Vec<String> {
        let price = self;
        vec![
            price.id.uuid_string(),
            price.wish_id.uuid_string(),
            price.on_date.iso().clone(),
            cell::amount(&price.price_e4),
        ]
    }
}

impl ExportRow for ShoppingItem {
    fn export_row(&self) -> Vec<String> {
        let item = self;
        vec![
            item.id.uuid_string(),
            item.name.clone(),
            cell::plain(&item.note),
            cell::bool(&item.done),
            item.created_on.iso().clone(),
            item.sort.to_string(),
        ]
    }
}

impl ExportRow for HabitBadge {
    fn export_row(&self) -> Vec<String> {
        let badge = self;
        vec![
            badge.key(),
            badge.kind_text.clone(),
            badge.period.clone(),
            badge.earned_on.iso().clone(),
            cell::instant(&badge.earned_at),
        ]
    }
}

impl ExportRow for OwnedItem {
    fn export_row(&self) -> Vec<String> {
        let item = self;
        vec![
            item.id.uuid_string(),
            item.name.clone(),
            cell::day(&item.bought_on),
            cell::amount(&item.price_e4),
            item.currency.code.clone(),
            cell::plain(&item.tag_id),
            cell::day(&item.sold_on),
            cell::plain(&item.sale_transaction_id),
            cell::plain(&item.note),
            cell::bool(&item.archived),
        ]
    }
}

impl ExportRow for DepositOffer {
    fn export_row(&self) -> Vec<String> {
        let offer = self;
        vec![
            offer.id.uuid_string(),
            offer.bank_name.clone(),
            cell::decimal(&offer.rate_percent),
            cell::plain(&offer.term_months),
            cell::amount(&offer.min_amount_e4),
            cell::amount(&offer.max_amount_e4),
            cell::bool(&offer.new_client_only),
            cell::bool(&offer.needs_subscription),
            cell::bool(&offer.topup),
            cell::day(&offer.rate_on),
            cell::plain(&offer.note),
            cell::bool(&offer.archived),
        ]
    }
}

impl ExportRow for NoSpendDay {
    fn export_row(&self) -> Vec<String> {
        vec![self.day.iso(), cell::instant(self.marked_at)]
    }
}
