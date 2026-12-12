import CoreKit
import Foundation
import GRDB

/// The weekly check of the live database and its safe repair.
///
/// The check reads and never writes. It asks SQLite (`integrity_check`, the foreign keys) and
/// the rules the app keeps on top of it: the parts of an operation add up to its amount, a
/// reconciliation of accounts has its balances, a transfer joins two accounts. It does not
/// recompute the differences of reconciliations — they are caught up at every calculation.
///
/// The repair touches only rows that hold nothing of the owner's alone — a part with no
/// operation, a link with no part — and deletes them in one write. Anything that has money in it
/// is reported and left.
public enum DatabaseCheck {
  public enum Rule: String, Sendable, CaseIterable, Hashable, Codable {
    /// `PRAGMA integrity_check` did not say «ok».
    case sqliteIntegrity
    /// A row points at a row that is not there.
    case foreignKeys
    /// The parts of an operation do not add up to its amount, or it has none.
    case partsSum
    /// A reconciliation of accounts or an opening with no balances.
    case reconciliationWithoutBalances
    /// A transfer from an account to itself in one currency.
    case transferToItself
    /// A file of an operation, asset, debt or subscription that is no longer there: the row names
    /// an owner no row answers to. Only reported: the row is the owner's (a name, a note, the one
    /// pointer to the file), and it may wait for an owner that is still on its way from another
    /// device.
    case attachmentWithoutOwner
    /// A valuation of a thing whose asset or item is no longer there. Only reported, like a
    /// file: the owner may be on its way from another device.
    case valuationWithoutOwner
    /// A debt whose pause ends before it starts, or has one day only. Only reported: the app reads
    /// such a pause as none, and the owner fixes the days.
    case pauseOutOfOrder
    /// An account with an announced rate and no day it holds from (or the other way round). Only
    /// reported: the app reads the announcement as none until both are there.
    case nextRateIncomplete
    /// A row of a bank's table of cashback categories whose list of merchant codes does not
    /// read. Only reported: the app reads such a list as none — the label goes by category —
    /// and the owner types it again.
    case merchantCodesUnreadable
    /// A part, debt or account whose kind of tax deduction this build does not know for its
    /// table (a later build's value, a hand edit). Only reported: the app reads it as none —
    /// the money counts towards no deduction — and the owner marks it again. One finding per
    /// table.
    case taxDeductionUnknown
    /// An account whose points are scoped to a place or a category no row answers to (a hand
    /// edit, a row still on its way from another device). Only reported: the scope stays, so no
    /// purchase earns or spends those points until the row is there, and the owner picks the
    /// place or the category again.
    case pointsScopeWithoutRow
  }

  public struct Finding: Sendable, Hashable, Codable {
    public var rule: Rule
    /// The table the rows are in, when the rule is about one.
    public var table: String?
    public var count: Int
    /// What the repair would delete is exactly these rows.
    public var isRepairable: Bool
    /// The first few ids of the rows, for the report of the owner's own eyes. They hold no
    /// names and no amounts.
    public var ids: [String]

    public init(rule: Rule, table: String?, count: Int, isRepairable: Bool, ids: [String]) {
      self.rule = rule
      self.table = table
      self.count = count
      self.isRepairable = isRepairable
      self.ids = ids
    }
  }

  public struct Report: Sendable, Equatable, Codable {
    public var operations: Int
    public var accounts: Int
    public var findings: [Finding]

    public init(operations: Int, accounts: Int, findings: [Finding]) {
      self.operations = operations
      self.accounts = accounts
      self.findings = findings
    }

    public var isHealthy: Bool { findings.isEmpty }
    /// How many rows are wrong in all.
    public var problemCount: Int { findings.reduce(0) { $0 + $1.count } }
    public var repairableCount: Int {
      findings.filter(\.isRepairable).reduce(0) { $0 + $1.count }
    }
    public var hasRepairs: Bool { repairableCount > 0 }
  }

  /// The tables whose orphan rows are only join rows or the pieces of an operation that is
  /// not there: nothing the owner can see, and so safe to delete. An answer for a due of an
  /// income that is gone answers for nothing; so does a status an import changed on an operation
  /// or by an import that is gone (`import_status_changes`, schema 36).
  public static let repairableTables: [String] = [
    "transaction_parts", "reimbursement_links", "reconciliation_balances", "subscription_prices",
    "expected_income_links", "expected_income_dues", "import_status_changes",
  ]

