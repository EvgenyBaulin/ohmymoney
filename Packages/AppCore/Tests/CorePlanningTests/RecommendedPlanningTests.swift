import CoreAccounting
import CoreAnalytics
import CoreKit
import CorePlanning
import Foundation
import Testing

@Suite("Recommended planning behaviour")
struct RecommendedPlanningTests {
  typealias Fx = CashFx

  private let today = Fx.day("2026-11-05")
  private let now = Fx.at("2026-11-05", 12)

  private func free(_ whole: Int64, payments: Int64 = 0) -> FreeMoney {
    var result = FreeMoney(
      accounts: .empty, plan: CashPlan(scheduled: AmountE4(whole: payments)),
      stillExpected: .zero, today: today, until: Fx.day("2026-11-30"))
    result.main = AmountE4(whole: whole)
    return result
  }

  @Test func thePreviousMonthsRestExcludesTheNewSalary() {
    var fx = Fx()
    fx.count([(Fx.main, .rub, "30000")], at: Fx.at("2026-10-31", 23))
    fx.add(.income, "120000", at: Fx.at("2026-11-03", 10), category: Fx.salary)
    let offer = MonthRest.offer(
      today: today, free: free(150_000, payments: 35_000), settings: .standard,
      cushion: .empty, goals: [], ledger: fx.ledger, rubPerUnit: [:], now: now)
    #expect(offer == nil)
  }

  @Test func thePreviousBalanceDoesNotChangeWithNewMonthSpendingOrCounts() {
    var fx = Fx()
    fx.count([(Fx.main, .rub, "80000")], at: Fx.at("2026-10-31", 23))
    fx.add(.income, "120000", at: Fx.at("2026-11-03", 10), category: Fx.salary)
    fx.add(.expense, "5000", at: Fx.at("2026-11-04", 10))
    fx.count([(Fx.main, .rub, "195000")], at: Fx.at("2026-11-05", 9))
    let offer = MonthRest.offer(
      today: today, free: free(195_000, payments: 35_000), settings: .standard,
      cushion: .empty, goals: [], ledger: fx.ledger, rubPerUnit: [:], now: now)
    #expect(offer?.amountE4 == AmountE4(whole: 45_000))
  }

  @Test func withoutAnEarlierCountOnlyNewMonthIncomeIsRemoved() {
    var fx = Fx()
    fx.count([(Fx.main, .rub, "150000")], at: Fx.at("2026-11-04", 9))
    fx.add(.income, "120000", at: Fx.at("2026-11-03", 10), category: Fx.salary)
    fx.add(.income, "80000", at: Fx.at("2026-11-07", 10), category: Fx.salary)
    fx.add(
      .income, "900000", at: Fx.at("2026-11-03", 10), account: Fx.freedom,
      category: Fx.salary)
    let offer = MonthRest.offer(
      today: today, free: free(150_000, payments: 10_000), settings: .standard,
      cushion: .empty, goals: [], ledger: fx.ledger, rubPerUnit: [:], now: now)
    #expect(offer?.amountE4 == AmountE4(whole: 20_000))
  }

  @Test func wishMoneyReservesPaymentsBeforeTheNextIncome() {
    #expect(TimeToAfford.availableForPurchase(free(140_000, payments: 35_000))
      == AmountE4(whole: 105_000))
    #expect(TimeToAfford.availableForPurchase(free(10_000, payments: 35_000)) == .zero)
  }

  @Test func aWishUsingTheLastMoneyIsDistinguishedFromASurplus() {
    let price = AmountE4(whole: 18_000)
    let tight = TimeToAfford.estimate(
      priceRubE4: price, savedE4: price, monthlySavingE4: nil, today: today)
    let spare = TimeToAfford.estimate(
      priceRubE4: price, savedE4: AmountE4(whole: 140_000), monthlySavingE4: nil, today: today)
    #expect(tight.usesAllFreeMoney)
    #expect(!spare.usesAllFreeMoney)
    #expect(tight.outcome == .affordableNow && spare.outcome == .affordableNow)
  }

  @Test func prepaidTripCostsThroughTheLastDayReduceTheDailyAllowance() throws {
    var fx = Fx()
    let event = Event(
      name: "Trip", startDate: Fx.day("2026-11-01"), endDate: Fx.day("2026-11-10"),
      budgetE4: AmountE4(whole: 100_000))
    fx.events = [event]
    for (day, amount) in [("2026-11-03", "40000"), ("2026-11-05", "5000"),
      ("2026-11-10", "30000"), ("2026-11-11", "90000")]
    {
      fx.add(.expense, amount, at: Fx.at(day, 12))
      fx.entries[fx.entries.count - 1].parts[0].eventId = event.id
    }
    let summary = TripSummary(event: event, ledger: fx.ledger, budgetRub: event.budgetE4)
    let allowance = try #require(summary.allowance(event: event, today: today))
    #expect(allowance.spentToday == AmountE4(whole: 5_000))
    #expect(allowance.perDay == AmountE4(whole: 5_000))
    #expect(allowance.leftToday == .zero)
    #expect(summary.total == AmountE4(whole: 165_000))
  }

  @Test func aFuturePrepaymentCanExhaustTheTripBudget() throws {
    var fx = Fx()
    let event = Event(
      name: "Trip", startDate: Fx.day("2026-11-01"), endDate: Fx.day("2026-11-10"),
      budgetE4: AmountE4(whole: 100_000))
    fx.add(.expense, "120000", at: Fx.at("2026-11-08", 12))
    fx.entries[0].parts[0].eventId = event.id
    let summary = TripSummary(event: event, ledger: fx.ledger, budgetRub: event.budgetE4)
    let allowance = try #require(summary.allowance(event: event, today: today))
    #expect(allowance.perDay == .zero)
    #expect(allowance.spentToday == .zero)
    #expect(allowance.exhausted)
  }
}
