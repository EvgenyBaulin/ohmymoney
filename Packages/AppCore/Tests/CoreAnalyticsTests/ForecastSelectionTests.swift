import CoreKit
import Foundation
import Testing

@testable import CoreAnalytics

@Suite("Forecast selection and recency")
struct ForecastSelectionTests {
  @Test func shortHistoriesKeepTheRate() {
    let today = day("2026-09-20")
    for length in [0, 1, 27] {
      var sketch = Sketch()
      if length > 0 {
        for offset in 1...length { sketch.expense(today.adding(days: -offset).iso, "100") }
      }
      let remainder = MonthForecast.remainder(ledger: sketch.ledger, today: today)
      #expect(remainder.method == .rate)
      #expect(remainder.configuration.halfLife == .unweighted)
      #expect(remainder.lowData)
      #expect(remainder.p10 <= remainder.middle && remainder.middle <= remainder.p90)
      let spending = VariableSpending(ledger: sketch.ledger)
      for configuration in MonthForecast.Configuration.candidates {
        let forced = spending.remainder(today: today, configuration: configuration)
        #expect(forced.p10 >= .zero)
        #expect(forced.p10 <= forced.middle && forced.middle <= forced.p90)
      }
    }
  }

  @Test func aConstantHistoryChoosesThePerfectWindowInsteadOfTheRate() {
    var sketch = Sketch()
    let today = day("2026-09-20")
    for offset in 1...240 { sketch.expense(today.adding(days: -offset).iso, "100") }
    let report = ForecastBacktest.report(ledger: sketch.ledger, today: today)
    let selected = report.selected(fallback: .init(method: .rate))
    #expect(selected.method != .rate)
    #expect(selected.halfLife == .unweighted)
    #expect(report.overall.first { $0.configuration == selected }?.meanPinball == 0)
    let remainder = MonthForecast.remainder(ledger: sketch.ledger, today: today)
    #expect(remainder.method != .rate)
    #expect(remainder.middle == money("1000"))
  }

  @Test func fewerThanThreeOriginsKeepTheFallback() {
    var sketch = Sketch()
    let today = day("2026-09-01")
    for offset in 1...200 { sketch.expense(today.adding(days: -offset).iso, "100") }
    let report = ForecastBacktest.report(ledger: sketch.ledger, today: today, days: 3)
    #expect(report.overall.allSatisfy { $0.metrics.origins == 2 })
    let fallback = MonthForecast.Configuration(method: .weekday)
    #expect(report.selected(fallback: fallback) == fallback)
  }

  @Test func aSustainedChangeChoosesRecencyOverTheOldWindow() throws {
    var sketch = Sketch()
    let today = day("2026-09-01")
    for offset in 1...240 {
      let date = today.adding(days: -offset)
      sketch.expense(date.iso, date < day("2026-07-01") ? "100" : "200")
    }
    // Three completed origins, each with at least two months at the new pace. The old
    // window still includes the old pace; the recent weekday quantiles are exact.
    let report = ForecastBacktest.report(ledger: sketch.ledger, today: today, days: 4)
    let fallback = MonthForecast.Configuration(method: .weekday)
    let selected = report.selected(fallback: fallback)
    let line = try #require(report.overall.first { $0.configuration == selected })
    let old = try #require(report.overall.first { $0.configuration == fallback })
    #expect(line.metrics.origins == 3)
    #expect(selected.halfLife != .unweighted)
    #expect(line.meanPinball == 0)
    #expect(line.meanPinball < old.meanPinball)
  }

  @Test func weightedQuantilesFollowTheCumulativeWeight() {
    let sample: [(value: Decimal, weight: Decimal)] = [(0, 1), (100, 9)]
    #expect(ForecastWeights.quantile(sorted: sample, at: 0) == 0)
    #expect(ForecastWeights.quantile(sorted: sample, at: Decimal(1) / 10) == 0)
    #expect(ForecastWeights.quantile(sorted: sample, at: Decimal(1) / 2) == 100)
    #expect(ForecastWeights.quantile(sorted: sample, at: 1) == 100)
    #expect(ForecastWeights.quantile(sorted: [], at: Decimal(1) / 2) == nil)
    for halfLife in MonthForecast.HalfLife.allCases where halfLife != .unweighted {
      let weights = ForecastWeights.days(count: 90, halfLife: halfLife)
      #expect(weights.last == 1)
      #expect(zip(weights, weights.dropFirst()).allSatisfy { $0 <= $1 })
      let age = halfLife.rawValue
      #expect(abs(weights[89 - age] - Decimal(1) / 2) < Decimal(1) / 1_000_000)
    }
  }

