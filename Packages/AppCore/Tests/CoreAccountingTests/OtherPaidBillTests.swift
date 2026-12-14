import CoreKit
import Testing

@testable import CoreAccounting

@Suite("Recording another person's bill")
struct OtherPaidBillTests {
  @Test func dinnerBecomesMyExpenseAndAnImmediateDebt() throws {
    let payer = Person(id: id(1), name: "Alex")
    var draft = TransactionDraft(occurredAt: moment("2026-11-15"), amount: money(6000))
    draft.normalizeSinglePart()
    draft.parts[0].categoryId = id(4)
    let recording = try OtherPaidBill.prepare(draft, payer: payer, participants: [id(2)])
    #expect(recording.draft.amount == money(2000))
    #expect(recording.draft.occurredAt == draft.occurredAt)
    #expect(recording.draft.parts[0].categoryId == id(4))
    #expect(recording.draft.parts.count == 1)
    #expect(recording.draft.parts[0].reimbursable == false)
    #expect(recording.draft.creditDebtId == recording.debt.id)
    #expect(recording.draft.paymentMethodId == nil)
    #expect(recording.debt.personId == payer.id)
    #expect(recording.debt.direction == .iOwe)
    #expect(recording.debt.paymentsAreExpenses == false)
    let opening = try DebtRules.creditPurchaseOpening(
      on: recording.debt, amountE4: recording.draft.amount)
    #expect(DebtRules.balance(entries: [opening]) == money(2000))
  }

  @Test func thePayerIsIncludedOnlyOnceAndRemaindersAreExact() throws {
    let payer = Person(id: id(1), name: "Alex")
    var draft = TransactionDraft(amount: money("10.0001"))
    draft.normalizeSinglePart()
    let recording = try OtherPaidBill.prepare(
      draft, payer: payer, participants: [id(2), payer.id, id(2)])
    #expect(recording.draft.amount == draft.amount.split(into: 3)[0])
    #expect(recording.debt.currency == draft.currency)
  }
  @Test func categoryPartsSurviveTheOwnersShareCalculation() throws {
    var draft = TransactionDraft(amount: money(6000))
    draft.parts = [
      PartDraft(categoryId: id(3), amount: money(3000)),
      PartDraft(categoryId: id(4), amount: money(3000)),
    ]
    let recording = try OtherPaidBill.prepare(
      draft, payer: Person(id: id(1), name: "Alex"), participants: [id(2)])
    #expect(recording.draft.parts.map(\.amount) == [money(1000), money(1000)])
    #expect(recording.draft.parts.map(\.categoryId) == [id(3), id(4)])
  }

}
