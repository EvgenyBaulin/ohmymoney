import CoreAnalytics
import CoreKit
import Foundation
import GRDB

/// What a copy would hold, counted on the live database without making the copy: the sentence
/// «Войдёт: N операций, M переводов» of the dialog, and the rows behind the numbers «не вошло».
public struct ExportCopyCounts: Equatable, Sendable {
  public var operations: Int
  public var transfers: Int
  public var accounts: Int
  public var operationsLeftOut: Int
  public var transfersLeftOut: Int
  /// Accounts the owner hid (all of them, whether they go into the copy or not).
  public var hiddenAccounts: Int
  /// Planned payments, expected incomes, debt entries and goals tied to a hidden account that
  /// the copy leaves out with it.
  public var plansLeftOut: Int
  /// The same rows by kind, for the line «Убрано: …» before the copy is saved.
  public var hiddenPlans: HiddenPlansLeftOut
  /// Accounts that stay in the copy but lose a link to a hidden one (the account of points or of
  /// interest): «Останутся без счёта».
  public var staysWithoutAccount: Int
  /// Rows of attached files whose operations stay in the copy.
  public var attachments: Int
  public var attachmentBytes: Int64

  public init(
    operations: Int = 0, transfers: Int = 0, accounts: Int = 0, operationsLeftOut: Int = 0,
    transfersLeftOut: Int = 0, hiddenAccounts: Int = 0, attachments: Int = 0,
    attachmentBytes: Int64 = 0, plansLeftOut: Int = 0, hiddenPlans: HiddenPlansLeftOut = .init(),
    staysWithoutAccount: Int = 0
  ) {
    self.plansLeftOut = plansLeftOut
    self.hiddenPlans = hiddenPlans
    self.staysWithoutAccount = staysWithoutAccount
    self.operations = operations
    self.transfers = transfers
    self.accounts = accounts
    self.operationsLeftOut = operationsLeftOut
    self.transfersLeftOut = transfersLeftOut
    self.hiddenAccounts = hiddenAccounts
    self.attachments = attachments
    self.attachmentBytes = attachmentBytes
  }
}

/// What goes with a hidden account besides its operations, by kind.
public struct HiddenPlansLeftOut: Equatable, Sendable {
  public var scheduledPayments = 0
  public var expectedIncomes = 0
  public var debtEntries = 0
  public var goals = 0

  public init(
    scheduledPayments: Int = 0, expectedIncomes: Int = 0, debtEntries: Int = 0, goals: Int = 0
  ) {
    self.scheduledPayments = scheduledPayments
    self.expectedIncomes = expectedIncomes
    self.debtEntries = debtEntries
    self.goals = goals
  }

  public var total: Int { scheduledPayments + expectedIncomes + debtEntries + goals }
}

/// Counts what `ExportCopyMaker` would keep, with the same two cuts: the span of days (the day an
/// operation is shown on, in the zone it was recorded in; a transfer is read in Moscow) and the
/// hidden accounts. Read-only.
public struct ExportCopyPreviewer: Sendable {
  private let writer: any DatabaseWriter

  public init(writer: any DatabaseWriter) {
    self.writer = writer
  }

