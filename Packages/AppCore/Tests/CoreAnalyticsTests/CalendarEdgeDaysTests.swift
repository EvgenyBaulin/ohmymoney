import CoreKit
import Foundation
import Testing

@testable import CoreAnalytics

/// The days a calendar goes wrong on: the 1st and the 7th, the last day of 28-, 29-, 30- and
/// 31-day months, 29 February, the turn of the year, and a week that starts on a Sunday or a
/// Monday. Every expectation is written out by hand, so the test does not move with the day it
/// runs on.
@Suite("Calendar edge days")
struct CalendarEdgeDaysTests {
  /// A day, its weekday (1 = Monday … 7 = Sunday) and the first day of its week for a week that
  /// starts on Monday and on Sunday.
  struct EdgeDay: Sendable, CustomTestStringConvertible {
    let iso: String
    let weekday: Int
    let mondayWeek: String
    let sundayWeek: String
    var testDescription: String { iso }
  }

  static let edgeDays: [EdgeDay] = [
    EdgeDay(iso: "2026-12-01", weekday: 2, mondayWeek: "2026-11-30", sundayWeek: "2026-11-29"),
    EdgeDay(iso: "2026-12-07", weekday: 1, mondayWeek: "2026-12-07", sundayWeek: "2026-12-06"),
    EdgeDay(iso: "2026-12-28", weekday: 1, mondayWeek: "2026-12-28", sundayWeek: "2026-12-27"),
    EdgeDay(iso: "2026-12-31", weekday: 4, mondayWeek: "2026-12-28", sundayWeek: "2026-12-27"),
    EdgeDay(iso: "2027-01-01", weekday: 5, mondayWeek: "2026-12-28", sundayWeek: "2026-12-27"),
    EdgeDay(iso: "2028-02-29", weekday: 2, mondayWeek: "2028-02-28", sundayWeek: "2028-02-27"),
    EdgeDay(iso: "2027-02-28", weekday: 7, mondayWeek: "2027-02-22", sundayWeek: "2027-02-28"),
    EdgeDay(iso: "2026-11-30", weekday: 1, mondayWeek: "2026-11-30", sundayWeek: "2026-11-29"),
    EdgeDay(iso: "2026-02-01", weekday: 7, mondayWeek: "2026-01-26", sundayWeek: "2026-02-01"),
    EdgeDay(iso: "2026-03-31", weekday: 2, mondayWeek: "2026-03-30", sundayWeek: "2026-03-29"),
    EdgeDay(iso: "2026-04-30", weekday: 4, mondayWeek: "2026-04-27", sundayWeek: "2026-04-26"),
  ]

  private static func day(_ iso: String) -> DateOnly { DateOnly(iso: iso)! }

  @Test("The weekday and the start of the week, Monday first", arguments: edgeDays)
  func theWeekStartsOnMonday(edge: EdgeDay) {
    let day = Self.day(edge.iso)
    #expect(day.weekday == edge.weekday)
    #expect(day.weekStart == Self.day(edge.mondayWeek))
    let calendar = CalendarContext(timeZone: .gmt, firstWeekday: 1)
    #expect(calendar.weekdayIndex(day) == edge.weekday)
    #expect(calendar.weekStart(of: day) == Self.day(edge.mondayWeek))
  }

  @Test("The start of the week, Sunday first", arguments: edgeDays)
  func theWeekStartsOnSunday(edge: EdgeDay) {
    let calendar = CalendarContext(timeZone: .gmt, firstWeekday: 7)
    #expect(calendar.weekStart(of: Self.day(edge.iso)) == Self.day(edge.sundayWeek))
  }

  /// (day, months to add, the day it lands on): the day is kept when the month has it and
  /// clipped to the month's last day when it has not.
  struct MonthStep: Sendable, CustomTestStringConvertible {
    let from: String
    let months: Int
    let to: String
    var testDescription: String { "\(from) \(months >= 0 ? "+" : "")\(months)" }
  }

  static let monthSteps: [MonthStep] = [
    MonthStep(from: "2026-01-31", months: 1, to: "2026-02-28"),
    MonthStep(from: "2026-01-30", months: 1, to: "2026-02-28"),
    MonthStep(from: "2026-01-29", months: 1, to: "2026-02-28"),
    MonthStep(from: "2026-01-28", months: 1, to: "2026-02-28"),
    MonthStep(from: "2028-01-31", months: 1, to: "2028-02-29"),
    MonthStep(from: "2028-01-29", months: 1, to: "2028-02-29"),
    MonthStep(from: "2028-01-28", months: 1, to: "2028-02-28"),
    MonthStep(from: "2026-03-31", months: -1, to: "2026-02-28"),
    MonthStep(from: "2026-03-31", months: 1, to: "2026-04-30"),
    MonthStep(from: "2026-05-31", months: 1, to: "2026-06-30"),
    MonthStep(from: "2028-02-29", months: 12, to: "2029-02-28"),
    MonthStep(from: "2028-02-29", months: 48, to: "2032-02-29"),
    MonthStep(from: "2026-12-31", months: 2, to: "2027-02-28"),
    MonthStep(from: "2026-12-15", months: 1, to: "2027-01-15"),
    MonthStep(from: "2027-01-15", months: -1, to: "2026-12-15"),
    MonthStep(from: "2027-01-31", months: -2, to: "2026-11-30"),
    MonthStep(from: "2027-01-31", months: -13, to: "2025-12-31"),
    MonthStep(from: "2026-10-31", months: 4, to: "2027-02-28"),
    MonthStep(from: "2026-12-01", months: 1, to: "2027-01-01"),
    MonthStep(from: "2026-12-07", months: 12, to: "2027-12-07"),
  ]

