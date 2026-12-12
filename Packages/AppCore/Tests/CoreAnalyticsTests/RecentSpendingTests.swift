import Foundation
import Testing

@testable import CoreAnalytics
@testable import CoreKit

/// «Расходы по дням»: the bars are my expenses of each day by the ledger's rule.
@Suite("Recent spending")
struct RecentSpendingTests {
  private let today = DateOnly(year: 2026, month: 11, day: 20)
  private let food = CoreKit.Category(kind: .expense, name: "Food")

  private func day(_ day: Int) -> DateOnly { DateOnly(year: 2026, month: 11, day: day) }

  private func entry(
    _ whole: Int64, on day: DateOnly, kind: TransactionKind = .expense,
    reimbursable: Bool = false, refundOf: UUID? = nil
  ) throws -> TransactionEntry {
    var draft = TransactionDraft(
      kind: kind, occurredAt: CalendarContext.utc.startOfDay(day).addingTimeInterval(3600),
      amount: AmountE4(whole: whole))
    var part = PartDraft(
      categoryId: food.id, amount: AmountE4(whole: whole), refundOfPartId: refundOf)
    if reimbursable {
      part.reimbursable = true
      part.debtorPersonId = UUID()
      part.reimbursementStatus = .expected
    }
    draft.parts = [part]
    return try draft.materialize(timeZone: CalendarContext.utc.timeZone)
  }

  private func series(_ entries: [TransactionEntry], end: DateOnly? = nil) -> RecentSpending {
    let ledger = Ledger(
      dataset: Dataset(entries: entries, categories: [food], planning: PlanningBook()),
      calendar: .utc)
    return RecentSpending.build(ledger: ledger, end: end ?? today, today: today, count: 14)
  }

  @Test func fourteenDaysEndingOnTheLastDay() throws {
    let result = series([])
    #expect(result.days.count == 14)
    #expect(result.days.last?.day == today)
    #expect(result.days.first?.day == day(7))
    #expect(result.total == .zero)
    #expect(result.days.allSatisfy { $0.share == 0 })
  }

  /// An expense counts; a part for somebody else does not until it is written off; income never;
  /// a refund takes its money back on its own day.
  @Test func aBarIsMyExpensesOfTheDay() throws {
    let purchase = try entry(1_000, on: day(18))
    let purchasePart = try #require(purchase.parts.first)
    let entries = [
      purchase,
      try entry(400, on: day(18), reimbursable: true),
      try entry(50_000, on: day(18), kind: .income),
      try entry(2_000, on: day(20)),
      try entry(300, on: day(19), kind: .refund, refundOf: purchasePart.id),
    ]
    let result = series(entries)
    let byDay = Dictionary(uniqueKeysWithValues: result.days.map { ($0.day, $0) })
    let spent18 = try #require(byDay[day(18)]).spent
    let spent19 = try #require(byDay[day(19)]).spent
    // The part for somebody else is not mine yet; the refund is taken back in the purchase it returns, as the ledger counts it.
    #expect(spent18 == AmountE4(whole: 700))
    #expect(spent19 == .zero)
    #expect(byDay[day(20)]?.spent == AmountE4(whole: 2_000))
    #expect(byDay[day(20)]?.share == 1)
    #expect(result.total == AmountE4(whole: 2_700))
  }

  /// A past month ends on its last day; a day ahead is never drawn.
  @Test func endIsCutToToday() throws {
    let result = series([try entry(500, on: day(5))], end: day(30))
    #expect(result.end == today)
    let past = series([try entry(500, on: day(5))], end: day(10))
    #expect(past.days.last?.day == day(10))
    #expect(past.total == AmountE4(whole: 500))
  }
}