  private static let idsShown = 5

  /// The attachment rows whose owner row is not there. `owner_id` names a row of the table the
  /// kind says, so no foreign key can see it.
  private static let attachmentsWithoutOwnerSQL = """
    SELECT a.id AS id FROM attachments a
    WHERE a.owner_kind IN ('transaction', 'asset', 'debt', 'subscription', 'wish', 'owned_item') AND NOT EXISTS (
      SELECT 1 FROM transactions o WHERE a.owner_kind = 'transaction' AND o.id = a.owner_id)
      AND NOT EXISTS (SELECT 1 FROM assets o WHERE a.owner_kind = 'asset' AND o.id = a.owner_id)
      AND NOT EXISTS (SELECT 1 FROM debts o WHERE a.owner_kind = 'debt' AND o.id = a.owner_id)
      AND NOT EXISTS (
        SELECT 1 FROM scheduled_payments o WHERE a.owner_kind = 'subscription' AND o.id = a.owner_id)
      AND NOT EXISTS (SELECT 1 FROM wishes o WHERE a.owner_kind = 'wish' AND o.id = a.owner_id)
      AND NOT EXISTS (SELECT 1 FROM owned_items o WHERE a.owner_kind = 'owned_item' AND o.id = a.owner_id)
    ORDER BY a.id
    """

  /// The valuations whose asset or item is not there (`owner_id` names a row of the table the
  /// kind says, so no foreign key can see it).
  private static let valuationsWithoutOwnerSQL = """
    SELECT v.id AS id FROM thing_valuations v
    WHERE v.owner_kind IN ('asset', 'owned_item')
      AND NOT EXISTS (SELECT 1 FROM assets o WHERE v.owner_kind = 'asset' AND o.id = v.owner_id)
      AND NOT EXISTS (
        SELECT 1 FROM owned_items o WHERE v.owner_kind = 'owned_item' AND o.id = v.owner_id)
    ORDER BY v.id
    """

  /// The debts whose pause has one day and not the other, or ends before it starts.
  private static let pausesOutOfOrderSQL = """
    SELECT id FROM debts
    WHERE (pause_from IS NULL) <> (pause_to IS NULL) OR pause_to < pause_from
    ORDER BY id
    """

  /// The accounts that announce a rate without the day it holds from, or a day without a rate.
  private static let incompleteNextRatesSQL = """
    SELECT id FROM payment_methods
    WHERE (interest_next_rate IS NULL) <> (interest_next_rate_on IS NULL)
    ORDER BY id
    """

  /// Checks the database. Reads only.
  public static func run(_ writer: any DatabaseReader) throws -> Report {
    try writer.read { db in try run(db) }
  }

