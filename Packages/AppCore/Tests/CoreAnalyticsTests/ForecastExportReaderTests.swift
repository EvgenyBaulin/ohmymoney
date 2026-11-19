import CoreCSV
import CoreKit
import CorePlanning
import CoreSample
import Foundation
import Testing

@testable import CoreAnalytics

@Suite("Forecast evaluation from a synthetic CSV export")
struct ForecastExportReaderTests {
  private func csv(_ table: ExportTable, _ rows: [[String]]) -> Data {
    var writer = CSVWriter(columns: table.columns)
    for row in rows { writer.append(row) }
    return writer.data()
  }

  private func files(_ ledger: Ledger) -> [String: Data] {
    [
      ExportTables.transactions.fileName: csv(
        ExportTables.transactions, ledger.dataset.entries.map { ExportTables.row($0.transaction) }),
      ExportTables.transactionParts.fileName: csv(
        ExportTables.transactionParts,
        ledger.dataset.entries.flatMap { $0.parts.map { ExportTables.row($0) } }),
      ExportTables.categories.fileName: csv(
        ExportTables.categories, ledger.dataset.categories.map { ExportTables.row($0) }),
      ExportTables.debts.fileName: csv(
        ExportTables.debts,
        (ledger.dataset.debts + ledger.dataset.deletedDebts).map { ExportTables.row($0) }),
    ]
  }

  @Test func aSyntheticExportHasExactlyTheSameVariableSpendingAndReport() throws {
    let set = Synthetic.generate(.init(seed: 42, months: 6))
    let ledger = Ledger(dataset: Synthetic.dataset(set), calendar: Synthetic.calendar)
    let export = try ForecastExportReader(files: files(ledger), calendar: Synthetic.calendar)
    let original = VariableSpending(ledger: ledger)
    let imported = VariableSpending(ledger: export.ledger)
    for number in set.firstDay.dayNumber...set.lastDay.dayNumber {
      #expect(original.amount(on: number) == imported.amount(on: number))
    }
    #expect(
      export.report(today: set.lastDay)
        == ForecastBacktest.report(
          ledger: ledger, today: set.lastDay))
  }

  @Test func exclusionsRefundsAndRecordedTimeZonesSurviveTheExport() throws {
    var sketch = Sketch()
    sketch.expense("2026-09-01", "100")
    let purchasePart = sketch.entries[0].parts[0].id
    sketch.expense("2026-09-02", "500")
    sketch.entries[1].transaction.isOneOff = true
    sketch.expense("2026-09-03", "700")
    sketch.entries[2].parts[0].reimbursable = true
    sketch.expense("2026-09-04", "900", category: id(4))
    sketch.expense("2026-09-05", "1100", debt: id(90))
    sketch.expense("2026-09-06", "1300")
    sketch.entries[5].transaction.deletedAt = CalendarContext.utc.startOfDay(day("2026-09-07"))
    sketch.expense("2026-09-07", "30")
    sketch.entries[6].transaction.kind = .refund
    sketch.entries[6].parts[0].refundOfPartId = purchasePart
    sketch.expense("2026-09-08", "1500")
    sketch.entries[7].transaction.externalId = "reconcile:\(id(890).uuidString)"
    sketch.expense("2026-09-09", "1700")
    sketch.entries[8].transaction.occurredAt = try #require(
      CSVValue.instant("2026-09-09T23:30:00Z"))
    sketch.entries[8].transaction.timeZoneId = "Europe/Moscow"

    let ledger = sketch.ledger
    let export = try ForecastExportReader(files: files(ledger), calendar: .utc)
    let original = VariableSpending(ledger: ledger)
    let imported = VariableSpending(ledger: export.ledger)
    for number in day("2026-09-01").dayNumber...day("2026-09-10").dayNumber {
      #expect(original.amount(on: number) == imported.amount(on: number))
    }
    #expect(imported.amount(on: day("2026-09-01").dayNumber) == 70)
    #expect(imported.amount(on: day("2026-09-10").dayNumber) == 1700)
    #expect(imported.amount(on: day("2026-09-08").dayNumber) == 0)
    #expect(export.ledger.dataset.categories.allSatisfy { $0.name.isEmpty })
    #expect(export.ledger.dataset.entries.allSatisfy { $0.transaction.note == nil })
  }

  @Test(arguments: [true, false])
  func anOrdinaryScheduledPaymentIsExcludedUsingTheSameMatchingRules(byCategory: Bool) throws {
    var sketch = Sketch()
    let today = day("2026-09-20")
    for offset in 1...120 { sketch.expense(today.adding(days: -offset).iso, "100") }
    sketch.expense("2026-08-25", "987654.321")
    if !byCategory {
      sketch.entries[sketch.entries.count - 1].transaction.note = "Synthetic private name"
    }
    let scheduledID = sketch.entries.last?.transaction.id
    let payment = ScheduledPayment(
      id: id(800), name: "Synthetic private name", amountE4: money("987654.321"),
      categoryId: byCategory ? sketch.groceries : nil, day: 25, nextDate: day("2026-09-25"))
    let book = PlanningBook(scheduled: [payment])
    let ledger = Ledger(
      dataset: Dataset(entries: sketch.entries, categories: sketch.categories, planning: book),
      calendar: .utc)
    var exported = files(ledger)
    exported[ExportTables.scheduledPayments.fileName] = csv(
      ExportTables.scheduledPayments, [ExportTables.row(payment)])
    let reader = try ForecastExportReader(files: exported, calendar: .utc)
    let matches = ScheduledMatching.matches(
      book: book, ledger: ledger, today: today, rejections: [])
    #expect(scheduledID.map { matches.operationIds.contains($0) } == true)
    #expect(
      reader.report(today: today)
        == ForecastBacktest.report(
          ledger: ledger, today: today, scheduledOperations: matches.operationIds))
    let text = reader.report(today: today).text
    #expect(!text.contains("987654"))
    #expect(!text.contains(payment.name))
  }

  @Test func brokenExportsFailWithoutTurningMissingDataIntoZeroSpending() {
    #expect(throws: (any Error).self) {
      _ = try ForecastExportReader(files: [:], calendar: .utc)
    }
    var sketch = Sketch()
    sketch.expense("2026-09-01", "100")
    var exported = files(sketch.ledger)
    var row = ExportTables.row(sketch.entries[0].parts[0])
    if let index = ExportTables.transactionParts.columns.firstIndex(of: "amount_rub") {
      row[index] = "private malformed amount"
    }
    exported[ExportTables.transactionParts.fileName] = csv(ExportTables.transactionParts, [row])
    #expect(throws: (any Error).self) {
      _ = try ForecastExportReader(files: exported, calendar: .utc)
    }
  }
}
