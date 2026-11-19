import CoreKit
import Foundation
import Testing

@testable import CorePlanning

@Suite("Loans against savings: a hint, never a change")
struct LoanVsSavingsTests {
  typealias Fx = CashFx

  static func money(_ whole: Int64) -> AmountE4 { AmountE4(whole: whole) }

  static func debt(_ number: Int, rate: Decimal, balance: Int64 = 300_000) -> LadderDebt {
    LadderDebt(
      id: Fx.id(number), source: .debt(Fx.id(number)), name: "Loan \(number)",
      balanceRub: money(balance), ratePercent: rate, minimumRub: money(10_000))
  }

  static func deposit(rate: Decimal, balance: Int64 = 200_000) -> SavingsSource {
    SavingsSource(id: Fx.id(90), name: "Deposit", ratePercent: rate, balanceRub: money(balance))
  }

  @Test func aDearLoanAgainstADepositGivesAHint() throws {
    let hint = try #require(
      LoanVsSavings.hint(
        candidates: [Self.debt(1, rate: 24)], debts: [], cardsInGrace: [],
        savings: [Self.deposit(rate: 12)], year: 2026))
    // 12 % on 24 000 a year is under the free sum, so it keeps its 12 %.
    #expect(hint.savingsRatePercent == 12)
    #expect(hint.loanRatePercent == 24)
    #expect(hint.amountRub == Self.money(200_000))
    #expect(hint.yearlySavingRub == Self.money(24_000))  // 200 000 × 12 %
  }

  @Test func theInterestOverTheFreeSumLosesTheTax() throws {
    let hint = try #require(
      LoanVsSavings.hint(
        candidates: [Self.debt(1, rate: 24)], debts: [], cardsInGrace: [],
        savings: [Self.deposit(rate: 12, balance: 2_000_000)], year: 2026))
    #expect(hint.savingsRatePercent == Decimal(string: "10.44"))
  }

  @Test func aMortgageWithADeductionCostsLessThanADeposit() {
    let mortgage = Self.debt(1, rate: 8)
    var loan = Debt(id: mortgage.id, direction: .iOwe, type: .loan, name: "Mortgage")
    loan.taxDeduction = .mortgageInterest
    let debts = [loan]
    #expect(
      LoanVsSavings.hint(
        candidates: [mortgage], debts: debts, cardsInGrace: [],
        savings: [Self.deposit(rate: 12)], year: 2026)
        == nil)
    // 8 % less the refund is 6.96 %.
    #expect(
      LoanVsSavings.loanRatePercent(mortgage, mortgageWithDeduction: true, inGracePeriod: false)
        == Decimal(string: "6.96"))
  }

  @Test func aCardInItsGraceCostsNothing() {
    let card = LadderDebt(
      id: Fx.id(2), source: .creditCard(Fx.id(2)), name: "Card", balanceRub: Self.money(100_000),
      ratePercent: 39, minimumRub: Self.money(5_000))
    #expect(
      LoanVsSavings.hint(
        candidates: [card], debts: [], cardsInGrace: [Fx.id(2)], savings: [Self.deposit(rate: 12)],
        year: 2026) == nil)
    #expect(
      LoanVsSavings.hint(
        candidates: [card], debts: [], cardsInGrace: [], savings: [Self.deposit(rate: 12)],
        year: 2026) != nil)
  }

  @Test func aSmallGapOrASmallSavingStaysQuiet() {
    // 14 % against 12 %: under three points.
    #expect(
      LoanVsSavings.hint(
        candidates: [Self.debt(1, rate: 14)], debts: [], cardsInGrace: [],
        savings: [Self.deposit(rate: 12)], year: 2026) == nil)
    // A wide gap on 5 000 ₽ saves 750 a year.
    #expect(
      LoanVsSavings.hint(
        candidates: [Self.debt(1, rate: 27, balance: 5_000)], debts: [], cardsInGrace: [],
        savings: [Self.deposit(rate: 12)], year: 2026) == nil)
    // No savings, nothing to compare.
    #expect(
      LoanVsSavings.hint(
        candidates: [Self.debt(1, rate: 30)], debts: [], cardsInGrace: [], savings: [], year: 2026)
        == nil)
  }

  @Test func theDearestDebtAndTheBestSourceAreChosen() throws {
    let hint = try #require(
      LoanVsSavings.hint(
        candidates: [Self.debt(1, rate: 18), Self.debt(2, rate: 25), Self.debt(3, rate: 21)],
        debts: [], cardsInGrace: [],
        savings: [
          Self.deposit(rate: 8, balance: 900_000),
          SavingsSource(
            id: Fx.id(91), name: "Best", ratePercent: 13, balanceRub: Self.money(50_000)),
        ], year: 2026))
    #expect(hint.debt.id == Fx.id(2))
    #expect(hint.savings.id == Fx.id(91))
    #expect(hint.amountRub == Self.money(50_000))
  }
}
