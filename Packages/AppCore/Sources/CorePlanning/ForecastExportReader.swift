import CoreAnalytics
import CoreCSV
import CoreKit
import Foundation

/// Reads only fields needed to reproduce variable spending and scheduled-payment matching.
/// Notes and schedule names stay in memory for matching; the report exposes neither.
public struct ForecastExportReader: Sendable {
  public enum ReadError: Error { case invalidExport }

  public static let requiredTables = [
    ExportTables.transactions, ExportTables.transactionParts, ExportTables.categories,
  ]
  public static let optionalTables = [
    ExportTables.scheduledPayments, ExportTables.subscriptionPrices, ExportTables.settings,
    ExportTables.debts, ExportTables.rates,
  ]

  public let ledger: Ledger
  public let dayRates: DayRates

  /// Missing optional tables are treated as an older export without schedules or settings.
  public init(files: [String: Data], calendar: CalendarContext) throws {
    func rows(_ table: ExportTable, required: Bool = false) throws -> [ForecastExportFields] {
      guard let data = files[table.fileName] else {
        if required { throw ReadError.invalidExport }
        return []
      }
      return try CSVReader.dictionaries(from: data).map { ForecastExportFields(row: $0) }
    }
    let categories = try rows(ExportTables.categories, required: true).map { fields in
      guard let kind = CategoryKind(rawValue: fields.text("kind") ?? "") else {
        throw ReadError.invalidExport
      }
      return try CoreKit.Category(
        id: fields.requiredID("id"), parentId: fields.id("parent_id"), kind: kind, name: "",
        systemRole: fields.text("system_role").flatMap(SystemRole.init(rawValue:)))
    }
    let parts = try rows(ExportTables.transactionParts, required: true).map { fields in
      try TransactionPart(
        id: fields.requiredID("id"), transactionId: fields.requiredID("transaction_id"),
        categoryId: fields.id("category_id"), amountE4: fields.amount("amount"),
        amountRubE4: fields.amount("amount_rub"),
        forWhom: fields.text("for_whom").flatMap(ForWhom.init(rawValue:)) ?? .me,
        forPersonId: fields.id("for_person_id"), reimbursable: fields.bool("reimbursable"),
        debtorPersonId: fields.id("debtor_person_id"), eventId: fields.id("event_id"),
        goalId: fields.id("goal_id"), refundOfPartId: fields.id("refund_of_part_id"))
    }
    let byTransaction = Dictionary(grouping: parts, by: \.transactionId)
    var transactionIDs: Set<UUID> = []
    let entries = try rows(ExportTables.transactions, required: true).map { fields in
      let id = try fields.requiredID("id")
      guard transactionIDs.insert(id).inserted,
        let kind = TransactionKind(rawValue: fields.text("kind") ?? ""),
        let occurredAt = fields.text("occurred_at").flatMap(CSVValue.instant),
        let parts = byTransaction[id], !parts.isEmpty
      else { throw ReadError.invalidExport }
      let transaction = try Transaction(
        id: id, kind: kind, occurredAt: occurredAt,
        currency: CurrencyCode(fields.text("currency") ?? "RUB"),
        amountE4: fields.amount("amount"), amountRubE4: fields.amount("amount_rub"),
        note: fields.text("note"), paymentMethodId: fields.id("payment_method_id"),
        debtId: fields.id("debt_id"), creditDebtId: fields.id("credit_debt_id"),
        externalId: fields.text("external_id"), createdAt: occurredAt, updatedAt: occurredAt,
        deletedAt: fields.instant("deleted_at"),
        cardId: fields.id("card_id"), timeZoneId: fields.text("time_zone"),
        isOneOff: fields.bool("one_off"), refundWaitingUntil: fields.date("refund_waiting_until"))
      return TransactionEntry(transaction: transaction, parts: parts)
    }
    guard parts.allSatisfy({ transactionIDs.contains($0.transactionId) }),
      Set(parts.map(\.id)).count == parts.count,
      Set(categories.map(\.id)).count == categories.count
    else { throw ReadError.invalidExport }
    let scheduled = try rows(ExportTables.scheduledPayments).map { fields in
      try ScheduledPayment(
        id: fields.requiredID("id"), name: fields.text("name") ?? "",
        kind: fields.text("kind").flatMap(ScheduledKind.init(rawValue:)) ?? .bill,
        amountE4: fields.amount("amount"),
        currency: CurrencyCode(fields.text("currency") ?? "RUB"),
        categoryId: fields.id("category_id"), paymentMethodId: fields.id("payment_method_id"),
        forWhom: fields.text("for_whom").flatMap(ForWhom.init(rawValue:)) ?? .me,
        forPersonId: fields.id("for_person_id"), reimbursable: fields.bool("reimbursable"),
        debtorPersonId: fields.id("debtor_person_id"),
        freq: fields.text("freq").flatMap(Frequency.init(rawValue:)) ?? .monthly,
        interval: fields.text("interval").flatMap(Int.init) ?? 1,
        day: fields.text("day").flatMap(Int.init), month: fields.text("month").flatMap(Int.init),
        nextDate: fields.date("next_date"), endDate: fields.date("end_date"),
        trialEnd: fields.date("trial_end"),
        active: fields.bool("active", default: true), cardId: fields.id("card_id"))
    }
    let prices = try rows(ExportTables.subscriptionPrices).map { fields in
      guard let date = fields.text("date").flatMap(DateOnly.init(iso:)) else {
        throw ReadError.invalidExport
      }
      return try SubscriptionPrice(
        id: fields.requiredID("id"), paymentId: fields.requiredID("payment_id"), date: date,
        amountE4: fields.amount("amount"))
    }
    let settings = try rows(ExportTables.settings)
    let rejections =
      settings.first {
        $0.text("key") == PlanningSettings.scheduledMatchRejectionsKey
      }?.text("value") ?? ""
    let debts = try rows(ExportTables.debts).map { fields in
      guard let direction = fields.text("direction").flatMap(DebtDirection.init(rawValue:)),
        let type = fields.text("type").flatMap(DebtType.init(rawValue:))
      else { throw ReadError.invalidExport }
      return try Debt(
        id: fields.requiredID("id"), direction: direction, type: type, name: "",
        paymentsAreExpenses: fields.bool("payments_are_expenses", default: true),
        deletedAt: fields.instant("deleted_at"))
    }
    var series: [CurrencyCode: [DayRate]] = [:]
    for fields in try rows(ExportTables.rates) {
      guard let date = try fields.date("date"), let currency = fields.text("currency") else {
        throw ReadError.invalidExport
      }
      let nominal = try fields.decimal("nominal")
      guard nominal > 0 else { throw ReadError.invalidExport }
      series[CurrencyCode(currency), default: []].append(
        DayRate(day: date, perUnit: try fields.decimal("rub_per_unit") / nominal))
    }
    dayRates = DayRates(series: series)
    ledger = Ledger(
      dataset: Dataset(
        entries: entries, categories: categories, debts: debts,
        planning: PlanningBook(
          scheduled: scheduled, prices: prices,
          settings: PlanningSettings(
            scheduledMatchRejections: Set(rejections.split(separator: "\n").map(String.init))))),
      calendar: calendar)
  }

