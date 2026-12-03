import Foundation
import GRDB
import Testing

@testable import AppDatabase

@Suite("Databases from released schemas open in the current build")
struct UpgradeFromReleasedSchemasTests {
  private static let releasedSchemas = [21, 30, 32, 34]

  private static let account = "A1000000-0000-4000-8000-000000000001"
  private static let secondAccount = "A1000000-0000-4000-8000-000000000002"
  private static let card = "A1000000-0000-4000-8000-000000000003"
  private static let category = "A1000000-0000-4000-8000-000000000004"
  private static let incomeCategory = "A1000000-0000-4000-8000-000000000005"
  private static let person = "A1000000-0000-4000-8000-000000000006"
  private static let goal = "A1000000-0000-4000-8000-000000000007"
  private static let debt = "A1000000-0000-4000-8000-000000000008"
  private static let transaction = "A1000000-0000-4000-8000-000000000009"
  private static let reimbursement = "A1000000-0000-4000-8000-000000000010"
  private static let part = "A1000000-0000-4000-8000-000000000011"
  private static let reimbursementPart = "A1000000-0000-4000-8000-000000000012"
  private static let transfer = "A1000000-0000-4000-8000-000000000013"
  private static let reconciliation = "A1000000-0000-4000-8000-000000000014"
  private static let reconciliationBalance = "A1000000-0000-4000-8000-000000000015"
  private static let debtEntry = "A1000000-0000-4000-8000-000000000016"
  private static let scheduledPayment = "A1000000-0000-4000-8000-000000000017"
  private static let expectedIncome = "A1000000-0000-4000-8000-000000000018"
  private static let attachment = "A1000000-0000-4000-8000-000000000019"

  @Test(arguments: releasedSchemas)
  func upgradingAReleasedSchemaPreservesItsBook(schemaVersion: Int) throws {
    let prefix = String(format: "%04d_", schemaVersion)
    let migration = try #require(
      TestSupport.migrationNames.first { $0.hasPrefix(prefix) })
    let url = Self.temporaryURL()
    defer { Self.removeDatabase(at: url) }

    let before: [String: TableContents]
    do {
      let legacy = try DatabaseStack(
        url: url, schema: FilteredSchemaSource(upTo: migration))
      try legacy.writer.write { db in try Self.seedBook(in: db) }
      before = try legacy.writer.read { db in try TestSupport.contents(db) }
      try legacy.close()
    }

