import CoreKit
import Foundation

public struct AccountChargeEstimate: Equatable, Sendable {
  public var amount: AmountE4
  public var isApproximate: Bool

  // Missing daily rates use the known history, while callers can confirm a bank holiday.
  public static func make(
    amount: AmountE4, currency: CurrencyCode, rate: Decimal?, day: DateOnly,
    account: PaymentMethod, rates: DayRates,
    ownRateIsProvisional: Bool? = nil, targetRateIsProvisional: Bool? = nil
  ) -> AccountChargeEstimate? {
    guard let leg = AccountRules.legCurrency(for: currency, account: account),
      let figure = AccountRules.prefillLeg(
        amount: amount, currency: currency, rate: rate, day: day, account: account, rates: rates)
    else { return nil }
    let own =
      currency != .rub
      && (ownRateIsProvisional ?? (rate == nil && !rates.hasRate(currency, on: day)))
    let target =
      leg != .rub
      && (targetRateIsProvisional ?? !rates.hasRate(leg, on: day))
    return AccountChargeEstimate(amount: figure, isApproximate: own || target)
  }
}
