import CoreAnalytics
import CoreKit
import Foundation

/// A place money earns interest: the cushion, a deposit or a savings account.
public struct SavingsSource: Hashable, Sendable, Identifiable {
  public var id: UUID
  public var name: String
  /// The yearly rate before tax, in percent.
  public var ratePercent: Decimal
  public var balanceRub: AmountE4

  public init(id: UUID, name: String, ratePercent: Decimal, balanceRub: AmountE4) {
    self.id = id
    self.name = name
    self.ratePercent = ratePercent
    self.balanceRub = balanceRub
  }
}

/// «Выгоднее погасить кредит X: ставка A % против доходности сбережений B % после налога,
/// экономия ≈ N ₽ в год.» A hint only: the allocation and the cushion do not change by it.
public struct LoanVsSavingsHint: Hashable, Sendable, Identifiable {
  /// The debt worth paying first, on the ladder's terms (the dearest one).
  public var debt: LadderDebt
  /// What the debt really costs a year, in percent: the stated rate less the tax refunded on a
  /// mortgage's interest, nothing for a card inside its grace period.
  public var loanRatePercent: Decimal
  /// The best place the money sits in now.
  public var savings: SavingsSource
  /// Its rate after the income tax on interest, in percent.
  public var savingsRatePercent: Decimal
  /// How much would go: the smaller of the debt and that source.
  public var amountRub: AmountE4
  /// What a year of paying it off saves over keeping it there, to the kopeck.
  public var yearlySavingRub: AmountE4

  public var id: String { "loanVsSavings:\(debt.id.uuidString)" }
}

public enum LoanVsSavings {
  /// The hint shows only when the loan costs at least this many percentage points more than
  /// the savings earn after tax: a smaller gap is within what a rate typed by hand can be off.
  public static let minSpreadPoints = Decimal(3)
  /// ...and the saving is at least this much a year: a few hundred rubles is not worth a
  /// question. Both limits hold at once.
  public static let minYearlySavingRub = AmountE4(whole: 1_000)
  /// The share of a mortgage's interest the tax deduction gives back (the basic income tax
  /// rate). The cap on the deduction is not modelled: it only ever makes the loan dearer than
  /// this says, so the hint errs on the side of staying quiet.
  public static let deductionRefund = Decimal(13) / 100

  /// What a debt costs a year, in percent. A card inside its grace period costs nothing as
  /// long as the owner pays it back in time.
  public static func loanRatePercent(
    _ debt: LadderDebt, mortgageWithDeduction: Bool, inGracePeriod: Bool
  ) -> Decimal {
    if inGracePeriod { return 0 }
    return mortgageWithDeduction
      ? debt.ratePercent * (1 - deductionRefund) : debt.ratePercent
  }

  /// A savings rate after the income tax on interest. `yearInterestRub` is what all the savings
  /// are expected to pay this year: interest under the free sum (`InterestTax.exemption`) is not
  /// taxed, over it each further ruble loses the basic rate, and over the higher-rate limit the
  /// higher one.
  public static func afterTaxPercent(
    gross: Decimal, yearInterestRub: AmountE4, year: Int
  ) -> Decimal {
    let free = InterestTax.exemption(year: year).amountE4
    guard yearInterestRub > free else { return gross }
    let high = AmountE4(whole: InterestTax.higherRateFromRub) + free
    return gross * (1 - (yearInterestRub > high ? InterestTax.higherRate : InterestTax.baseRate))
  }

  /// The hint, if there is one. `cardsInGrace` are the credit cards owing only inside their
  /// grace period (`CreditCardPhase.grace`); a debt with `taxDeduction == .mortgageInterest`
  /// counts at its rate after the refund.
  public static func hint(
    candidates: [LadderDebt], debts: [Debt], cardsInGrace: Set<UUID>, savings: [SavingsSource],
    year: Int
  ) -> LoanVsSavingsHint? {
    let live = savings.filter { $0.balanceRub.raw > 0 && $0.ratePercent > 0 }
    guard
      let best = live.max(by: {
        ($0.ratePercent, $1.id.uuidString) < ($1.ratePercent, $0.id.uuidString)
      })
    else { return nil }
    // What all the savings are expected to pay this year decides whether the tax bites.
    let yearInterest = AmountE4.sum(
      live.map { InterestMath.cents($0.balanceRub.decimal * $0.ratePercent / 100) })
    let yield = afterTaxPercent(
      gross: best.ratePercent, yearInterestRub: yearInterest, year: year)
    let mortgages = Set(debts.filter { $0.taxDeduction == .mortgageInterest }.map(\.id))
    // The dearest debt by what it really costs; the larger balance then the name settle ties.
    let costed = candidates.map { debt -> (LadderDebt, Decimal) in
      let grace: Bool
      if case .creditCard(let id) = debt.source {
        grace = cardsInGrace.contains(id)
      } else {
        grace = false
      }
      var mortgage = false
      if case .debt(let id) = debt.source { mortgage = mortgages.contains(id) }
      return (
        debt,
        loanRatePercent(debt, mortgageWithDeduction: mortgage, inGracePeriod: grace)
      )
    }
    guard
      let (debt, rate) = costed.max(by: { left, right in
        if left.1 != right.1 { return left.1 < right.1 }
        if left.0.balanceRub != right.0.balanceRub { return left.0.balanceRub < right.0.balanceRub }
        return left.0.id.uuidString > right.0.id.uuidString
      }), rate - yield >= minSpreadPoints
    else { return nil }
    let amount = min(debt.balanceRub, best.balanceRub)
    let saving = InterestMath.cents(amount.decimal * (rate - yield) / 100)
    guard saving >= minYearlySavingRub else { return nil }
    return LoanVsSavingsHint(
      debt: debt, loanRatePercent: rate, savings: best, savingsRatePercent: yield,
      amountRub: amount, yearlySavingRub: saving)
  }
}