    let stack = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? stack.close() }
    #expect(stack.applied.onDisk == TestSupport.migrationCount)
    #expect(stack.applied.applied == TestSupport.migrationCount - schemaVersion)

    try stack.writer.read { db in
      #expect(try String.fetchOne(db, sql: "PRAGMA integrity_check") == "ok")
      #expect(try Row.fetchAll(db, sql: "PRAGMA foreign_key_check").isEmpty)

      let after = try TestSupport.contents(db, columns: before.mapValues(\.columns))
      for (table, original) in before {
        #expect(after[table] == original, "\(table) changed from schema \(schemaVersion)")
        let oldColumns = Set(original.columns)
        for column in try db.columns(in: table) where !oldColumns.contains(column.name) {
          let quotedTable = Self.quoteIdentifier(table)
          let quotedColumn = Self.quoteIdentifier(column.name)
          let condition =
            if let defaultValue = column.defaultValueSQL {
              "\(quotedColumn) IS NOT \(defaultValue)"
            } else {
              "\(quotedColumn) IS NOT NULL"
            }
          let changed = try Int.fetchOne(
            db, sql: "SELECT COUNT(*) FROM \(quotedTable) WHERE \(condition)")
          #expect(changed == 0, "\(table).\(column.name) did not keep its schema default")
        }
      }

      #expect(try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM expected_income_dues") == 0)
      let openedOn = try String.fetchOne(
        db, sql: "SELECT opened_on FROM debts WHERE id = ?", arguments: [Self.debt])
      if schemaVersion < 32 {
        #expect(openedOn == nil)
      }
      let transferZone = try String.fetchOne(
        db, sql: "SELECT time_zone FROM transfers WHERE id = ?", arguments: [Self.transfer])
      let reconciliationZone = try String.fetchOne(
        db, sql: "SELECT time_zone FROM reconciliations WHERE id = ?",
        arguments: [Self.reconciliation])
      if schemaVersion < 33 {
        #expect(transferZone == nil)
        #expect(reconciliationZone == nil)
      } else {
        #expect(transferZone == "Europe/Moscow")
        #expect(reconciliationZone == "Europe/Moscow")
      }
    }
  }

  @Test func reopeningTheLatestSchemaChangesNothing() throws {
    let url = Self.temporaryURL()
    defer { Self.removeDatabase(at: url) }

    let original: [String: TableContents]
    do {
      let first = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
      try first.writer.write { db in try Self.seedBook(in: db) }
      original = try first.writer.read { db in try TestSupport.contents(db) }
      try first.close()
    }

    let reopened = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? reopened.close() }
    #expect(reopened.applied.applied == 0)
    #expect(try reopened.appliedMigrations() == TestSupport.migrationNames)
    #expect(try reopened.writer.read { db in try TestSupport.contents(db) } == original)
    #expect(try reopened.integrityCheckPassed())
  }

  /// Omitting columns introduced after a release lets SQLite apply their declared defaults.
  private static func seedBook(in db: Database) throws {
    try insert(
      "payment_methods", in: db,
      [
        ("id", text(account)), ("name", text("Everyday account")), ("kind", text("card")),
        ("currency", text("RUB")), ("is_default", "1"),
      ])
    try insert(
      "payment_methods", in: db,
      [
        ("id", text(secondAccount)), ("name", text("Savings account")), ("kind", text("account")),
        ("currency", text("RUB")),
      ])
    try insert(
      "cards", in: db,
      [
        ("id", text(card)), ("payment_method_id", text(account)), ("name", text("Blue card")),
      ])
    try insert(
      "categories", in: db,
      [
        ("id", text(category)), ("kind", text("expense")), ("name", text("Groceries")),
        ("quality", text("good")),
      ])
    try insert(
      "categories", in: db,
      [
        ("id", text(incomeCategory)), ("kind", text("income")), ("name", text("Salary")),
        ("quality", text("neutral")),
      ])
    try insert(
      "people", in: db,
      [
        ("id", text(person)), ("name", text("Synthetic friend")), ("relation", text("friend")),
      ])
    try insert(
      "goals", in: db,
      [
        ("id", text(goal)), ("name", text("Emergency fund")), ("target_e4", "1250000000"),
        ("monthly_plan_e4", "25000000"), ("currency", text("RUB")),
        ("plan_start_month", text("2026-01")),
      ])
    try insert(
      "debts", in: db,
      [
        ("id", text(debt)), ("direction", text("i_owe")), ("type", text("loan")),
        ("name", text("Synthetic home loan")), ("person_id", text(person)),
        ("currency", text("RUB")), ("interest_rate", text("8.5")),
        ("opened_on", text("2022-05-12")), ("original_amount_e4", "8500000000"),
      ])
    try insert(
      "transactions", in: db,
      [
        ("id", text(transaction)), ("kind", text("expense")),
        ("occurred_at", text("2026-04-03 19:30:00.000")), ("time_zone", text("Europe/Moscow")),
        ("currency", text("RUB")), ("amount_e4", "128450000"),
        ("amount_rub_e4", "128450000"), ("note", text("Synthetic grocery purchase")),
        ("payment_method_id", text(account)), ("card_id", text(card)),
        ("created_at", text("2026-04-03 19:30:00.000")),
        ("updated_at", text("2026-04-03 19:30:00.000")),
      ])
    try insert(
      "transaction_parts", in: db,
      [
        ("id", text(part)), ("transaction_id", text(transaction)),
        ("category_id", text(category)), ("amount_e4", "128450000"),
        ("amount_rub_e4", "128450000"), ("for_whom", text("friends")),
        ("for_person_id", text(person)), ("reimbursable", "1"),
        ("debtor_person_id", text(person)), ("reimbursement_status", text("expected")),
        ("note", text("Shared groceries")),
      ])
    try insert(
      "transactions", in: db,
      [
        ("id", text(reimbursement)), ("kind", text("reimbursement")),
        ("occurred_at", text("2026-04-10 09:15:00.000")), ("currency", text("RUB")),
        ("amount_e4", "25000000"), ("amount_rub_e4", "25000000"),
        ("note", text("Synthetic reimbursement")), ("payment_method_id", text(account)),
        ("card_id", text(card)), ("created_at", text("2026-04-10 09:15:00.000")),
        ("updated_at", text("2026-04-10 09:15:00.000")),
      ])
    try insert(
      "transaction_parts", in: db,
      [
        ("id", text(reimbursementPart)), ("transaction_id", text(reimbursement)),
        ("amount_e4", "25000000"), ("amount_rub_e4", "25000000"),
      ])
    try insert(
      "reimbursement_links", in: db,
      [
        ("id", text("A1000000-0000-4000-8000-000000000020")),
        ("reimbursement_tx_id", text(reimbursement)), ("part_id", text(part)),
        ("amount_e4", "25000000"),
      ])
    try insert(
      "transfers", in: db,
      [
        ("id", text(transfer)), ("occurred_at", text("2026-04-04 10:20:00.000")),
        ("time_zone", text("Europe/Moscow")), ("from_payment_method_id", text(account)),
        ("from_currency", text("RUB")), ("from_amount_e4", "50000000"),
        ("to_payment_method_id", text(secondAccount)), ("to_currency", text("RUB")),
        ("to_amount_e4", "50000000"), ("note", text("Synthetic savings transfer")),
        ("created_at", text("2026-04-04 10:20:00.000")),
        ("updated_at", text("2026-04-04 10:20:00.000")),
      ])
    try insert(
      "reconciliations", in: db,
      [
        ("id", text(reconciliation)), ("date", text("2026-04-30")),
        ("actual_total_rub_e4", "963950000"), ("kind", text("accounts")),
        ("reconciled_at", text("2026-04-30 20:00:00.000")),
        ("time_zone", text("Europe/Moscow")),
      ])
    try insert(
      "reconciliation_balances", in: db,
      [
        ("id", text(reconciliationBalance)), ("reconciliation_id", text(reconciliation)),
        ("payment_method_id", text(account)), ("currency", text("RUB")),
        ("actual_e4", "963950000"), ("expected_e4", "963950000"), ("difference_e4", "0"),
      ])
    try insert(
      "debt_entries", in: db,
      [
        ("id", text(debtEntry)), ("debt_id", text(debt)), ("date", text("2022-05-12")),
        ("amount_e4", "8500000000"), ("kind", text("borrowed")),
        ("payment_method_id", text(account)), ("occurred_at", text("2022-05-12 12:00:00.000")),
      ])
    try insert(
      "scheduled_payments", in: db,
      [
        ("id", text(scheduledPayment)), ("name", text("Shared monthly service")),
        ("kind", text("subscription")), ("amount_e4", "1299000"), ("currency", text("RUB")),
        ("category_id", text(category)), ("payment_method_id", text(account)),
        ("card_id", text(card)), ("for_whom", text("friends")), ("for_person_id", text(person)),
        ("reimbursable", "1"), ("debtor_person_id", text(person)),
        ("reimbursement_amount_e4", "649500"), ("reimbursement_currency", text("RUB")),
        ("freq", text("monthly")), ("day", "12"), ("next_date", text("2026-05-12")),
      ])
    try insert(
      "expected_income", in: db,
      [
        ("id", text(expectedIncome)), ("name", text("Synthetic salary")),
        ("category_id", text(incomeCategory)), ("kind", text("recurring")),
        ("total_e4", "420000000"), ("currency", text("RUB")),
        ("due_date", text("2026-04-25")), ("freq", text("monthly")), ("day", "25"),
        ("payment_method_id", text(account)),
      ])
    try insert(
      "settings", in: db,
      [
        ("key", text("app.language")), ("value", text("en")),
      ])
    try insert(
      "settings", in: db,
      [
        ("key", text("planning.monthBuffer")), ("value", text("12500000")),
      ])
    try insert(
      "attachments", in: db,
      [
        ("id", text(attachment)), ("owner_kind", text("transaction")),
        ("owner_id", text(transaction)), ("content_hash", text(String(repeating: "a", count: 64))),
        ("file_name", text("synthetic-receipt.jpg")), ("byte_size", "4096"),
        ("media_type", text("image/jpeg")), ("kind", text("receipt")),
        ("added_at", text("2026-04-03 19:31:00.000")), ("note", text("Synthetic attachment")),
      ])
  }

  private static func insert(
    _ table: String, in db: Database, _ fields: [(String, String)]
  )
    throws
  {
    let available = Set(try db.columns(in: table).map(\.name))
    let values = fields.filter { available.contains($0.0) }
    let names = values.map { quoteIdentifier($0.0) }.joined(separator: ", ")
    let expressions = values.map(\.1).joined(separator: ", ")
    try db.execute(sql: "INSERT INTO \(quoteIdentifier(table)) (\(names)) VALUES (\(expressions))")
  }

  private static func text(_ value: String) -> String {
    "'\(value.replacingOccurrences(of: "'", with: "''"))'"
  }

  private static func quoteIdentifier(_ value: String) -> String {
    "\"\(value.replacingOccurrences(of: "\"", with: "\"\""))\""
  }

  private static func temporaryURL() -> URL {
    FileManager.default.temporaryDirectory
      .appendingPathComponent("ohmymoney-upgrade-\(UUID().uuidString).sqlite")
  }

  private static func removeDatabase(at url: URL) {
    for suffix in ["", "-wal", "-shm", "-journal"] {
      try? FileManager.default.removeItem(atPath: url.path + suffix)
    }
  }
}
