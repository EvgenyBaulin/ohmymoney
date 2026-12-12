//! ExportTables describes the 61 files of the export.
#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};

use core_csv::export_tables::*;

fn prefix(columns: &[&'static str], n: usize) -> Vec<&'static str> {
    columns[..n.min(columns.len())].to_vec()
}

fn suffix(columns: impl AsRef<[&'static str]>, n: usize) -> Vec<&'static str> {
    let columns = columns.as_ref();
    columns[columns.len().saturating_sub(n)..].to_vec()
}

fn drop_last(columns: &[&'static str], n: usize) -> Vec<&'static str> {
    columns[..columns.len().saturating_sub(n)].to_vec()
}

/// The file names of the export, in their one fixed order.
const SPECIFIED_FILE_NAMES: &[&str] = &[
    "transactions.csv",
    "transaction_parts.csv",
    "reimbursement_links.csv",
    "people.csv",
    "payment_methods.csv",
    "places.csv",
    "events.csv",
    "categories.csv",
    "templates.csv",
    "scheduled_payments.csv",
    "subscription_prices.csv",
    "expected_income.csv",
    "budgets.csv",
    "goals.csv",
    "debts.csv",
    "debt_entries.csv",
    "reconciliations.csv",
    "rates.csv",
    "account_groups.csv",
    "transfers.csv",
    "reconciliation_balances.csv",
    "cards.csv",
    "cashback_rules.csv",
    "banks.csv",
    "assets.csv",
    "asset_valuations.csv",
    "debt_instalments.csv",
    "debt_costs.csv",
    "allocation_rules.csv",
    "custom_currencies.csv",
    "settings.csv",
    "tags.csv",
    "part_tags.csv",
    "rules.csv",
    "day_notes.csv",
    "budget_month_exceptions.csv",
    "event_budget_items.csv",
    "event_templates.csv",
    "subscription_terms.csv",
    "subscription_usage.csv",
    "subscription_users.csv",
    "subscription_keep_groups.csv",
    "bank_conditions.csv",
    "deposit_offers.csv",
    "attachments.csv",
    "wishes.csv",
    "wish_prices.csv",
    "shopping_items.csv",
    "owned_items.csv",
    "habit_badges.csv",
    "no_spend_days.csv",
    "bank_cashback_categories.csv",
    "cashback_offers.csv",
    "credit_statements.csv",
    "thing_valuations.csv",
    "utility_meters.csv",
    "utility_readings.csv",
    "utility_bills.csv",
    "utility_charges.csv",
    "expected_income_dues.csv",
    "challenges.csv",
];

fn file_names() -> Vec<&'static str> {
    ALL.iter().map(|t| t.file_name).collect()
}

#[test]
fn theFortyFiveFilesInTheirOrder() {
    assert_eq!(ALL.len(), 61);
    assert_eq!(file_names(), SPECIFIED_FILE_NAMES);
    let middle: Vec<ExportTable> = ALL[..ALL.len() - 10][ALL.len() - 10 - 30..].to_vec();
    assert_eq!(
        middle,
        [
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
        ]
    );
}

/// The credits and the allocation of income brought five files at the end and their columns at
/// the end of the accounts, the categories, the goals, the debts, their journal and the transfers:
/// an older reader still finds its columns where they were.
#[test]
fn theColumnsOfTheCreditsComeLast() {
    assert_eq!(DEBT_INSTALMENTS.columns, ["id", "debt_id", "from_index", "amount", "due_on",]);
    assert_eq!(
        DEBT_COSTS.columns,
        ["id", "debt_id", "kind", "name", "amount", "every", "day", "in_loan", "transaction_id", "sort",]
    );
    assert_eq!(
        ALLOCATION_RULES.columns,
        ["id", "target", "goal_id", "payment_method_id", "mode", "percent", "amount", "currency", "sort", "active",]
    );
    assert_eq!(
        CUSTOM_CURRENCIES.columns,
        ["code", "name", "symbol", "fraction_digits", "archived", "sort", "rate_source", "coin_id",]
    );
    assert_eq!(SETTINGS.columns, ["key", "value"]);
    assert_eq!(
        suffix(drop_last(PAYMENT_METHODS.columns, 15), 16),
        [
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
        ]
    );
    assert_eq!(
        suffix(drop_last(PAYMENT_METHODS.columns, 10), 5),
        [
            "cashback_monthly_cap",
            "cashback_choice_day",
            "borrowed",
            "borrowed_person_id",
            "borrowed_income_category_id",
        ]
    );
    // the piggy bank came next, then the kind of tax deduction; the scope of the points goes last.
    assert_eq!(drop_last(PAYMENT_METHODS.columns, 2).last().copied(), Some("tax_deduction"));
    assert_eq!(suffix(PAYMENT_METHODS.columns, 2), ["points_scope_place_id", "points_scope_category_id"]);
    assert_eq!(
        suffix(drop_last(PAYMENT_METHODS.columns, 3), 7),
        [
            "interest_base",
            "interest_next_rate",
            "interest_next_rate_on",
            "points_burn_on",
            "points_burn",
            "digital_ruble",
            "piggy",
        ]
    );
    assert_eq!(
        suffix(CATEGORIES.columns, 8),
        ["essential", "tax_rate", "tax_npd", "basket", "name_en", "name_en_source", "icon", "color",]
    );
    assert_eq!(
        suffix(GOALS.columns, 5),
        ["plan_start_month", "account_id", "transfer_on_contribution", "sort", "why_note",]
    );
    assert_eq!(
        suffix(drop_last(DEBTS.columns, 6), 14),
        [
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
        ]
    );
    assert_eq!(suffix(drop_last(DEBTS.columns, 3), 3), ["pause_from", "pause_to", "pause_kind",]);
    assert_eq!(drop_last(DEBTS.columns, 2).last().copied(), Some("tax_deduction"));
    assert_eq!(suffix(DEBTS.columns, 2), ["opened_on", "original_amount"]);
    assert_eq!(suffix(TRANSACTION_PARTS.columns, 2), ["refund_of_part_id", "tax_deduction",]);
    assert_eq!(suffix(DEBT_ENTRIES.columns, 2), ["tranche", "prepay"]);
    assert_eq!(suffix(drop_last(TRANSFERS.columns, 1), 3), ["updated_at", "external_id", "arrived_at",]);
    assert_eq!(TRANSFERS.columns.last().copied(), Some("time_zone"));
    assert_eq!(RECONCILIATIONS.columns.last().copied(), Some("time_zone"));
}

/// The capital brought two files at the end and one column at the end of the accounts and of the
/// categories.
#[test]
fn theColumnsOfTheCapitalComeLast() {
    assert_eq!(
        ASSETS.columns,
        ["id", "name", "kind", "currency", "note", "disposed_on", "sort", "purchased_on", "purchase_price",]
    );
    assert_eq!(ASSET_VALUATIONS.columns, ["id", "asset_id", "day", "value", "note"]);
    assert_eq!(PAYMENT_METHODS.columns[22], "cushion");
    assert_eq!(
        prefix(CATEGORIES.columns, 9),
        ["id", "parent_id", "kind", "name", "sort", "archived", "quality", "system_role", "essential",]
    );
}

/// Every column a later schema brought goes after every column an older export had.
#[test]
fn everyNewColumnIsLast() {
    assert_eq!(
        TRANSACTIONS.columns,
        [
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
        ]
    );
    assert_eq!(
        SCHEDULED_PAYMENTS.columns,
        [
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
        ]
    );
    assert_eq!(
        EXPECTED_INCOME.columns,
        [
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
        ]
    );
    assert_eq!(
        prefix(GOALS.columns, 9),
        [
            "id",
            "name",
            "target",
            "target_date",
            "monthly_plan",
            "subcategory_id",
            "archived",
            "currency",
            "plan_start_month",
        ]
    );
    assert_eq!(
        prefix(DEBTS.columns, 21),
        [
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
        ]
    );
    assert_eq!(
        RECONCILIATIONS.columns,
        [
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
        ]
    );
    assert_eq!(
        RECONCILIATION_BALANCES.columns,
        [
            "id",
            "reconciliation_id",
            "payment_method_id",
            "currency",
            "actual",
            "expected",
            "difference",
            "transaction_id",
            "records_difference",
        ]
    );
    assert_eq!(
        CARDS.columns,
        [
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
        ]
    );
    assert_eq!(
        CASHBACK_RULES.columns,
        ["id", "payment_method_id", "card_id", "category_id", "month", "percent", "monthly_cap",]
    );
    assert_eq!(BANKS.columns, ["id", "name", "sort", "archived"]);
    assert_eq!(
        prefix(PAYMENT_METHODS.columns, 23),
        [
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
        ]
    );
}

/// A column added later goes after every column an older export had, and a new file goes at the end.
#[test]
fn theColumnsTheAccountsBroughtComeLast() {
    let added: [(ExportTable, &[&str]); 7] = [
        (TRANSACTIONS, &["account_currency", "account_amount"]),
        (TRANSACTION_PARTS, &["refund_of_part_id"]),
        (PAYMENT_METHODS, &["group_id", "sort", "other_currencies"]),
        (TEMPLATES, &["archived"]),
        (GOALS, &["currency"]),
        (DEBT_ENTRIES, &["payment_method_id", "occurred_at", "account_currency", "account_amount"]),
        (RECONCILIATIONS, &["kind"]),
    ];
    // The columns each file had before the cards came: the accounts' ones last among them.
    let before: BTreeMap<&str, usize> = [
        ("transactions.csv", 24),
        ("transaction_parts.csv", 17),
        ("payment_methods.csv", 10),
        ("templates.csv", 8),
        ("goals.csv", 8),
        ("debt_entries.csv", 15),
        ("reconciliations.csv", 9),
    ]
    .into_iter()
    .collect();
    for (table, columns) in added {
        let older = prefix(table.columns, before.get(table.file_name).copied().unwrap_or(0));
        assert_eq!(suffix(&older, columns.len()), columns, "{}", table.file_name);
    }
    assert_eq!(TRANSACTIONS.columns.len(), 47);
    assert_eq!(TRANSACTION_PARTS.columns.len(), 18);
    assert_eq!(PAYMENT_METHODS.columns.len(), 53);
    assert_eq!(TEMPLATES.columns.len(), 8);
    assert_eq!(GOALS.columns.len(), 13);
    assert_eq!(DEBT_ENTRIES.columns.len(), 18);
    assert_eq!(RECONCILIATIONS.columns.len(), 11);
    assert_eq!(ACCOUNT_GROUPS.columns, ["id", "name", "in_summary", "sort", "archived"]);
    assert_eq!(
        prefix(TRANSFERS.columns, 11),
        [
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
        ]
    );
    assert_eq!(
        prefix(RECONCILIATION_BALANCES.columns, 8),
        [
            "id",
            "reconciliation_id",
            "payment_method_id",
            "currency",
            "actual",
            "expected",
            "difference",
            "transaction_id"
        ]
    );
}

#[test]
fn fileNamesMatchTheSpecInOrder() {
    assert_eq!(file_names(), SPECIFIED_FILE_NAMES);
}

#[test]
fn everyTableHasAtLeastOneColumn() {
    for table in ALL {
        assert!(!table.columns.is_empty(), "{} has no columns", table.file_name);
    }
}

#[test]
fn everyTableHasUniqueColumnNames() {
    for table in ALL {
        let unique: BTreeSet<&str> = table.columns.iter().copied().collect();
        assert_eq!(unique.len(), table.columns.len(), "{} repeats a column name", table.file_name);
    }
}

#[test]
fn columnNamesAreSnakeCaseWithNoBlanks() {
    for table in ALL {
        for column in table.columns {
            assert!(!column.is_empty());
            assert_eq!(*column, column.to_lowercase(), "{}.{} is not lowercase", table.file_name, column);
            assert!(!column.contains(' '), "{}.{} contains a space", table.file_name, column);
        }
    }
}

#[test]
fn fileNamesAreUnique() {
    let names = file_names();
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len());
}