  @Test func everyConfigurationKeepsOrderedQuantilesThroughMonthEnd() {
    var sketch = Sketch()
    let today = day("2026-09-01")
    for offset in 1...100 {
      sketch.expense(today.adding(days: -offset).iso, offset % 7 == 0 ? "9000" : "100")
    }
    let spending = VariableSpending(ledger: sketch.ledger)
    for date in [today, day("2026-09-29"), day("2026-09-30")] {
      for configuration in MonthForecast.Configuration.candidates {
        let remainder = spending.remainder(today: date, configuration: configuration)
        #expect(remainder.p10 >= .zero)
        #expect(remainder.p10 <= remainder.middle && remainder.middle <= remainder.p90)
        #expect(remainder.configuration == configuration)
        if date.day == 30 { #expect(remainder.p90 == .zero) }
      }
    }
  }

  @Test func refundsNeverProduceNegativeOrUnorderedForecasts() {
    var sketch = Sketch()
    let today = day("2026-09-20")
    for offset in 1...90 {
      sketch.expense(today.adding(days: -offset).iso, "100")
      if offset % 3 == 0 { sketch.entries[sketch.entries.count - 1].transaction.kind = .refund }
    }
    let spending = VariableSpending(ledger: sketch.ledger)
    for configuration in MonthForecast.Configuration.candidates {
      let remainder = spending.remainder(today: today, configuration: configuration)
      #expect(remainder.p10 >= .zero)
      #expect(remainder.p10 <= remainder.middle && remainder.middle <= remainder.p90)
    }
  }

  @Test func aMinimumWindowWrapsWhenTheRemainingMonthIsLonger() {
    var sketch = Sketch()
    let today = day("2026-10-01")
    for offset in 1...28 { sketch.expense(today.adding(days: -offset).iso, "100") }
    let spending = VariableSpending(ledger: sketch.ledger)
    for configuration in MonthForecast.Configuration.candidates where configuration.method != .rate
    {
      let remainder = spending.remainder(today: today, configuration: configuration)
      #expect(remainder.windowDays == 28)
      #expect(remainder.daysLeft == 30)
      #expect(!remainder.lowData)
      #expect(remainder.p10 == money("3000"))
      #expect(remainder.middle == money("3000"))
      #expect(remainder.p90 == money("3000"))
    }
    #expect(spending.remainder(today: today).method == .window)
  }

  @Test func theSelectionCacheIncludesHistoricalScheduledPaymentExclusions() {
    var sketch = Sketch()
    let today = day("2026-09-20")
    for offset in 1...240 { sketch.expense(today.adding(days: -offset).iso, "100") }
    let baseline = VariableSpending(ledger: sketch.ledger)
    sketch.expense("2026-08-15", "50000")
    let operation = sketch.entries.last?.transaction.id
    let cache = ForecastBacktestCache()
    let plain = ForecastBacktest.cached(spending: baseline, today: today, cache: cache)
    let exclusions = Set([operation].compactMap { $0 })
    let matched = VariableSpending(ledger: sketch.ledger, scheduledOperations: exclusions)
    let reused = ForecastBacktest.cached(spending: matched, today: today, cache: cache)
    #expect(reused == plain)
    #expect(cache.counts.hits == 1 && cache.counts.misses == 1)
    let included = VariableSpending(ledger: sketch.ledger)
    let changed = ForecastBacktest.cached(spending: included, today: today, cache: cache)
    #expect(cache.counts.misses == 2)
    #expect(changed.evaluation != plain.evaluation)
    #expect(
      MonthForecast.remainder(
        ledger: sketch.ledger, today: today, scheduledOperations: exclusions
      ).configuration == plain.configuration)
  }
}
