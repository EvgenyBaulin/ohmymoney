import AppCore
import CoreKit
import Foundation
import GRDB
import Testing

@testable import AppDatabase

// Synthetic data only.

/// A second statement that finds a held line posted changes its status
/// (`import_status_changes`, schema 36): the change is no edit of the owner, so undoing the first
/// statement still takes the line away, and undoing the second puts the status back — one step of
/// ⌘Z each, and ⌘Z of that brings the status again.
@Suite("Statuses a statement changed")
struct ImportStatusChangesTests {
  static let account = "36363636-1111-4000-8000-000000000001"
  static let first = "36363636-1111-4000-8000-0000000000F1"
  static let second = "36363636-1111-4000-8000-0000000000F2"
  static let line = UUID(uuidString: "36363636-1111-4000-8000-0000000000A1")!
  static let part = UUID(uuidString: "36363636-1111-4000-8000-0000000000A2")!
  static let made = "2026-10-01 10:00:00.000"
  static let posted = DateOnly(year: 2026, month: 10, day: 3)

  /// An account, two statements and the line the first loaded «в обработке».
  static let seed = """
    INSERT INTO payment_methods (id, name, kind, is_default, archived)
      VALUES ('\(account)', 'Card', 'card', 1, 0);
    INSERT INTO import_batches (id, source_file_name, imported_at)
      VALUES ('\(first)', 'first.csv', '\(made)'), ('\(second)', 'second.csv', '\(made)');
    INSERT INTO transactions (id, kind, occurred_at, amount_e4, amount_rub_e4,
        payment_method_id, source, bank_status, dedup_key, import_batch_id, created_at,
        updated_at)
      VALUES ('\(line.uuidString)', 'expense', '\(made)', 2500000, 2500000, '\(account)',
        'statement', 'pending', 'v1:1', '\(first)', '\(made)', '\(made)');
    INSERT INTO transaction_parts (id, transaction_id, amount_e4, amount_rub_e4)
      VALUES ('\(part.uuidString)', '\(line.uuidString)', 2500000, 2500000);
    """

  private static func stack() throws -> DatabaseStack {
    let stack = try TestSupport.makeStack()
    try stack.writer.write { db in try db.execute(sql: seed) }
    return stack
  }

