import CoreKit
import Foundation
import Testing

@testable import CorePlanning

struct AccountBalanceChartTests {
  @Test func projectionKeepsTheActualHistoryAndEndsAtTheExactBand() {
    let actual = [
      AccountBalanceChart.Point(day: 1, middle: AmountE4(raw: 10_001)),
      AccountBalanceChart.Point(day: 2, middle: AmountE4(raw: 9_001)),
    ]
    let end = AccountForecast.Band(
      low: AmountE4(raw: 3_000),
      middle: AmountE4(raw: 6_002), high: AmountE4(raw: 12_000))
    let model = AccountBalanceChart(actual: actual, today: 2, dayCount: 5, end: end)
    #expect(model.actual == actual)
    #expect(model.projection.map(\.day) == [2, 3, 4, 5])
    #expect(model.projection.first?.middle == actual.last?.middle)
    #expect(model.projection.last?.middle == end.middle)
    #expect(model.projection.last?.low == end.low)
    #expect(model.projection.last?.high == end.high)
    #expect(model.projection.allSatisfy { $0.low <= $0.middle && $0.middle <= $0.high })
  }

  @Test func noAnchorNeverInventsABalanceOrAProjection() {
    let model = AccountBalanceChart(
      actual: [], today: 12, dayCount: 31,
      end: .init(low: .zero, middle: AmountE4(whole: 10), high: AmountE4(whole: 20)))
    #expect(model.actual.isEmpty)
    #expect(model.projection.isEmpty)
  }

  @Test func lastDayNeedsNoFuturePoints() {
    let model = AccountBalanceChart(
      actual: [.init(day: 28, middle: .zero)],
      today: 28, dayCount: 28, end: .init(low: .zero, middle: .zero, high: .zero))
    #expect(model.projection.isEmpty)
  }

  @Test func historicalPointsStartAtTheFirstCountAndUseRealMovements() {
    let fx = ForecastFx.example()
    let planning = PlanningSnapshot.build(
      ledger: fx.ledger, today: CashFx.today,
      now: CashFx.now, rubPerUnit: fx.rubPerUnit)
    let forecast = ForecastFx.plan(fx).knownBalances()
    let chart = AccountBalanceChart.build(
      balances: planning.accounts.balances,
      forecast: forecast, accountIds: [CashFx.main], rates: fx.rubPerUnit,
      calendar: fx.ledger.calendar)
    #expect(chart.actual.first?.day == 10)
    #expect(chart.actual.first?.middle == AmountE4(whole: 50_000))
    #expect(chart.actual.first(where: { $0.day == 12 })?.middle == AmountE4(whole: 47_000))
    #expect(chart.actual.last?.day == CashFx.today.day)
    #expect(chart.projection.last?.middle == forecast.lines(of: CashFx.main).first?.balance?.middle)
  }
}

extension AccountBalanceChartTests {
  @Test func combinedEndpointMatchesTheCombinedForecastAcrossCurrencies() {
    let fx = ForecastFx.example()
    let forecast = ForecastFx.forecast(fx)
    let planning = PlanningSnapshot.build(
      ledger: fx.ledger, today: CashFx.today,
      now: CashFx.now, rubPerUnit: fx.rubPerUnit)
    let ids: Set<UUID> = [CashFx.main, CashFx.card, CashFx.freedom]
    let model = BalanceForecastModel(forecast: forecast, accountIds: Array(ids))
    let chart = AccountBalanceChart.build(
      balances: planning.accounts.balances,
      forecast: forecast, accountIds: ids, rates: fx.rubPerUnit,
      calendar: fx.ledger.calendar, combined: true)
    #expect(chart.projection.last?.middle == model.totals.first?.middle)
    #expect(chart.actual.last?.middle == model.moneyNow)
  }
}
