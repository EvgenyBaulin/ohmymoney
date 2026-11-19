import CoreKit
import Foundation

extension ForecastBacktest {
  /// Comparable candidates share exactly the same origins and actual remainders.
  public struct Evaluation: Hashable, Sendable {
    public var configuration: MonthForecast.Configuration
    public var metrics: Metrics
    /// Unrounded mean of the three pinball losses, in rubles, used only for selection.
    public var meanPinball: Decimal
    /// MAPE and mean pinball / actual × 100 exclude zero actuals; the count is explicit.
    public var percentageOrigins: Int
    public var meanAbsolutePercentageError: Decimal?
    public var pinballPercent: Decimal?
    public var coveredOrigins: Int
  }

  public struct MonthEvaluation: Hashable, Sendable {
    public var month: MonthKey
    public var lines: [Evaluation]
  }

  public struct Report: Hashable, Sendable {
    public var overall: [Evaluation]
    public var months: [MonthEvaluation]

    public init(overall: [Evaluation] = [], months: [MonthEvaluation] = []) {
      self.overall = overall
      self.months = months
    }

    /// A strict improvement is required. Ties retain the length-based fallback, then the
    /// stable candidate order. All candidates must have at least three common origins.
    public func selected(fallback: MonthForecast.Configuration) -> MonthForecast.Configuration {
      guard let baseline = overall.first(where: { $0.configuration == fallback }),
        baseline.metrics.origins >= 3,
        overall.allSatisfy({ $0.metrics.origins == baseline.metrics.origins })
      else { return fallback }
      var best = baseline
      for line in overall where line.meanPinball < best.meanPinball { best = line }
      return best.configuration
    }

    /// Safe to paste into a journal: method tokens, calendar months, percentages and counts.
    /// Monetary errors never pass through this formatter, including when actual is zero.
    public var text: String {
      var rows = [
        "month method halfLifeDays origins percentageOrigins MAPE% pinball% coverage% covered"
      ]
      func percent(_ value: Decimal?) -> String {
        guard var value else { return "n/a" }
        var rounded = Decimal()
        NSDecimalRound(&rounded, &value, 2, .plain)
        return NSDecimalNumber(decimal: rounded).stringValue
      }
      func append(_ period: String, _ lines: [Evaluation]) {
        for line in lines {
          rows.append(
            [
              period, line.configuration.method.rawValue,
              String(line.configuration.halfLife.rawValue), String(line.metrics.origins),
              String(line.percentageOrigins), percent(line.meanAbsolutePercentageError),
              percent(line.pinballPercent), percent(Decimal(line.metrics.coverageBp) / 100),
              String(line.coveredOrigins),
            ].joined(separator: " "))
        }
      }
      for month in months { append(month.month.iso, month.lines) }
      append("all", overall)
      return rows.joined(separator: "\n")
    }
  }

  /// Pure rolling-origin report, grouped by the month being forecast and over all origins.
  /// Only completed months count; forecasts never see days after their own origin.
  public static func report(
    ledger: Ledger, today: DateOnly, days: Int = ForecastBacktest.days,
    scheduledOperations: Set<UUID> = []
  ) -> Report {
    report(
      spending: VariableSpending(ledger: ledger, scheduledOperations: scheduledOperations),
      today: today, days: days)
  }

  static func report(spending: VariableSpending, today: DateOnly, days: Int) -> Report {
    let candidates = MonthForecast.Configuration.candidates
    var total = candidates.map { _ in EvaluationAccumulator() }
    var months: [MonthKey: [EvaluationAccumulator]] = [:]
    if days > 0 {
      for back in stride(from: days, through: 1, by: -1) {
        let origin = today.adding(days: -back)
        let month = origin.monthKey
        guard month.lastDay < today, origin < month.lastDay,
          spending.windowDays(today: origin) >= MonthForecast.weekdayWindow
        else { continue }
        let actual = spending.sum(from: origin.dayNumber + 1, through: month.lastDay.dayNumber)
        let forecasts = spending.remainders(today: origin, configurations: candidates)
        var monthly = months[month] ?? candidates.map { _ in EvaluationAccumulator() }
        for index in candidates.indices {
          total[index].add(forecast: forecasts[index], actual: actual)
          monthly[index].add(forecast: forecasts[index], actual: actual)
        }
        months[month] = monthly
      }
    }
    func lines(_ values: [EvaluationAccumulator]) -> [Evaluation] {
      zip(candidates, values).map { $0.1.evaluation(configuration: $0.0) }
    }
    return Report(
      overall: lines(total),
      months: months.keys.sorted().map {
        MonthEvaluation(month: $0, lines: lines(months[$0] ?? []))
      })
  }
}

private struct EvaluationAccumulator {
  var origins = 0
  var percentageOrigins = 0
  var covered = 0
  var absolute = Decimal(0)
  var absolutePercentage = Decimal(0)
  var pinballPercentage = Decimal(0)
  var losses = [Decimal(0), Decimal(0), Decimal(0)]

  mutating func add(forecast: MonthForecast.Remainder, actual: Decimal) {
    origins += 1
    let error = abs(actual - forecast.middle.decimal)
    absolute += error
    var loss = Decimal(0)
    for (index, pair) in [
      (Decimal(1) / 10, forecast.p10), (Decimal(1) / 2, forecast.middle),
      (Decimal(9) / 10, forecast.p90),
    ].enumerated() {
      let value = ForecastBacktest.pinball(actual: actual, predicted: pair.1.decimal, at: pair.0)
      losses[index] += value
      loss += value
    }
    if actual >= forecast.p10.decimal && actual <= forecast.p90.decimal { covered += 1 }
    if actual != 0 {
      percentageOrigins += 1
      absolutePercentage += error / abs(actual) * 100
      pinballPercentage += loss / 3 / abs(actual) * 100
    }
  }

  func evaluation(configuration: MonthForecast.Configuration) -> ForecastBacktest.Evaluation {
    let count = Decimal(max(1, origins))
    return ForecastBacktest.Evaluation(
      configuration: configuration,
      metrics: .init(
        origins: origins, mae: .rounded(absolute / count),
        pinball10: .rounded(losses[0] / count), pinball50: .rounded(losses[1] / count),
        pinball90: .rounded(losses[2] / count), coverageBp: Shares.basisPoints(covered, of: origins)
      ),
      meanPinball: losses.reduce(0, +) / count / 3, percentageOrigins: percentageOrigins,
      meanAbsolutePercentageError: percentageOrigins > 0
        ? absolutePercentage / Decimal(percentageOrigins) : nil,
      pinballPercent: percentageOrigins > 0 ? pinballPercentage / Decimal(percentageOrigins) : nil,
      coveredOrigins: covered)
  }
}