  public func counts(for request: ExportCopyRequest) throws -> ExportCopyCounts {
    try writer.read { db in
      let hidden = Set(
        try String.fetchAll(db, sql: "SELECT id FROM payment_methods WHERE hidden = 1"))
      let cards = try Dictionary(
        uniqueKeysWithValues: Row.fetchAll(db, sql: "SELECT id, payment_method_id FROM cards")
          .map { (($0["id"] as String), ($0["payment_method_id"] as String?)) })
      let skipHidden = !request.includeHidden && !hidden.isEmpty

      var span: DayRange?
      if case .period(let range) = request.scope { span = range }

      var operations = 0
      var operationsAll = 0
      var kept = Set<String>()
      for transaction in try CoreKit.Transaction.fetchAll(db) {
        operationsAll += 1
        if let span,
          !span.contains(TravelDay.day(of: transaction.occurredAt, zoneId: transaction.timeZoneId))
        {
          continue
        }
        if skipHidden {
          let method = transaction.paymentMethodId?.uuidString
          let viaCard = transaction.cardId.flatMap { cards[$0.uuidString] ?? nil }
          if let method, hidden.contains(method) { continue }
          if let viaCard, hidden.contains(viaCard) { continue }
        }
        operations += 1
        kept.insert(transaction.id.uuidString)
      }

      var transfers = 0
      var transfersAll = 0
      for transfer in try Transfer.fetchAll(db) {
        transfersAll += 1
        if let span,
          !span.contains(TravelDay.day(of: transfer.occurredAt, zoneId: transfer.timeZoneId))
        {
          continue
        }
        if skipHidden,
          hidden.contains(transfer.fromAccountId.uuidString)
            || hidden.contains(transfer.toAccountId.uuidString)
        {
          continue
        }
        transfers += 1
      }

      let accountsAll = try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM payment_methods") ?? 0
      let accounts = skipHidden ? accountsAll - hidden.count : accountsAll

      var byKind = HiddenPlansLeftOut()
      var withoutAccount = 0
      if skipHidden {
        let marks = databaseQuestionMarks(count: hidden.count)
        let arguments = StatementArguments(Array(hidden))
        func count(_ table: String, _ column: String) throws -> Int {
          try Int.fetchOne(
            db, sql: "SELECT COUNT(*) FROM \(table) WHERE \(column) IN (\(marks))",
            arguments: arguments) ?? 0
        }
        byKind = HiddenPlansLeftOut(
          scheduledPayments: try count("scheduled_payments", "payment_method_id"),
          expectedIncomes: try count("expected_income", "payment_method_id"),
          debtEntries: try count("debt_entries", "payment_method_id"),
          goals: try count("goals", "account_id"))
        // The accounts that stay and pointed at a hidden one for points or interest.
        withoutAccount =
          try Int.fetchOne(
            db,
            sql: """
              SELECT COUNT(*) FROM payment_methods
              WHERE id NOT IN (\(marks))
                AND (cashback_points_account_id IN (\(marks)) OR interest_account_id IN (\(marks)))
              """, arguments: StatementArguments(Array(hidden) + Array(hidden) + Array(hidden)))
          ?? 0
      }
      let plans = byKind.total

      var attachments = 0
      var bytes: Int64 = 0
      if request.includeAttachments {
        for file in try AttachmentRepository.all(db)
        where file.ownerKind != .transaction || kept.contains(file.ownerId.uuidString) {
          attachments += 1
          bytes += file.byteSize
        }
      }
      return ExportCopyCounts(
        operations: operations, transfers: transfers, accounts: accounts,
        operationsLeftOut: operationsAll - operations, transfersLeftOut: transfersAll - transfers,
        hiddenAccounts: hidden.count, attachments: attachments, attachmentBytes: bytes,
        plansLeftOut: plans, hiddenPlans: byKind, staysWithoutAccount: withoutAccount)
    }
  }
}

/// Rows per table of the live database, for «Что знает приложение». Only counts: no value of any
/// row is read. The tables of the exchange with other devices and of the schema itself are not
/// records of the owner and are left out.
public enum StorageCensus {
  public static func tableRows(writer: any DatabaseWriter) throws -> [String: Int] {
    try writer.read { db in
      let names = try String.fetchAll(
        db,
        sql: """
          SELECT name FROM sqlite_master
          WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'sync_%'
            AND name NOT LIKE 'grdb_%' AND name NOT LIKE 'schema_%'
          """)
      var rows: [String: Int] = [:]
      for name in names {
        // A table name comes from the schema itself; it is quoted all the same.
        let quoted = "\"" + name.replacingOccurrences(of: "\"", with: "\"\"") + "\""
        rows[name] = try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM \(quoted)") ?? 0
      }
      return rows
    }
  }
}