  private static func status(_ stack: DatabaseStack) throws -> (String?, String?) {
    try stack.writer.read { db in
      let row = try #require(
        try Row.fetchOne(
          db, sql: "SELECT bank_status, posted_on FROM transactions WHERE id = ?",
          arguments: [line.uuidString]))
      return (row["bank_status"], row["posted_on"])
    }
  }

  private static func upgrade(_ stack: DatabaseStack) throws -> [StatementStatusWrite] {
    try StatementImportRepository(writer: stack.writer).apply(
      [
        StatementStatusWrite(
          operationId: line, status: .posted, postedOn: posted, importBatchId: second)
      ], at: Date(timeIntervalSince1970: 1_791_000_000))
  }

  @Test func theBanksChangeIsNoEditOfTheOwner() throws {
    let stack = try Self.stack()
    let imports = StatementImportRepository(writer: stack.writer)
    _ = try Self.upgrade(stack)
    #expect(try Self.status(stack) == ("posted", "2026-10-03"))
    let rows = try imports.operations(ofImport: Self.first)
    #expect(rows.map(\.operationId) == [Self.line])
    #expect(rows.first?.touched == false, "a later statement posting the line is no edit")
    let change = try #require(
      try stack.writer.read { db in
        try Row.fetchOne(db, sql: "SELECT * FROM import_status_changes")
      })
    #expect((change["import_batch_id"] as String?) == Self.second)
    #expect((change["status_before"] as String?) == "pending")
    #expect((change["status_after"] as String?) == "posted")
    #expect((change["posted_on_before"] as String?) == nil)
    #expect((change["posted_on_after"] as String?) == "2026-10-03")
    // The owner's own edit afterwards is one.
    try stack.writer.write { db in
      try db.execute(
        sql: "UPDATE transactions SET note = 'mine', updated_at = '2027-01-01 00:00:00.000'")
    }
    #expect(try imports.operations(ofImport: Self.first).first?.touched == true)
  }

  @Test func anOwnersEditBeforeTheBanksUpgradeSurvivesUndoingTheFirstImport() throws {
    let stack = try Self.stack()
    let imports = StatementImportRepository(writer: stack.writer)
    try stack.writer.write { db in
      try db.execute(
        sql: "UPDATE transactions SET note = 'my comment', updated_at = '2026-10-02 12:00:00.000'")
    }
    _ = try Self.upgrade(stack)
    #expect(try imports.operations(ofImport: Self.first).first?.touched == true)
    let untouched = try imports.operations(ofImport: Self.first).filter { !$0.touched }
    _ = try TransactionRepository(writer: stack.writer).softDelete(
      ids: untouched.map(\.operationId), undoingImport: Self.first)
    let row = try #require(
      try stack.writer.read { db in
        try Row.fetchOne(
          db, sql: "SELECT note, deleted_at FROM transactions WHERE id = ?",
          arguments: [Self.line.uuidString])
      })
    #expect((row["note"] as String?) == "my comment")
    #expect((row["deleted_at"] as String?) == nil)
    _ = try TransactionRepository(writer: stack.writer).softDelete(
      ids: [], undoingImport: Self.second)
    #expect(try imports.operations(ofImport: Self.first).first?.touched == true)
    _ = try TransactionRepository(writer: stack.writer).restore(
      ids: [], restoringImport: Self.second)
    #expect(try imports.operations(ofImport: Self.first).first?.touched == true)
  }

  @Test func anOwnersEditBeforeTheBanksUpgradeSurvivesItsUndoAndRedo() throws {
    let stack = try Self.stack()
    let imports = StatementImportRepository(writer: stack.writer)
    try stack.writer.write { db in
      try db.execute(
        sql: "UPDATE transactions SET note = 'my comment', updated_at = '2026-10-02 12:00:00.000'")
    }
    let before = try Self.upgrade(stack)
    let again = try imports.apply(before)
    #expect(try imports.operations(ofImport: Self.first).first?.touched == true)
    _ = try imports.apply(again)
    #expect(try imports.operations(ofImport: Self.first).first?.touched == true)
    #expect(try Self.status(stack) == ("posted", "2026-10-03"))
  }

  @Test func undoingTheSecondStatementPutsTheStatusBackAndItsUndoBringsItAgain() throws {
    let stack = try Self.stack()
    let imports = StatementImportRepository(writer: stack.writer)
    let operations = TransactionRepository(writer: stack.writer)
    _ = try Self.upgrade(stack)
    let undoAt = Date(timeIntervalSince1970: 1_792_000_000)
    _ = try operations.softDelete(ids: [], at: undoAt, undoingImport: Self.second)
    #expect(try Self.status(stack) == ("pending", nil))
    #expect(try imports.imports().first { $0.id == Self.second }?.isUndone == true)
    // Putting the status back is no edit either.
    #expect(try imports.operations(ofImport: Self.first).first?.touched == false)

    _ = try operations.restore(
      ids: [], at: Date(timeIntervalSince1970: 1_793_000_000), restoringImport: Self.second)
    #expect(try Self.status(stack) == ("posted", "2026-10-03"))
    #expect(try imports.operations(ofImport: Self.first).first?.touched == false)
  }

  @Test func aStatusChangedSinceIsNotPutBack() throws {
    let stack = try Self.stack()
    _ = try Self.upgrade(stack)
    try stack.writer.write { db in
      try db.execute(sql: "UPDATE transactions SET bank_status = 'declined'")
    }
    _ = try TransactionRepository(writer: stack.writer).softDelete(
      ids: [], undoingImport: Self.second)
    #expect(try Self.status(stack).0 == "declined")
  }

  @Test func undoingTheFirstStatementTakesThePostedLineAway() throws {
    let stack = try Self.stack()
    let imports = StatementImportRepository(writer: stack.writer)
    _ = try Self.upgrade(stack)
    let untouched = try imports.operations(ofImport: Self.first).filter { !$0.touched }
    let stamps = Dictionary(
      uniqueKeysWithValues: untouched.compactMap { row in
        row.updatedAt.map { (row.operationId, $0) }
      })
    _ = try TransactionRepository(writer: stack.writer).softDelete(
      ids: untouched.map(\.operationId), undoingImport: Self.first,
      choosing: { entries in
        entries.filter {
          $0.transaction.createdAt == $0.transaction.updatedAt
            || stamps[$0.transaction.id] == $0.transaction.updatedAt
        }.map(\.transaction.id)
      })
    let deleted = try stack.writer.read { db in
      try String.fetchOne(
        db, sql: "SELECT deleted_at FROM transactions WHERE id = ?",
        arguments: [Self.line.uuidString])
    }
    #expect(deleted != nil)
  }

  @Test func undoAndRedoOfTheChangeKeepItTheBanks() throws {
    let stack = try Self.stack()
    let imports = StatementImportRepository(writer: stack.writer)
    let before = try Self.upgrade(stack)
    #expect(before.first?.stamp == Self.made && before.first?.importBatchId == nil)
    // ⌘Z: the status and the moment go back, the remembered change goes.
    let again = try imports.apply(before)
    #expect(try Self.status(stack) == ("pending", nil))
    let left = try stack.writer.read { db in
      try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM import_status_changes")
    }
    #expect(left == 0)
    #expect(try imports.operations(ofImport: Self.first).first?.touched == false)
    // ⌘⇧Z: the change again, by the same import and at the same moment.
    #expect(again.first?.importBatchId == Self.second)
    _ = try imports.apply(again)
    #expect(try Self.status(stack) == ("posted", "2026-10-03"))
    #expect(try imports.operations(ofImport: Self.first).first?.touched == false)
  }

  @Test func theChangesTravelWithTheirImport() throws {
    let mac = try TestDevice("mac")
    let phone = try TestDevice("phone")
    let folder = InMemoryFolder()
    try mac.sql(Self.seed)
    _ = try Self.upgrade(mac.stack)
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    let count = try phone.stack.writer.read { db in
      try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM import_status_changes")
    }
    #expect(count == 1)
    #expect(
      try StatementImportRepository(writer: phone.stack.writer).operations(ofImport: Self.first)
        .first?.touched == false)
    #expect(try mac.books() == phone.books())
  }

  @Test func aChangeWithoutItsImportIsARepairableOrphan() throws {
    #expect(DatabaseCheck.repairableTables.contains("import_status_changes"))
  }
}
