import Foundation
import GRDB

/// The tables of the books that travel between devices, each with its primary key column. The rows of
/// `attachments` travel; the files they name do not: each device keeps its own folder of files, so a
/// row that arrives before its file reads as «not on this device».
///
/// Not followed, on purpose: `settings` (the settings of one device), `rates` (fetched again on
/// each device), `ml_models` and `category_feedback` (learned on each device), `identity_items`
/// (the numbers of the owner's own contracts and cards: the files of the exchange are not sealed)
/// and the bookkeeping of the exchange itself. A table is followed only if the triggers of
/// `Schema/0012_sync.sql` (and, for the tables added later, the migration that added them) write
/// for it; a test holds the two lists together.
public enum SyncTables {
  public static let followed: [String: String] = [
    "account_groups": "id", "allocation_rules": "id", "anomaly_dismissals": "id",
    "asset_valuations": "id", "assets": "id", "banks": "id", "budgets": "id", "cards": "id",
    "cashback_rules": "id", "categories": "id", "currencies": "code",
    "custom_currencies": "code", "debt_costs": "id", "debt_entries": "id",
    "debt_instalments": "id", "debts": "id", "events": "id", "expected_income": "id",
    "expected_income_links": "id", "goals": "id", "import_batches": "id",
    "import_mappings": "id", "payment_methods": "id", "people": "id", "places": "id",
    "reconciliation_balances": "id", "reconciliations": "id", "reimbursement_links": "id",
    "scenarios": "id", "scheduled_payments": "id", "subscription_prices": "id",
    "templates": "id", "transaction_parts": "id", "transactions": "id", "transfers": "id",
    "tags": "id", "part_tags": "id", "rules": "id", "day_notes": "id",
    "statement_profiles": "id", "saved_views": "id", "budget_month_exceptions": "id",
    "event_budget_items": "id", "event_templates": "id", "subscription_terms": "payment_id",
    "subscription_usage": "id", "subscription_users": "id", "subscription_keep_groups": "id",
    "bank_conditions": "id", "deposit_offers": "id", "attachments": "id", "week_answers": "week",
    "wishes": "id", "wish_prices": "id", "shopping_items": "id", "owned_items": "id",
    "habit_badges": "key", "no_spend_days": "day",
    "bank_cashback_categories": "id", "cashback_offers": "id", "credit_statements": "id",
    "utility_meters": "id", "utility_readings": "id", "utility_bills": "id",
    "utility_charges": "id",
    "thing_valuations": "id", "expected_income_dues": "id",
    "challenges": "id", "import_status_changes": "id",
  ]

  /// Tables that hold something of this device only — where the owner stands, not what he spent:
  /// never followed, never in the CSV, and emptied in the starting set a new device is given and
  /// in every copy made for another person. (A backup and the transfer archive carry the whole
  /// file, so a restore of one's own data brings them back.)
  public static let deviceLocal: [String] = ["place_marks"]

  /// The bookkeeping tables of the exchange: not part of the books, left out of every copy of
  /// them (the export, the transfer archive, the readable copy).
  public static let bookkeeping: [String] = [
    "sync_meta", "sync_outbox", "sync_heads", "sync_deferred", "sync_resolutions", "sync_state",
    "sync_history",
  ]
}

extension SyncTables {
  /// Empties the bookkeeping of the exchange in a copy of the database that leaves this device
  /// inside a transfer archive. What the exchange remembers (the versions held, the files
  /// applied, every old description in the history, the id of the device that wrote them) is
  /// this device's: a second device restoring the archive starts a journal of its own, as the
  /// starting set of a new device does. The books are not touched. Deleted rows are wiped from
  /// the free pages and the file is rebuilt.
  public static func stripBookkeeping(inCopyAt url: URL) throws {
    let queue = try DatabaseQueue(path: url.path)
    defer { try? queue.close() }
    try queue.writeWithoutTransaction { db in try db.execute(sql: "PRAGMA secure_delete = ON") }
    try queue.write { db in
      for table in bookkeeping where try db.tableExists(table) {
        try db.execute(sql: "DELETE FROM \(table)")
      }
    }
    try queue.writeWithoutTransaction { db in try db.execute(sql: "VACUUM") }
  }
}
