import CoreKit
import CorePlanning
import Foundation
import Testing

/// A payment on the 29th, 30th or 31st through every month of a common and of a leap year, and
/// through the turn of the year: the day comes from the rule, so it is clipped in a short month
/// and comes back in the next long one. Month lengths are written out by hand.
@Suite("Recurrence at the end of the month")
struct RecurrenceMonthEndTests {
  static func lengths(of year: Int) -> [Int] {
    [31, year % 4 == 0 ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
  }

  struct Case: Sendable, CustomTestStringConvertible {
    let year: Int
    let day: Int
    var testDescription: String { "day \(day) of \(year)" }
  }

  static let cases: [Case] = [2027, 2028].flatMap { year in
    [1, 7, 28, 29, 30, 31].map { Case(year: year, day: $0) }
  }

  @Test("A monthly payment keeps the day of its rule in every month", arguments: cases)
  func monthlyKeepsTheDayOfTheRule(case value: Case) {
    let rule = RecurrenceRule(freq: .monthly, day: value.day)
    let thisYear = Self.lengths(of: value.year)
    let nextYear = Self.lengths(of: value.year + 1)
    for month in 1...12 {
      let from = DateOnly(
        year: value.year, month: month, day: min(value.day, thisYear[month - 1]))
      let wraps = month == 12
      let nextMonth = wraps ? 1 : month + 1
      let nextLength = wraps ? nextYear[0] : thisYear[month]
      let expected = DateOnly(
        year: wraps ? value.year + 1 : value.year, month: nextMonth,
        day: min(value.day, nextLength))
      #expect(Recurrence.next(after: from, rule: rule) == expected, "\(from.iso)")
    }
  }

  @Test("A year of a monthly payment has twelve dates, one in each month", arguments: cases)
  func aYearHasTwelveDates(case value: Case) {
    let rule = RecurrenceRule(freq: .monthly, day: value.day)
    let first = Recurrence.firstOnOrAfter(
      DateOnly(year: value.year, month: 1, day: 1), rule: rule)
    let dates = Recurrence.occurrences(
      from: first, through: DateOnly(year: value.year, month: 12, day: 31), rule: rule)
    #expect(dates.map(\.month) == Array(1...12))
    let lengths = Self.lengths(of: value.year)
    #expect(dates.map(\.day) == lengths.map { min(value.day, $0) })
  }

  @Test("A weekly payment crosses the turn of the year on its weekday")
  func weeklyCrossesTheYear() {
    // Thursday 31 December 2026, the next Thursday is 7 January 2027; a Sunday rule lands on the
    // Sunday of that next week.
    let thursday = RecurrenceRule(freq: .weekly, day: 4)
    #expect(
      Recurrence.next(after: DateOnly(year: 2026, month: 12, day: 31), rule: thursday)
        == DateOnly(year: 2027, month: 1, day: 7))
    let sunday = RecurrenceRule(freq: .weekly, day: 7)
    #expect(
      Recurrence.next(after: DateOnly(year: 2026, month: 12, day: 31), rule: sunday)
        == DateOnly(year: 2027, month: 1, day: 10))
  }

  @Test("A yearly payment on 29 February is the 28th in a common year and comes back")
  func leapDayComesBack() {
    let rule = RecurrenceRule(freq: .yearly, day: 29, month: 2)
    let leap = DateOnly(year: 2028, month: 2, day: 29)
    let common = Recurrence.next(after: leap, rule: rule)
    #expect(common == DateOnly(year: 2029, month: 2, day: 28))
    let years = Recurrence.occurrences(
      from: leap, through: DateOnly(year: 2032, month: 12, day: 31), rule: rule)
    #expect(
      years.map(\.iso) == [
        "2028-02-29", "2029-02-28", "2030-02-28", "2031-02-28", "2032-02-29",
      ])
  }
}
