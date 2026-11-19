import CoreKit
import Foundation
import Synchronization

/// A backtest of the forecast with a rolling origin, scored by MAE and pinball loss; the
/// result is shown in «Model quality».
///
/// Every day of the last half-year is taken in turn as if it were today: the forecast is made
/// from the history up to that day only, and compared with what the rest of that month
/// actually cost. Nothing after the origin is ever looked at — that is the whole point, and
/// it is why the forecast has to be a function of a day and not of «now».
public struct ForecastBacktest: Hashable, Sendable {
  /// What one way of forecasting scored.
  public struct Metrics: Hashable, Sendable {
    /// Days taken as an origin. Zero means the history is too short to say anything.
    public var origins: Int
    /// Mean absolute error of the middle, in rubles.
    public var mae: AmountE4
    /// The pinball loss of P10, P50 and P90 — what a quantile is actually scored by: being
    /// above the true value costs a tenth as much as being below it, at P10, and nine times
    /// as much at P90.
    public var pinball10: AmountE4
    public var pinball50: AmountE4
    public var pinball90: AmountE4
    /// How often the month landed inside [P10, P90], in basis points. The interval is built
    /// to hold four times out of five, so the target is 8 000.
    public var coverageBp: Int

    public init(
      origins: Int = 0, mae: AmountE4 = .zero, pinball10: AmountE4 = .zero,
      pinball50: AmountE4 = .zero, pinball90: AmountE4 = .zero, coverageBp: Int = 0
    ) {
      self.origins = origins
      self.mae = mae
      self.pinball10 = pinball10
      self.pinball50 = pinball50
      self.pinball90 = pinball90
      self.coverageBp = coverageBp
    }
  }

  public struct Line: Hashable, Sendable {
    public var method: MonthForecast.Method
    public var metrics: Metrics

    public init(method: MonthForecast.Method, metrics: Metrics) {
      self.method = method
      self.metrics = metrics
    }
  }

  /// The best weighting of each method, in `MonthForecast.Method.allCases` order.
  /// `evaluation` also keeps every unweighted baseline and every recency candidate.
  public var lines: [Line]
  /// Days of history the origins were taken from.
  public var days: Int
  /// What a forecast made today would actually use.
  public var chosen: MonthForecast.Method
  public var configuration: MonthForecast.Configuration
  public var evaluation: Report

  public init(
    lines: [Line] = [], days: Int = 0, chosen: MonthForecast.Method = .rate,
    configuration: MonthForecast.Configuration? = nil, evaluation: Report = Report()
  ) {
    self.lines = lines
    self.days = days
    self.chosen = configuration?.method ?? chosen
    self.configuration = configuration ?? .init(method: chosen)
    self.evaluation = evaluation
  }

  public func metrics(of method: MonthForecast.Method) -> Metrics? {
    lines.first { $0.method == method }?.metrics
  }

  /// Nothing was measured: too little history.
  public var isEmpty: Bool { lines.allSatisfy { $0.metrics.origins == 0 } }

  /// Whether the selected method improves the middle-only MAE over the plain rate.
  /// Selection itself minimizes pinball loss across all three quantiles.
  public var beatsTheRate: Bool {
    guard let chosen = metrics(of: chosen), let rate = metrics(of: .rate),
      chosen.origins > 0, rate.origins > 0
    else { return false }
    return chosen.mae < rate.mae
  }

  public static let days = 180

  /// The rolling-origin backtest over the last `days` days.
  ///
  /// An origin counts only when every method could have been used on it — the window has to
  /// reach the two months the weekday method needs — so the three lines are scored on exactly
  /// the same days and can be compared at all.
  public static func run(
    ledger: Ledger, today: DateOnly, days: Int = ForecastBacktest.days,
    scheduledOperations: Set<UUID> = []
  ) -> ForecastBacktest {
    run(
      spending: VariableSpending(ledger: ledger, scheduledOperations: scheduledOperations),
      today: today, days: days)
  }

  private static func run(
    spending: VariableSpending, today: DateOnly, days: Int
  ) -> ForecastBacktest {
    let evaluation = report(spending: spending, today: today, days: days)
    let fallback = MonthForecast.Configuration(
      method: spending.method(
        windowDays: spending.windowDays(today: today)))
    let configuration =
      spending.windowDays(today: today) < MonthForecast.minimumWindow
      ? MonthForecast.Configuration(method: .rate) : evaluation.selected(fallback: fallback)
    let lines = MonthForecast.Method.allCases.map { method in
      let candidates = evaluation.overall.filter { $0.configuration.method == method }
      let best = candidates.min { $0.meanPinball < $1.meanPinball }
      return Line(method: method, metrics: best?.metrics ?? Metrics())
    }
    return ForecastBacktest(
      lines: lines, days: days, configuration: configuration, evaluation: evaluation)
  }

