import CoreKit
import Foundation
import Testing

@testable import CoreAccounting

/// Question 100 (Д): the commission a bank's text names is a part of its own, «Комиссии», of the
/// same spending — the balance then matches the bank's — and never a figure on the side.
@Suite("The commission of a bank's text")
struct BankFeePartTests {
  let categories = StartingCategories()

  func list(archiving archived: Set<UUID> = []) -> [CoreKit.Category] {
    [
      categories.goals, categories.loans, categories.surcharges, categories.unknown,
      categories.groceries, categories.other, categories.fees,
    ].compactMap { categories.tree[$0] }.map { category in
      var category = category
      if archived.contains(category.id) { category.archived = true }
      return category
    }
  }

  func purchase(_ amount: Int = 450) -> TransactionDraft {
    var draft = TransactionDraft(kind: .expense, amount: money(amount))
    draft.normalizeSinglePart()
    draft.parts[0].categoryId = categories.groceries
    return draft
  }

  @Test func theFeeIsAPartOfItsOwnAndTheTotalIsWhatTheBankTook() throws {
    let split = try #require(
      BankFeePart.applying(fee: money(50), to: purchase(), categories: list()))
    #expect(split.amount == money(500))
    #expect(split.parts.map(\.amount) == [money(450), money(50)])
    #expect(split.parts[0].categoryId == categories.groceries)
    #expect(split.parts[1].categoryId == categories.fees)
    #expect(split.parts[1].quality == .bad)
    #expect(split.isBalanced)
    #expect(split.feeE4 == nil, "the part carries it: no second, side figure")
  }

  @Test func theTypedExpressionOfTheTotalNoLongerFitsAndGoes() throws {
    var draft = purchase(450)
    draft.amountExpression = "300+150"
    let split = try #require(BankFeePart.applying(fee: money(50), to: draft, categories: list()))
    #expect(split.amountExpression == nil)
  }

  @Test func onlyAnExpenseGetsAFeePart() {
    var income = purchase()
    income.kind = .income
    #expect(BankFeePart.applying(fee: money(50), to: income, categories: list()) == nil)
    var refund = purchase()
    refund.kind = .refund
    #expect(BankFeePart.applying(fee: money(50), to: refund, categories: list()) == nil)
  }

  @Test func noFeeOrAnUnusableDraftLeavesTheDraftAlone() {
    #expect(BankFeePart.applying(fee: .zero, to: purchase(), categories: list()) == nil)
    var withLeg = purchase()
    withLeg.currency = .usd
    withLeg.accountCurrency = .rub
    withLeg.accountAmount = money(40_000)
    #expect(
      BankFeePart.applying(fee: money(1), to: withLeg, categories: list()) == nil,
      "the account's own figure is of the purchase alone")
    var unbalanced = purchase()
    unbalanced.parts = [PartDraft(amount: money(100)), PartDraft(amount: money(100))]
    #expect(BankFeePart.applying(fee: money(50), to: unbalanced, categories: list()) == nil)
  }

  @Test func withoutALiveFeesCategoryTheDraftStaysAsItWas() {
    let without = list().filter { $0.id != categories.fees }
    #expect(BankFeePart.applying(fee: money(50), to: purchase(), categories: without) == nil)
    let archived = list(archiving: [categories.fees])
    #expect(BankFeePart.applying(fee: money(50), to: purchase(), categories: archived) == nil)
  }

  @Test func theFeeKeepsTheCardAndTheAccountOfThePurchase() throws {
    var draft = purchase()
    draft.paymentMethodId = id(9)
    draft.cardId = id(10)
    let split = try #require(BankFeePart.applying(fee: money(50), to: draft, categories: list()))
    #expect(split.paymentMethodId == id(9) && split.cardId == id(10))
    #expect(split.parts[1].forWhom == .me)
  }
}
