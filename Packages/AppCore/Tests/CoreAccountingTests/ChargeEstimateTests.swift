import CoreKit
import Foundation
import Testing

@testable import CoreAccounting

@Suite("An approximate account charge")
struct ChargeEstimateTests {
  @Test func aMissingDayUsesTheLastKnownRateAndMarksTheEstimate() throws {
    let rates = DayRates(series: [
      .usd: [DayRate(day: day("2026-11-14"), perUnit: Decimal(string: "91.25")!)]
    ])
    let account = PaymentMethod(name: "Card", currency: .rub)
    let estimate = try #require(
      AccountChargeEstimate.make(
        amount: money(20), currency: .usd, rate: nil, day: day("2026-11-15"),
        account: account, rates: rates))
    #expect(estimate.amount == money(1825))
    #expect(estimate.isApproximate)
  }

  @Test func aCrossRateUsesBothCurrenciesWithoutFloatingPoint() throws {
    let when = day("2026-11-15")
    let rates = DayRates(series: [
      .usd: [DayRate(day: when, perUnit: Decimal(string: "90")!)],
      .eur: [DayRate(day: day("2026-11-14"), perUnit: Decimal(string: "100")!)],
    ])
    let estimate = try #require(
      AccountChargeEstimate.make(
        amount: money(20), currency: .usd, rate: nil, day: when,
        account: PaymentMethod(name: "Euro", currency: .eur), rates: rates))
    #expect(estimate.amount == money(18))
    #expect(estimate.isApproximate)
  }

  @Test func noKnownRateDoesNotInventMoney() {
    #expect(
      AccountChargeEstimate.make(
        amount: money(20), currency: .usd, rate: nil, day: day("2026-11-15"),
        account: PaymentMethod(name: "Card", currency: .rub), rates: .empty) == nil)
  }
  @Test func aManualRateIsKeptWithoutAnApproximationMark() throws {
    let estimate = try #require(
      AccountChargeEstimate.make(
        amount: money(20), currency: .usd, rate: Decimal(string: "92.50"),
        day: day("2026-11-15"), account: PaymentMethod(name: "Card", currency: .rub), rates: .empty,
        ownRateIsProvisional: false))
    #expect(estimate.amount == money(1850))
    #expect(!estimate.isApproximate)
  }

}