  /// `run`, unless the same answer has been worked out already.
  ///
  /// Every origin of the backtest is a day of an earlier month — a month that is not over has
  /// no answer to score against — and a forecast reads nothing after its origin, so the days of
  /// the month `today` is in change nothing but `today` itself. What decides is the day, and
  /// the spending of the days before the month: operations written this month, which is nearly
  /// every write, leave the answer as it was, and a past month edited does not.
  public static func cached(
    ledger: Ledger, today: DateOnly, days: Int = ForecastBacktest.days,
    scheduledOperations: Set<UUID> = [],
    cache: ForecastBacktestCache = .shared
  ) -> ForecastBacktest {
    cached(
      spending: VariableSpending(ledger: ledger, scheduledOperations: scheduledOperations),
      today: today, days: days, cache: cache)
  }

  static func cached(
    spending: VariableSpending, today: DateOnly, days: Int = ForecastBacktest.days,
    cache: ForecastBacktestCache = .shared
  ) -> ForecastBacktest {
    let key = ForecastBacktestCache.Key(
      today: today, days: days,
      history: spending.fingerprint(before: today.monthKey.firstDay.dayNumber))
    if let known = cache.answer(for: key) { return known }
    let result = run(spending: spending, today: today, days: days)
    cache.keep(result, for: key)
    return result
  }

  static func score(_ samples: [(forecast: MonthForecast.Remainder, actual: Decimal)]) -> Metrics {
    guard !samples.isEmpty else { return Metrics() }
    let count = Decimal(samples.count)
    var absolute = Decimal(0)
    var losses = [Decimal(0), Decimal(0), Decimal(0)]
    var inside = 0
    for sample in samples {
      let middle = sample.forecast.middle.decimal
      let low = sample.forecast.p10.decimal
      let high = sample.forecast.p90.decimal
      absolute += abs(sample.actual - middle)
      for (index, pair) in [
        (Decimal(1) / 10, low), (Decimal(1) / 2, middle), (Decimal(9) / 10, high),
      ]
      .enumerated() {
        losses[index] += pinball(actual: sample.actual, predicted: pair.1, at: pair.0)
      }
      if sample.actual >= low && sample.actual <= high { inside += 1 }
    }
    return Metrics(
      origins: samples.count, mae: AmountE4.rounded(absolute / count),
      pinball10: AmountE4.rounded(losses[0] / count),
      pinball50: AmountE4.rounded(losses[1] / count),
      pinball90: AmountE4.rounded(losses[2] / count),
      coverageBp: Shares.basisPoints(inside, of: samples.count))
  }

  /// Being under the truth costs `q`, being over it costs `1 − q`: at P90 an underestimate
  /// hurts nine times as much as an overestimate, which is what makes it a 90th percentile
  /// and not just a large number.
  static func pinball(actual: Decimal, predicted: Decimal, at probability: Decimal) -> Decimal {
    actual >= predicted
      ? probability * (actual - predicted) : (1 - probability) * (predicted - actual)
  }
}

extension Shares {
  /// A count out of a total, in basis points; 10 000 is all of them.
  static func basisPoints(_ part: Int, of whole: Int) -> Int {
    guard whole > 0 else { return 0 }
    return Int((Int64(part) * Int64(Shares.whole) + Int64(whole) / 2) / Int64(whole))
  }
}

/// The last answers of the backtest, by the day and the history they were worked out for.
public final class ForecastBacktestCache: Sendable {
  public struct Key: Hashable, Sendable {
    var today: DateOnly
    var days: Int
    var history: Int
  }

  public static let shared = ForecastBacktestCache()

  private struct Held {
    var answers: [Key: ForecastBacktest] = [:]
    var hits = 0
    var misses = 0
  }

  private let held = Mutex(Held())

  public init() {}

  /// How many answers came from the cache and how many were worked out.
  public var counts: (hits: Int, misses: Int) { held.withLock { ($0.hits, $0.misses) } }

  func answer(for key: Key) -> ForecastBacktest? {
    held.withLock { held in
      if let known = held.answers[key] {
        held.hits += 1
        return known
      }
      held.misses += 1
      return nil
    }
  }

  func keep(_ answer: ForecastBacktest, for key: Key) {
    held.withLock { held in
      // The newest day only: an answer of another day is never asked for again.
      held.answers = held.answers.filter { $0.key.today == key.today }
      held.answers[key] = answer
    }
  }
}