  /// The same ordinary-operation exclusions the application passes to its forecast.
  public func report(today: DateOnly, days: Int = ForecastBacktest.days) -> ForecastBacktest.Report
  {
    let book = ledger.dataset.planning
    let matches = ScheduledMatching.matches(
      book: book, ledger: ledger, today: today, rejections: book.settings.scheduledMatchRejections,
      dayRates: dayRates)
    return ForecastBacktest.report(
      ledger: ledger, today: today, days: days, scheduledOperations: matches.operationIds)
  }
}

private struct ForecastExportFields {
  let row: [String: String]

  func text(_ key: String) -> String? {
    guard let value = row[key], !value.isEmpty else { return nil }
    return value
  }

  func requiredID(_ key: String) throws -> UUID {
    guard let id = try id(key) else { throw ForecastExportReader.ReadError.invalidExport }
    return id
  }

  func id(_ key: String) throws -> UUID? {
    guard let text = text(key) else { return nil }
    guard let id = UUID(uuidString: text) else {
      throw ForecastExportReader.ReadError.invalidExport
    }
    return id
  }

  func amount(_ key: String) throws -> AmountE4 {
    try AmountE4(decimal: decimal(key))
  }

  func decimal(_ key: String) throws -> Decimal {
    guard let text = text(key),
      text.range(of: "^[+-]?[0-9]+(?:\\.[0-9]+)?$", options: .regularExpression) != nil,
      let decimal = Decimal(string: text, locale: Locale(identifier: "en_US_POSIX")),
      !decimal.isNaN
    else { throw ForecastExportReader.ReadError.invalidExport }
    return decimal
  }

  func instant(_ key: String) throws -> Date? {
    guard let text = text(key) else { return nil }
    guard let value = CSVValue.instant(text) else {
      throw ForecastExportReader.ReadError.invalidExport
    }
    return value
  }

  func date(_ key: String) throws -> DateOnly? {
    guard let text = text(key) else { return nil }
    guard let value = DateOnly(iso: text),
      CalendarContext.utc.day(of: CalendarContext.utc.startOfDay(value)) == value
    else { throw ForecastExportReader.ReadError.invalidExport }
    return value
  }

  func bool(_ key: String, default fallback: Bool = false) throws -> Bool {
    guard let text = text(key) else { return fallback }
    switch text {
    case "true": return true
    case "false": return false
    default: throw ForecastExportReader.ReadError.invalidExport
    }
  }
}