  public static func run(_ db: Database) throws -> Report {
    var findings: [Finding] = []

    let integrity = try String.fetchAll(db, sql: "PRAGMA integrity_check")
    if integrity != ["ok"] {
      findings.append(
        Finding(
          rule: .sqliteIntegrity, table: nil, count: max(1, integrity.count), isRepairable: false,
          ids: []))
    }

    var byTable: [String: [Int64]] = [:]
    for row in try Row.fetchAll(db, sql: "PRAGMA foreign_key_check") {
      guard let table: String = row["table"], let rowid: Int64 = row["rowid"] else { continue }
      byTable[table, default: []].append(rowid)
    }
    for table in byTable.keys.sorted() {
      let rowids = byTable[table] ?? []
      findings.append(
        Finding(
          rule: .foreignKeys, table: table, count: rowids.count,
          isRepairable: repairableTables.contains(table),
          ids: rowids.prefix(idsShown).map { String($0) }))
    }

    // The parts are added in two columns — millions and the rest — because `SUM` of the amounts
    // themselves raises «integer overflow» on parts that add up beyond `Int64`. Compare the
    // quotient and remainder without multiplying the whole column back: with signed parts,
    // that intermediate product can overflow even when the exact total fits in `Int64`.
    let sums = try Row.fetchAll(
      db,
      sql: """
        SELECT t.id AS id FROM transactions t
        LEFT JOIN (SELECT transaction_id, SUM(amount_e4 / 1000000) AS whole,
                          SUM(amount_e4 % 1000000) AS rest, COUNT(*) AS parts
                   FROM transaction_parts GROUP BY transaction_id) p ON p.transaction_id = t.id
        WHERE t.deleted_at IS NULL
          AND (p.parts IS NULL
               OR p.whole <> t.amount_e4 / 1000000
                             + (t.amount_e4 % 1000000 - p.rest) / 1000000
               OR (t.amount_e4 % 1000000 - p.rest) % 1000000 <> 0)
        ORDER BY t.id
        """)
    if !sums.isEmpty {
      findings.append(
        Finding(
          rule: .partsSum, table: "transactions", count: sums.count, isRepairable: false,
          ids: sums.prefix(idsShown).map { $0["id"] }))
    }

    let bare = try Row.fetchAll(
      db,
      sql: """
        SELECT r.id AS id FROM reconciliations r
        WHERE r.kind IN ('accounts', 'opening')
          AND NOT EXISTS (SELECT 1 FROM reconciliation_balances b WHERE b.reconciliation_id = r.id)
        ORDER BY r.id
        """)
    if !bare.isEmpty {
      findings.append(
        Finding(
          rule: .reconciliationWithoutBalances, table: "reconciliations", count: bare.count,
          isRepairable: false, ids: bare.prefix(idsShown).map { $0["id"] }))
    }

    let selfTransfers = try Row.fetchAll(
      db,
      sql: """
        SELECT id FROM transfers
        WHERE from_payment_method_id = to_payment_method_id AND from_currency = to_currency
        ORDER BY id
        """)
    if !selfTransfers.isEmpty {
      findings.append(
        Finding(
          rule: .transferToItself, table: "transfers", count: selfTransfers.count,
          isRepairable: false, ids: selfTransfers.prefix(idsShown).map { $0["id"] }))
    }

    let lostFiles = try Row.fetchAll(db, sql: attachmentsWithoutOwnerSQL)
    if !lostFiles.isEmpty {
      findings.append(
        Finding(
          rule: .attachmentWithoutOwner, table: "attachments", count: lostFiles.count,
          isRepairable: false, ids: lostFiles.prefix(idsShown).map { $0["id"] }))
    }

    let lostValuations = try Row.fetchAll(db, sql: valuationsWithoutOwnerSQL)
    if !lostValuations.isEmpty {
      findings.append(
        Finding(
          rule: .valuationWithoutOwner, table: "thing_valuations", count: lostValuations.count,
          isRepairable: false, ids: lostValuations.prefix(idsShown).map { $0["id"] }))
    }

    let lostPauses = try Row.fetchAll(db, sql: pausesOutOfOrderSQL)
    if !lostPauses.isEmpty {
      findings.append(
        Finding(
          rule: .pauseOutOfOrder, table: "debts", count: lostPauses.count,
          isRepairable: false, ids: lostPauses.prefix(idsShown).map { $0["id"] }))
    }
    let lostRates = try Row.fetchAll(db, sql: incompleteNextRatesSQL)
    if !lostRates.isEmpty {
      findings.append(
        Finding(
          rule: .nextRateIncomplete, table: "payment_methods", count: lostRates.count,
          isRepairable: false, ids: lostRates.prefix(idsShown).map { $0["id"] }))
    }
    let unreadableCodes = try unreadableMerchantCodes(db)
    if !unreadableCodes.isEmpty {
      findings.append(
        Finding(
          rule: .merchantCodesUnreadable, table: "bank_cashback_categories",
          count: unreadableCodes.count, isRepairable: false,
          ids: Array(unreadableCodes.prefix(idsShown))))
    }

    for (table, kinds) in taxDeductionTables {
      // A copy of an older schema has no column yet: nothing to check there.
      guard try db.columns(in: table).contains(where: { $0.name == "tax_deduction" }) else {
        continue
      }
      let known = kinds.map { "'\($0.rawValue)'" }.joined(separator: ", ")
      let ids = try String.fetchAll(
        db,
        sql: """
          SELECT id FROM \(table) WHERE tax_deduction IS NOT NULL
            AND (typeof(tax_deduction) <> 'text' OR tax_deduction NOT IN (\(known)))
          ORDER BY id
          """)
      if !ids.isEmpty {
        findings.append(
          Finding(
            rule: .taxDeductionUnknown, table: table, count: ids.count, isRepairable: false,
            ids: Array(ids.prefix(idsShown))))
      }
    }

    // A copy of an older schema has no scope yet: nothing to check there.
    if try db.columns(in: "payment_methods").contains(where: {
      $0.name == "points_scope_category_id"
    }) {
      let ids = try String.fetchAll(
        db,
        sql: """
          SELECT id FROM payment_methods
          WHERE (points_scope_place_id IS NOT NULL
              AND points_scope_place_id NOT IN (SELECT id FROM places))
            OR (points_scope_category_id IS NOT NULL
              AND points_scope_category_id NOT IN (SELECT id FROM categories))
          ORDER BY id
          """)
      if !ids.isEmpty {
        findings.append(
          Finding(
            rule: .pointsScopeWithoutRow, table: "payment_methods", count: ids.count,
            isRepairable: false, ids: Array(ids.prefix(idsShown))))
      }
    }

    let operations =
      try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM transactions WHERE deleted_at IS NULL") ?? 0
    let accounts =
      try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM payment_methods WHERE archived = 0") ?? 0
    return Report(operations: operations, accounts: accounts, findings: findings)
  }

