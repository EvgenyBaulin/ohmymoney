import CoreAccounting
import CoreAnalytics
import CoreKit
import Foundation

/// Historical points use counted balances; only the future portion interpolates the forecast band.
public struct AccountBalanceChart: Hashable, Sendable {
  public struct Point: Hashable, Sendable {
    public var day: Int
    public var middle: AmountE4
    public var low: AmountE4
    public var high: AmountE4

    public init(day: Int, middle: AmountE4, low: AmountE4? = nil, high: AmountE4? = nil) {
      self.day = day
      self.middle = middle
      self.low = low ?? middle
      self.high = high ?? middle
    }
  }

  public var actual: [Point]
  public var projection: [Point]
  public var dayCount: Int

  public init(actual: [Point], today: Int, dayCount: Int, end: AccountForecast.Band?) {
    self.actual = actual
    self.dayCount = dayCount
    projection = []
    guard let start = actual.last, let end, today < dayCount else { return }
    for day in today...dayCount {
      let share = Decimal(day - today) / Decimal(dayCount - today)
      func interpolate(_ target: AmountE4) -> AmountE4 {
        let raw =
          Decimal(start.middle.raw) + (Decimal(target.raw) - Decimal(start.middle.raw)) * share
        return AmountE4(raw: (try? DecimalMath.int64(rounding: raw)) ?? start.middle.raw)
      }
      projection.append(
        Point(
          day: day, middle: interpolate(end.middle),
          low: interpolate(end.low), high: interpolate(end.high)))
    }
  }

  public static func build(
    balances: AccountBalances, forecast: AccountForecast, accountIds: Set<UUID>,
    rates: [CurrencyCode: Decimal], calendar: CalendarContext, currency: CurrencyCode = .rub,
    combined: Bool = false
  ) -> AccountBalanceChart {
    let lines = forecast.sections.flatMap(\.lines).filter {
      accountIds.contains($0.key.accountId) && $0.status == .ready
        && (combined ? $0.balanceRub != nil : $0.key.currency == currency)
    }
    let today = forecast.computedFor
    var actual: [Point] = []
    for day in 1...today.day {
      let date = DateOnly(year: today.year, month: today.month, day: day)
      let instant = calendar.startOfDay(date.adding(days: 1)).addingTimeInterval(-0.001)
      var values: [AmountE4] = []
      var complete = !lines.isEmpty
      for line in lines {
        guard
          let value = day == today.day ? line.flows.now : balances.balance(line.key, at: instant),
          let rate = combined
            ? (line.key.currency == .rub ? Decimal(1) : rates[line.key.currency]) : Decimal(1)
        else { complete = false; break }
        guard let converted = try? AmountE4(decimal: value.decimal * rate) else {
          complete = false
          break
        }
        values.append(converted)
      }
      if complete {
        actual.append(Point(day: day, middle: AmountE4.sum(values)))
      }
    }
    var bands: [AccountForecast.Band] = []
    for line in lines {
      if let band = combined ? line.balanceRub : line.balance {
        let correction = combined ? line.internalTransfersAheadRub : .zero
        bands.append(
          .init(
            low: band.low - correction, middle: band.middle - correction,
            high: band.high - correction))
      }
    }
    let end: AccountForecast.Band? =
      bands.isEmpty
      ? nil
      : .init(
        low: AmountE4.sum(bands.map(\.low)), middle: AmountE4.sum(bands.map(\.middle)),
        high: AmountE4.sum(bands.map(\.high)))
    return AccountBalanceChart(
      actual: actual, today: today.day,
      dayCount: forecast.through.day, end: end)
  }
}
