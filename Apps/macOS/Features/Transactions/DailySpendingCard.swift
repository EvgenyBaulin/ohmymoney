import AppCore
import SwiftUI

/// What «Расходы по дням» of the phone's «Операции» draws: the last days of the period shown, one
/// bar a day, and what they add up to. The core counts (`RecentSpending`); this only chooses the
/// days and hands it the snapshot.
enum DailySpending {
  /// The bars of the frame (5:7995): fourteen days, two weeks.
  static let dayCount = 14

  /// The series for the period the filters show: ending today, or — a past month — on its last
  /// day. Nothing is drawn for a period that is not a month in the past or the present: the
  /// last days up to today.
  static func series(
    of snapshot: DataSnapshot, filters: TransactionFilters
  ) -> RecentSpending {
    let today = snapshot.today
    var end = today
    if let month = OperationsMonth.shown(in: filters, today: today),
      month < today.monthKey
    {
      end = OperationsMonth.lastDay(of: month)
    }
    return RecentSpending.build(
      ledger: snapshot.ledger, end: end, today: today, count: dayCount,
      currency: snapshot.dataset.accountSettings.defaultCurrency,
      rubPerUnit: snapshot.planning.rubPerUnit)
  }
}

/// The numbers of the card (Figma 5:7991): 14 × 12 inside, 6 between its lines, the bars 16 wide
/// and 6 apart, the tallest 34, radius 5, the last one in the accent and the others at 30 % of
/// the bar colour.
enum DailySpendingMetrics {
  static let horizontal: CGFloat = 14
  static let vertical: CGFloat = 12
  static let lineGap: CGFloat = 6
  static let barWidth: CGFloat = 16
  static let barGap: CGFloat = 6
  static let tallest: CGFloat = 34
  static let barRadius: CGFloat = 5
  static let pastBarOpacity: Double = 0.3
  /// A day without spending still shows a stub so the row of bars reads as days; Figma draws only
  /// days with spending, the smallest 6.8 tall.
  static let emptyStub: CGFloat = 2
  static let title = AppFont.system(size: 12, weight: .medium)
  static let total = AppFont.system(size: 12, weight: .semibold).monospacedDigit()
}

struct DailySpendingCard: View {
  @Dependency(\.environment) private var environment
  @Environment(\.appTheme) private var theme
  let series: RecentSpending

  var body: some View {
    VStack(alignment: .leading, spacing: DailySpendingMetrics.lineGap) {
      HStack(alignment: .firstTextBaseline) {
        Text(verbatim: environment.language("operations.spendingByDay", table: "Transactions"))
          .appFont(DailySpendingMetrics.title)
          .secondaryInk()
        Spacer(minLength: 8)
        Text(verbatim: environment.money.rounded(series.total, currency: series.currency))
          .appFont(DailySpendingMetrics.total)
          .foregroundStyle(theme.contentPrimary)
      }
      HStack(alignment: .bottom, spacing: DailySpendingMetrics.barGap) {
        ForEach(series.days) { day in
          bar(day, isLast: day.day == series.end)
        }
      }
      .frame(height: DailySpendingMetrics.tallest, alignment: .bottom)
      .chartSummary(points)
    }
    .padding(.horizontal, DailySpendingMetrics.horizontal)
    .padding(.vertical, DailySpendingMetrics.vertical)
    .frame(maxWidth: .infinity, alignment: .leading)
    .background(theme.surfaceCard, in: .rect(cornerRadius: OperationsMetrics.phoneCardRadius))
    .shadow(
      color: .black.opacity(OperationsMetrics.phoneShadowOpacity),
      radius: OperationsMetrics.phoneShadowBlur / 2, y: OperationsMetrics.phoneShadowY
    )
    .accessibilityIdentifier("operations.spendingByDay")
  }

  private var points: [ChartSummary.Point] {
    series.days.map { day in
      ChartSummary.Point(
        label: environment.dates.dayTitle(
          day.day, today: environment.today,
          language: AppLanguageStrings(
            today: environment.language("common.today"),
            yesterday: environment.language("common.yesterday"))),
        valueText: environment.money.rounded(day.spent, currency: series.currency),
        value: day.spent.raw)
    }
  }

  private func bar(_ day: RecentSpending.Day, isLast: Bool) -> some View {
    let height = max(
      DailySpendingMetrics.emptyStub,
      DailySpendingMetrics.tallest * CGFloat(truncating: day.share as NSDecimalNumber))
    return RoundedRectangle(cornerRadius: DailySpendingMetrics.barRadius)
      .fill(isLast ? theme.accentDefault : theme.chartBar)
      .opacity(isLast ? 1 : DailySpendingMetrics.pastBarOpacity)
      .frame(width: DailySpendingMetrics.barWidth, height: height)
  }
}
