import CoreAnalytics
import CoreKit
import Foundation

/// «Моя инфляция»: how much more the owner's own spending on the same things cost over the
/// last twelve months than over the twelve before, next to the official figure.
///
/// The rule, kept simple on purpose:
/// - The window ends with the last complete month before today (`windowEnd`); it is the twelve
///   months up to it, and each of its months is compared with the same month a year earlier.
/// - Only months whose twin lies inside the history count (a twin before the first operation
///   would be an empty month, and its absence would read as a rise): with fewer than 13 months
///   of history there is no pair and the answer is `nil`.
/// - «The same things» are the pairs (category, place) that were spent on in the compared
///   months of both years: spending on a pair that appeared or vanished is not a change of
///   price, and is left out.
/// - The result is the change of the total of those pairs, in percent, taken from my expenses
///   of the ledger (refunds off, parts for others only once written off), in rubles. Amounts
///   are summed as `Decimal`; no `Double` is involved.
/// This is the owner's own measure of «how much more my usual spending costs», not a price
/// index: a changed quantity moves it as a changed price does.
public struct MyInflation: Hashable, Sendable {
  /// The change of the owner's spending on the same things, in percent (9.1 is 9.1 %); `nil`
  /// when the history is too short or nothing was spent on the same thing in both years.
  public var percent: Decimal?
  /// The official year-on-year change for the latest month the table holds up to `windowEnd`.
  public var officialPercent: Decimal?
  /// The month the official figure is for; `nil` when the table holds none.
  public var officialMonth: MonthKey?
  /// The last month of the twelve compared.
  public var windowEnd: MonthKey
  /// How many months of the window had a twin in the history.
  public var pairedMonths: Int
  /// How many (category, place) pairs were spent on in both years.
  public var matchedPairs: Int

  public init(
    percent: Decimal?, officialPercent: Decimal?, officialMonth: MonthKey?, windowEnd: MonthKey,
    pairedMonths: Int, matchedPairs: Int
  ) {
    self.percent = percent
    self.officialPercent = officialPercent
    self.officialMonth = officialMonth
    self.windowEnd = windowEnd
    self.pairedMonths = pairedMonths
    self.matchedPairs = matchedPairs
  }

  /// The months compared: 12.
  public static let window = 12

  /// What the pair of an operation part is: its category and place.
  private struct Thing: Hashable {
    var category: UUID?
    var place: UUID?
  }

  public static func compute(
    ledger: Ledger, today: DateOnly, official: OfficialInflation = .builtIn
  ) -> MyInflation {
    let end = today.monthKey.adding(months: -1)
    let (officialMonth, officialPercent) = officialFigure(official, upTo: end)
    var result = MyInflation(
      percent: nil, officialPercent: officialPercent, officialMonth: officialMonth,
      windowEnd: end, pairedMonths: 0, matchedPairs: 0)
    guard let first = ledger.firstDay else { return result }
    let firstMonth = first.monthKey
    let months = MonthKey.range(end.adding(months: -(window - 1)), through: end)
      .filter { $0.adding(months: -12) >= firstMonth }
    guard !months.isEmpty else { return result }
    result.pairedMonths = months.count

    var recent: [Thing: Decimal] = [:]
    var before: [Thing: Decimal] = [:]
    for month in months {
      add(ledger, month: month, to: &recent)
      add(ledger, month: month.adding(months: -12), to: &before)
    }
    var recentTotal = Decimal.zero
    var beforeTotal = Decimal.zero
    var matched = 0
    for (thing, now) in recent {
      guard now > 0, let was = before[thing], was > 0 else { continue }
      recentTotal += now
      beforeTotal += was
      matched += 1
    }
    result.matchedPairs = matched
    guard beforeTotal > 0 else { return result }
    result.percent = (recentTotal - beforeTotal) / beforeTotal * 100
    return result
  }

  private static func add(_ ledger: Ledger, month: MonthKey, to totals: inout [Thing: Decimal]) {
    for row in ledger.rows(in: DayRange(month.firstDay, month.lastDay))
    where !row.contribution.isZero && !row.isGoalContribution
      && !OverviewSummary.isCountDifference(row)
    {
      totals[Thing(category: row.categoryId, place: row.placeId), default: 0] +=
        row.contribution.decimal
    }
  }

  /// The year-on-year figure of the latest month up to `end` that the table holds in full.
  private static func officialFigure(
    _ official: OfficialInflation, upTo end: MonthKey
  ) -> (MonthKey?, Decimal?) {
    var month = end
    // The table lags the calendar by a few months; look back a year at most.
    for _ in 0..<12 {
      if let percent = official.yearOnYearPercent(year: month.year, month: month.month) {
        return (month, percent)
      }
      month = month.adding(months: -1)
    }
    return (nil, nil)
  }
}