  @Test("Months added to a day are clipped to the length of the month", arguments: monthSteps)
  func monthsAreClipped(step: MonthStep) {
    #expect(Self.day(step.from).adding(months: step.months) == Self.day(step.to))
  }

  @Test(
    "A month has the days of its year",
    arguments: [
      (1900, 2, 28), (2000, 2, 29), (2024, 2, 29), (2026, 2, 28), (2028, 2, 29), (2100, 2, 28),
      (2026, 1, 31), (2026, 4, 30), (2026, 6, 30), (2026, 9, 30), (2026, 11, 30), (2026, 12, 31),
    ])
  func monthLengths(year: Int, month: Int, days: Int) {
    let key = MonthKey(year: year, month: month)
    #expect(key.dayCount == days)
    #expect(key.lastDay == DateOnly(year: year, month: month, day: days))
    #expect(CalendarContext.utc.daysInMonth(key) == days)
  }

  /// The words for a period never leave a gap or an overlap with the period before them, on
  /// whatever day they are said.
  @Test("Periods by words join up on the edge days", arguments: edgeDays)
  func periodsJoinUp(edge: EdgeDay) {
    let today = Self.day(edge.iso)
    func span(_ period: RelativePeriod) -> (start: DateOnly, end: DateOnly) {
      period.resolved(today: today)
    }
    #expect(span(.today) == (today, today))
    #expect(span(.yesterday).end.adding(days: 1) == today)
    // A week is seven days from its Monday and holds the day.
    let week = span(.thisWeek)
    #expect(week.start == Self.day(edge.mondayWeek))
    #expect(week.start.days(to: week.end) == 6)
    #expect(week.start <= today && today <= week.end)
    #expect(span(.lastWeek).end.adding(days: 1) == week.start)
    // A month is whole and holds the day; the last one ends the day before it.
    let month = span(.thisMonth)
    #expect(month.start == today.monthKey.firstDay)
    #expect(month.end == today.monthKey.lastDay)
    #expect(span(.lastMonth).end.adding(days: 1) == month.start)
    #expect(span(.lastMonth).start == today.monthKey.previous.firstDay)
    let quarter = span(.thisQuarter)
    #expect(quarter.start <= today && today <= quarter.end)
    #expect(span(.lastQuarter).end.adding(days: 1) == quarter.start)
    let year = span(.thisYear)
    #expect(year.start == DateOnly(year: today.year, month: 1, day: 1))
    #expect(year.end == DateOnly(year: today.year, month: 12, day: 31))
    #expect(span(.lastYear).end.adding(days: 1) == year.start)
    for count in [1, 7, 30, 31] {
      let last = span(.lastDays(count))
      #expect(last.end == today)
      #expect(last.start.days(to: last.end) == count - 1)
    }
    // The last three months end with the month of the day and start on a 1st.
    let months = span(.lastMonths(3))
    #expect(months.end == today.monthKey.lastDay)
    #expect(months.start == today.monthKey.adding(months: -2).firstDay)
  }

  /// (today, the period, its first day, its last day), written out for the days where a month
  /// is 28, 29, 30 or 31 days long and where the year turns.
  struct Resolved: Sendable, CustomTestStringConvertible {
    let today: String
    let period: RelativePeriod
    let start: String
    let end: String
    var testDescription: String { "\(today) \(period.token)" }
  }

  static let resolved: [Resolved] = [
    Resolved(today: "2026-03-31", period: .lastMonth, start: "2026-02-01", end: "2026-02-28"),
    Resolved(today: "2028-03-29", period: .lastMonth, start: "2028-02-01", end: "2028-02-29"),
    Resolved(today: "2026-05-31", period: .lastMonth, start: "2026-04-01", end: "2026-04-30"),
    Resolved(today: "2027-01-01", period: .lastMonth, start: "2026-12-01", end: "2026-12-31"),
    Resolved(today: "2027-01-01", period: .thisWeek, start: "2026-12-28", end: "2027-01-03"),
    Resolved(today: "2027-01-01", period: .lastWeek, start: "2026-12-21", end: "2026-12-27"),
    Resolved(today: "2027-01-01", period: .lastDays(7), start: "2026-12-26", end: "2027-01-01"),
    Resolved(today: "2027-01-01", period: .lastQuarter, start: "2026-10-01", end: "2026-12-31"),
    Resolved(today: "2027-01-01", period: .lastYear, start: "2026-01-01", end: "2026-12-31"),
    Resolved(today: "2026-12-31", period: .thisMonth, start: "2026-12-01", end: "2026-12-31"),
    Resolved(today: "2028-02-29", period: .thisMonth, start: "2028-02-01", end: "2028-02-29"),
    Resolved(today: "2028-03-01", period: .lastDays(2), start: "2028-02-29", end: "2028-03-01"),
    Resolved(today: "2027-03-01", period: .lastDays(2), start: "2027-02-28", end: "2027-03-01"),
    Resolved(today: "2026-12-07", period: .lastMonths(3), start: "2026-10-01", end: "2026-12-31"),
    Resolved(today: "2027-02-28", period: .lastMonths(2), start: "2027-01-01", end: "2027-02-28"),
  ]

  @Test("Periods by words on days written out by hand", arguments: resolved)
  func periodsOnDaysWrittenOutByHand(case value: Resolved) {
    let span = value.period.resolved(today: Self.day(value.today))
    #expect(span.start == Self.day(value.start))
    #expect(span.end == Self.day(value.end))
  }
}
