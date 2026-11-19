import AppCore
import XCTest

@testable import OhMyMoney

// Synthetic data only.

/// What the hint «Выгоднее погасить кредит» is made of, read from a real snapshot the way the
/// screen reads it: a 24 % loan against a 12 % deposit speaks, a credit card inside its grace
/// period costs nothing and stays quiet, and an account the owner hid is neither a debt nor a
/// source of yield while it is covered.
@MainActor
final class LoanVsSavingsInputsTests: DebtsScenarioCase {
  private func cardTerms() -> CreditCardTerms {
    CreditCardTerms(
      limitE4: money(150_000), grace: .statement(day: 5, payDays: 25),
      purchaseRate: Decimal(string: "29.9"), minPercent: 8, minFloorE4: money(600))
  }

  /// A deposit at `rate` % holding `whole` rubles, counted a day before the scenario starts.
  @discardableResult
  private func deposit(
    _ name: String, rate: Decimal, whole: Int64, hidden: Bool = false
  ) async throws -> PaymentMethod {
    let account = PaymentMethod(
      name: name, currency: .rub, interest: DepositTerms(rate: rate, period: .monthly),
      hidden: hidden)
    try XCTUnwrap(environment.references).save(account)
    try count(account, whole, on: today.adding(days: -1))
    try await show()
    return account
  }

  /// A card counted at zero on 1 September with a 20,000 purchase on the 10th.
  private func creditCard(hidden: Bool = false) async throws -> PaymentMethod {
    let account = PaymentMethod(
      name: "T-Card", currency: .rub, credit: cardTerms(), hidden: hidden)
    try XCTUnwrap(environment.references).save(account)
    try count(account, 0, on: DateOnly(year: 2026, month: 9, day: 1))
    try spend(20_000, on: DateOnly(year: 2026, month: 9, day: 10), account: account)
    try await show()
    return account
  }

  private func covered(_ snapshot: DataSnapshot) -> DataSnapshot {
    snapshot.presented(hiding: HiddenAccounts(accounts: snapshot.dataset.paymentMethods))
  }

  func testALoanAtTwentyFourPercentAgainstADepositAtTwelveSpeaks() async throws {
    let loan = try await makeLoan(owed: 100_000, monthly: nil, rate: 24, accrues: false)
    let savings = try await deposit("Deposit", rate: 12, whole: 500_000)
    let hint = try XCTUnwrap(LoanVsSavingsInputs.hint(try snapshot))
    XCTAssertEqual(hint.debt.id, loan.id)
    XCTAssertEqual(hint.savings.id, savings.id)
    XCTAssertEqual(hint.loanRatePercent, 24)
    XCTAssertEqual(hint.amountRub, money(100_000), "the smaller of the debt and the savings")
    XCTAssertGreaterThan(hint.yearlySavingRub, LoanVsSavings.minYearlySavingRub)
  }

  func testNoDepositMeansNoHint() async throws {
    try await makeLoan(owed: 100_000, monthly: nil, rate: 24, accrues: false)
    XCTAssertNil(LoanVsSavingsInputs.hint(try snapshot))
  }

  func testACreditCardInItsGracePeriodIsNotAskedAbout() async throws {
    let card = try await creditCard()
    try await deposit("Deposit", rate: 12, whole: 500_000)
    let state = try XCTUnwrap(try snapshot.planning.creditCardStates[card.id])
    XCTAssertEqual(state.phase, .grace)
    XCTAssertNotNil(
      LadderSection.candidates(try snapshot).first { $0.id == card.id },
      "the card is a candidate, only its cost is nil")
    XCTAssertNil(LoanVsSavingsInputs.hint(try snapshot))
  }

  func testACardWhoseStatementWasMissedIsAskedAbout() async throws {
    let card = try await creditCard()
    try await deposit("Deposit", rate: 12, whole: 500_000)
    try await move(to: DateOnly(year: 2026, month: 11, day: 5))
    let state = try XCTUnwrap(try snapshot.planning.creditCardStates[card.id])
    XCTAssertEqual(state.phase, .debt)
    let hint = try XCTUnwrap(LoanVsSavingsInputs.hint(try snapshot))
    XCTAssertEqual(hint.debt.source, .creditCard(card.id))
  }

  func testAHiddenCreditCardIsNotADebtOfTheHint() async throws {
    let card = try await creditCard(hidden: true)
    try await deposit("Deposit", rate: 12, whole: 500_000)
    try await move(to: DateOnly(year: 2026, month: 11, day: 5))
    let whole = try snapshot
    XCTAssertEqual(
      LoanVsSavingsInputs.hint(whole)?.debt.source, .creditCard(card.id),
      "revealed, the missed card is the dearest debt")
    XCTAssertNil(LoanVsSavingsInputs.hint(covered(whole)), "covered, it is not a debt at all")
    // A loan that is not an account stays, and the hint names the loan, not the card.
    let loan = try await makeLoan(owed: 100_000, monthly: nil, rate: 20, accrues: false)
    let after = try XCTUnwrap(LoanVsSavingsInputs.hint(covered(try snapshot)))
    XCTAssertEqual(after.debt.id, loan.id)
  }

  func testAHiddenDepositIsNotASourceOfYield() async throws {
    try await makeLoan(owed: 100_000, monthly: nil, rate: 24, accrues: false)
    let secret = try await deposit("Secret deposit", rate: 20, whole: 500_000, hidden: true)
    let open = try await deposit("Open deposit", rate: 12, whole: 300_000)
    let whole = try snapshot
    XCTAssertEqual(LoanVsSavingsInputs.hint(whole)?.savings.id, secret.id, "revealed: the best")
    let shown = try XCTUnwrap(LoanVsSavingsInputs.hint(covered(whole)))
    XCTAssertEqual(shown.savings.id, open.id)
    XCTAssertEqual(shown.amountRub, money(100_000))
  }

  func testWithOnlyAHiddenDepositThereIsNoHintWhileCovered() async throws {
    try await makeLoan(owed: 100_000, monthly: nil, rate: 24, accrues: false)
    try await deposit("Secret deposit", rate: 12, whole: 500_000, hidden: true)
    let whole = try snapshot
    XCTAssertNotNil(LoanVsSavingsInputs.hint(whole))
    XCTAssertNil(LoanVsSavingsInputs.hint(covered(whole)))
  }
}
