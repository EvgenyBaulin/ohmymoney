import CoreAccounting
import CoreKit
import Foundation

/// «Расходы по дням» of the phone's «Операции»: my spending of each of the last days of the period
/// shown, one bar a day. A day's figure is the calendar's (`SpendingCalendar`): my expenses by the
/// ledger's rule (a part for somebody else only once written off, a refund taken back in the
/// purchase) without the difference of a reconciliation, in rubles turned into the default
/// currency at today's rate and rounded once to whole units.
public struct RecentSpending: Hashable, Sendable {
  public struct Day: Hashable, Sendable, Identifiable {
    public var day: DateOnly
    /// My spending of the day in `currency`, whole units; zero for a day without spending.
    public var spent: AmountE4
    /// How tall the bar is against the tallest day, from 0 to 1; zero when no day had spending.
    public var share: Decimal
    public var id: DateOnly { day }
  }

  /// The last day of the series.
  public var end: DateOnly
  public var currency: CurrencyCode
  /// The days in order, the last one is `end`.
  public var days: [Day]
  /// What the days add up to.
  public var total: AmountE4

  /// The `count` days ending on `end` (a day ahead is cut to `today`: nothing is spent yet).
  public static func build(
    ledger: Ledger, end: DateOnly, today: DateOnly, count: Int,
    currency target: CurrencyCode = .rub, rubPerUnit: [CurrencyCode: Decimal] = [:]
  ) -> RecentSpending {
    let last = min(end, today)
    let first = last.adding(days: -(count - 1))
    let currency =
      SpendingCalendar.rate(of: target, in: rubPerUnit) == nil ? CurrencyCode.rub : target
    var spentRub: [Int: AmountE4] = [:]
    for row in ledger.rows(in: DayRange(first, last))
    where !OverviewSummary.isCountDifference(row) {
      spentRub[row.dayNumber, default: .zero] += row.contribution
    }
    var amounts: [(DateOnly, AmountE4)] = []
    for offset in 0..<count {
      let day = first.adding(days: offset)
      let rub = spentRub[day.dayNumber] ?? .zero
      amounts.append(
        (day, SpendingCalendar.convert(rub, to: currency, rubPerUnit: rubPerUnit) ?? rub))
    }
    let tallest = amounts.map { $0.1.raw }.max() ?? 0
    let days = amounts.map { day, spent in
      Day(
        day: day, spent: spent,
        share: tallest > 0 && spent.raw > 0 ? Decimal(spent.raw) / Decimal(tallest) : 0)
    }
    return RecentSpending(
      end: last, currency: currency, days: days, total: AmountE4.sum(amounts.map(\.1)))
  }
}
