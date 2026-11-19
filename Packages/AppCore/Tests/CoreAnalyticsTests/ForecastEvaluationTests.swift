import CoreKit
import CoreSample
import Foundation
import Testing

@testable import CoreAnalytics

@Suite("Forecast evaluation report")
struct ForecastEvaluationTests {
  @Test(arguments: SyntheticCase.all)
  func reportsEveryCandidateOnSeveralSyntheticHistories(_ testCase: SyntheticCase) throws {
    let (set, ledger) = try Synthetic.load(testCase)
    let report = ForecastBacktest.report(ledger: ledger, today: set.lastDay)
    print("seed=\(testCase.seed) months=\(testCase.months)\n\(report.text)")
    #expect(report.overall.map(\.configuration) == MonthForecast.Configuration.candidates)
    #expect(report.months.map(\.month) == report.months.map(\.month).sorted())
    #expect(report.overall.allSatisfy { $0.metrics.origins > 0 })
    for (index, line) in report.overall.enumerated() {
      let monthly = report.months.map { $0.lines[index] }
      #expect(line.metrics.origins == monthly.reduce(0) { $0 + $1.metrics.origins })
      #expect(line.coveredOrigins == monthly.reduce(0) { $0 + $1.coveredOrigins })
      #expect(line.percentageOrigins == monthly.reduce(0) { $0 + $1.percentageOrigins })
      #expect(
        line.metrics.coverageBp
          == Shares.basisPoints(
            line.coveredOrigins, of: line.metrics.origins))
      #expect((0...10_000).contains(line.metrics.coverageBp))
      #expect(line.meanPinball >= 0)
      let weightedPinball =
        monthly.reduce(Decimal(0)) {
          $0 + $1.meanPinball * Decimal($1.metrics.origins)
        } / Decimal(line.metrics.origins)
      #expect(abs(line.meanPinball - weightedPinball) < Decimal(1) / 1_000_000)
      if let percentage = line.meanAbsolutePercentageError {
        let weightedPercentage =
          monthly.reduce(Decimal(0)) {
            $0 + ($1.meanAbsolutePercentageError ?? 0) * Decimal($1.percentageOrigins)
          } / Decimal(line.percentageOrigins)
        #expect(abs(percentage - weightedPercentage) < Decimal(1) / 1_000_000)
      }
    }

    // Recount inclusively from the quantiles, independently of the report accumulator.
    let spending = VariableSpending(ledger: ledger)
    var covered = Array(repeating: 0, count: report.overall.count)
    var origins = 0
    for back in 1...ForecastBacktest.days {
      let origin = set.lastDay.adding(days: -back)
      guard origin.monthKey.lastDay < set.lastDay, origin < origin.monthKey.lastDay,
        spending.windowDays(today: origin) >= MonthForecast.weekdayWindow
      else { continue }
      origins += 1
      let actual = spending.sum(
        from: origin.dayNumber + 1, through: origin.monthKey.lastDay.dayNumber)
      for (index, remainder) in spending.remainders(
        today: origin, configurations: MonthForecast.Configuration.candidates
      ).enumerated() {
        #expect(remainder.p10 >= .zero)
        #expect(remainder.p10 <= remainder.middle && remainder.middle <= remainder.p90)
        if actual >= remainder.p10.decimal && actual <= remainder.p90.decimal {
          covered[index] += 1
        }
      }
    }
    #expect(report.overall.allSatisfy { $0.metrics.origins == origins })
    #expect(report.overall.map(\.coveredOrigins) == covered)
  }

  @Test func zeroActualsHaveNoPercentageButStillCountForCoverageAndSelection() {
    var sketch = Sketch()
    sketch.expense("2026-01-01", "987654.321")
    let report = ForecastBacktest.report(ledger: sketch.ledger, today: day("2026-09-01"))
    #expect(report.overall.allSatisfy { $0.metrics.origins > 0 })
    #expect(report.overall.allSatisfy { $0.percentageOrigins == 0 })
    #expect(report.overall.allSatisfy { $0.meanAbsolutePercentageError == nil })
    #expect(report.overall.allSatisfy { $0.pinballPercent == nil })
    #expect(report.overall.allSatisfy { $0.metrics.coverageBp == 10_000 })
    #expect(!report.text.contains("987654"))
    #expect(report.text.contains("n/a"))
  }

  @Test func constantDaysHaveHandCalculatedErrorAndInclusiveCoverage() throws {
    var sketch = Sketch()
    let today = day("2026-09-01")
    for offset in 1...200 { sketch.expense(today.adding(days: -offset).iso, "100") }
    let report = ForecastBacktest.report(ledger: sketch.ledger, today: today, days: 3)
    let rate = try #require(report.overall.first { $0.configuration.method == .rate })
    // August 29 and 30 leave 200 and 100. The pace predicts both exactly, while the
    // ±50% interval costs 5% of the actual at each outer quantile, zero at the middle.
    #expect(rate.metrics.origins == 2)
    #expect(rate.meanAbsolutePercentageError == 0)
    #expect(abs((rate.pinballPercent ?? 0) - Decimal(10) / 3) < Decimal(1) / 1_000_000)
    #expect(rate.coveredOrigins == 2)
    #expect(rate.metrics.coverageBp == 10_000)
    #expect(report.months.map(\.month) == [today.monthKey.previous])
  }

  @Test func nonpositiveHorizonAndEmptyHistoryProduceAnEmptyReport() {
    for days in [-1, 0, 180] {
      let report = ForecastBacktest.report(
        ledger: Sketch().ledger, today: day("2026-09-20"), days: days)
      #expect(report.months.isEmpty)
      #expect(report.overall.allSatisfy { $0.metrics.origins == 0 })
      #expect(report.selected(fallback: .init(method: .rate)) == .init(method: .rate))
    }
  }
}