  /// The tables that carry a kind of tax deduction and the kinds each may hold.
  static let taxDeductionTables: [(String, [TaxDeductionKind])] = [
    ("transaction_parts", TaxDeductionKind.partKinds),
    ("debts", TaxDeductionKind.debtKinds),
    ("payment_methods", TaxDeductionKind.accountKinds),
  ]

  /// The rows of the banks' tables of cashback categories whose list of merchant codes does not
  /// read (`MerchantCodeList`), by id. SQL can not parse a list, so the rows that have one are
  /// read here; a database before the lists existed has none.
  private static func unreadableMerchantCodes(_ db: Database) throws -> [String] {
    let columns = Set(try db.columns(in: "bank_cashback_categories").map(\.name))
    guard columns.contains("include_mcc"), columns.contains("exclude_mcc") else { return [] }
    return try Row.fetchAll(
      db,
      sql: """
        SELECT id, include_mcc, exclude_mcc FROM bank_cashback_categories
        WHERE include_mcc IS NOT NULL OR exclude_mcc IS NOT NULL
        ORDER BY id
        """
    ).filter { row in
      !BankCategoryMapping.readsAsCodes(row["include_mcc"] as DatabaseValue?)
        || !BankCategoryMapping.readsAsCodes(row["exclude_mcc"] as DatabaseValue?)
    }.map { $0["id"] }
  }

  /// Deletes the rows of the repairable findings in one write, and returns how many went. A
  /// row that is not an orphan is never deleted: the rows are asked again inside the write.
  @discardableResult
  public static func repair(_ writer: any DatabaseWriter) throws -> Int {
    try writer.write { db in
      var removed = 0
      var byTable: [String: [Int64]] = [:]
      for row in try Row.fetchAll(db, sql: "PRAGMA foreign_key_check") {
        guard let table: String = row["table"], let rowid: Int64 = row["rowid"],
          repairableTables.contains(table)
        else { continue }
        byTable[table, default: []].append(rowid)
      }
      for (table, rowids) in byTable {
        for chunk in stride(from: 0, to: rowids.count, by: 500) {
          let part = rowids[chunk..<min(chunk + 500, rowids.count)]
          try db.execute(
            sql:
              "DELETE FROM \"\(table)\" WHERE rowid IN (\(databaseQuestionMarks(count: part.count)))",
            arguments: StatementArguments(Array(part)))
          removed += db.changesCount
        }
      }
      return removed
    }
  }
}

extension DatabaseStack {
  /// The check of this database (`DatabaseCheck.run`); reads only.
  public func checkDatabase() throws -> DatabaseCheck.Report {
    try DatabaseCheck.run(writer)
  }

  /// The repair of this database (`DatabaseCheck.repair`).
  @discardableResult
  public func repairDatabase() throws -> Int {
    try DatabaseCheck.repair(writer)
  }
}
