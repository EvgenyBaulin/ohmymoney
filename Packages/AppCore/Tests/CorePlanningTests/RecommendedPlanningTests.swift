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

  private func free(_ whole: Int64, payments: Int64 = 0) -> FreeMoney {
    var result = FreeMoney(
      accounts: .empty, plan: CashPlan(scheduled: AmountE4(whole: payments)),
      stillExpected: .zero, today: today, until: Fx.day("2026-11-30"))
    result.main = AmountE4(whole: whole)
    return result
  }

  @Test func wishMoneyReservesPaymentsBeforeTheNextIncome() {
    #expect(
      TimeToAfford.availableForPurchase(free(140_000, payments: 35_000))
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
}
