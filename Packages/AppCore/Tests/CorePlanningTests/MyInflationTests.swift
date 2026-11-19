import CoreAccounting
import CoreAnalytics
import CoreKit
import Foundation
import Testing

@testable import CorePlanning

@Suite("My inflation: the same things over twelve months against the year before")
struct MyInflationTests {
  private let coffee = UUID(uuidString: "CAFE0000-0000-0000-0000-000000000001")!
  private let food = UUID(uuidString: "F00D0000-0000-0000-0000-000000000002")!
  private let shop = UUID(uuidString: "5409AAAA-0000-0000-0000-000000000003")!
  private let other = UUID(uuidString: "5409BBBB-0000-0000-0000-000000000004")!
  private let today = DateOnly(iso: "2026-11-19")!

  private func dec(_ s: String) -> Decimal {
    Decimal(string: s, locale: Locale(identifier: "en_US_POSIX"))!
  }

  /// One expense of `amount` rubles on the 5th of `month`.
  private func expense(
    _ month: String, _ amount: Int, category: UUID?, place: UUID?, number: Int
  ) -> TransactionEntry {
    let day = DateOnly(iso: "\(month)-05")!
    let when = CalendarContext.utc.startOfDay(day).addingTimeInterval(12 * 3600)
    let id = UUID(uuidString: String(format: "AAAA0000-0000-0000-0000-%012d", number))!
    let partId = UUID(uuidString: String(format: "BBBB0000-0000-0000-0000-%012d", number))!
    let money = AmountE4(whole: Int64(amount))
    return TransactionEntry(
      transaction: Transaction(
        id: id, kind: .expense, occurredAt: when, amountE4: money, amountRubE4: money,
        placeId: place, createdAt: when, updatedAt: when),
      parts: [
        TransactionPart(
          id: partId, transactionId: id, categoryId: category, quality: .neutral,
          qualitySource: .category, amountE4: money, amountRubE4: money)
      ])
  }

  private func ledger(_ entries: [TransactionEntry]) -> Ledger {
    Ledger(dataset: Dataset(entries: entries), calendar: .utc)
  }

  /// Every month of the two years the same thing is bought: 1 000 ₽ in the earlier year, 1 100
  /// in the later one.
  private func steady(from first: String, upTo last: String) -> [TransactionEntry] {
    var entries: [TransactionEntry] = []
    var number = 1
    var month = MonthKey(iso: first)!
    let end = MonthKey(iso: last)!
    let boundary = MonthKey(iso: "2025-11")!
    while month <= end {
      let price = month < boundary ? 1_000 : 1_100
      entries.append(expense(month.iso, price, category: coffee, place: shop, number: number))
      number += 1
      month = month.next
    }
    return entries
  }

  @Test("A thing bought for 1 000 and then for 1 100 is ten percent")
  func tenPercent() {
    let result = MyInflation.compute(
      ledger: ledger(steady(from: "2024-11", upTo: "2026-10")), today: today)
    #expect(result.windowEnd == MonthKey(iso: "2026-10"))
    #expect(result.pairedMonths == 12)
    #expect(result.matchedPairs == 1)
    #expect(result.percent == dec("10"))
  }

  @Test("The official figure is the latest month the table holds, by the same twelve months")
  func officialBeside() {
    let result = MyInflation.compute(
      ledger: ledger(steady(from: "2024-11", upTo: "2026-10")), today: today)
    // October 2026 is not in the table yet: September is the latest.
    #expect(result.officialMonth == MonthKey(iso: "2026-09"))
    #expect(
      result.officialPercent == OfficialInflation.builtIn.yearOnYearPercent(year: 2026, month: 9))
  }

  @Test("Spending on a thing that exists in one year only is not a rise")
  func newThingsAreLeftOut() {
    var entries = steady(from: "2024-11", upTo: "2026-10")
    // A new place this year and a place that stopped last year.
    entries.append(expense("2026-03", 50_000, category: food, place: other, number: 900))
    entries.append(expense("2025-03", 80_000, category: food, place: nil, number: 901))
    let result = MyInflation.compute(ledger: ledger(entries), today: today)
    #expect(result.matchedPairs == 1)
    #expect(result.percent == dec("10"))
  }

  @Test("With less than 13 months of history there is nothing to compare")
  func shortHistory() {
    let result = MyInflation.compute(
      ledger: ledger(steady(from: "2025-12", upTo: "2026-10")), today: today)
    #expect(result.percent == nil)
    #expect(result.pairedMonths == 0)
    #expect(result.officialPercent != nil)
  }

  @Test("Exactly 13 months give one pair of months")
  func thirteenMonths() {
    let result = MyInflation.compute(
      ledger: ledger(steady(from: "2025-10", upTo: "2026-10")), today: today)
    #expect(result.pairedMonths == 1)
    #expect(result.percent == dec("10"))
  }

  @Test("A fall in price is a negative figure, and an empty book has no figure")
  func fallAndEmpty() {
    var entries: [TransactionEntry] = []
    var number = 1
    var month = MonthKey(iso: "2024-11")!
    while month <= MonthKey(iso: "2026-10")! {
      let price = month < MonthKey(iso: "2025-11")! ? 2_000 : 1_900
      entries.append(expense(month.iso, price, category: coffee, place: shop, number: number))
      number += 1
      month = month.next
    }
    let fall = MyInflation.compute(ledger: ledger(entries), today: today)
    #expect(fall.percent == dec("-5"))
    let empty = MyInflation.compute(ledger: ledger([]), today: today)
    #expect(empty.percent == nil)
    #expect(empty.pairedMonths == 0)
  }
}
