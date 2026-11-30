import AppCore
import CoreKit
import Foundation
import GRDB
import Testing

@testable import AppDatabase

@Suite("Clarifying a saved return (0699)")
struct MoneyBackReturnStorageTests {
  /// Include rowids and every column: restoring a model must also restore its stored fields
  /// and the order in which the repository reads its parts.
  private func storedRefund(_ id: UUID, in stack: DatabaseStack) throws -> [[DatabaseValue]] {
    try stack.writer.read { db in
      let transaction = try Row.fetchAll(
        db, sql: "SELECT rowid, * FROM transactions WHERE id = ?", arguments: [id.uuidString])
      let parts = try Row.fetchAll(
        db,
        sql: "SELECT rowid, * FROM transaction_parts WHERE transaction_id = ? ORDER BY rowid",
        arguments: [id.uuidString])
      return (transaction + parts).map { Array($0.databaseValues) }
    }
  }

  @Test func clarificationAndUndoKeepOneReceiptAndTheOriginalIdentity() throws {
    let stack = try TestSupport.makeStack()
    let references = ReferenceRepository(writer: stack.writer)
    let repository = TransactionRepository(writer: stack.writer)
    let person = Person(name: "Masha")
    let account = PaymentMethod(name: "Cash", kind: .cash, isDefault: true)
    try references.save(person)
    try references.save(account)
    let amount = AmountE4(whole: 432)
    var purchase = TransactionDraft(amount: amount, paymentMethodId: account.id)
    purchase.parts = [
      PartDraft(amount: amount, reimbursable: true, debtorPersonId: person.id)
    ]
    let bought = try repository.save(try purchase.materialize())
    let moment = Date(timeIntervalSinceReferenceDate: 817_758_461.996_5)
    var draft = TransactionDraft(
      kind: .refund, occurredAt: moment, amount: amount, note: "coffee",
      paymentMethodId: account.id)
    draft.normalizeSinglePart()
    let assigned = try repository.save(try draft.materialize(now: moment))
    // save returns the assigned draft; storage keeps only whole milliseconds. Undo must
    // restore the row that actually existed, including all three canonical stored instants.
    let refund = try #require(try repository.entry(id: assigned.id))
    let storedMoment = try #require(StoredInstant.date(from: StoredInstant.databaseValue(moment)))
    #expect(refund.transaction.occurredAt == storedMoment)
    #expect(refund.transaction.createdAt == storedMoment)
    #expect(refund.transaction.updatedAt == storedMoment)
    #expect(assigned.transaction.occurredAt != refund.transaction.occurredAt)
    #expect(assigned.transaction.createdAt != refund.transaction.createdAt)
    #expect(assigned.transaction.updatedAt != refund.transaction.updatedAt)
    let storedBefore = try storedRefund(refund.id, in: stack)
    var back = refund
    back.transaction.kind = .reimbursement
    back.parts[0].forPersonId = person.id
    let owed = try repository.owedParts()
    let plan = MoneyBack.plan(
      received: amount, currency: .rub, receivedRub: amount, rateProvisional: false,
      person: person.id, owed: owed, openDebts: [])
    let outcome = MoneyBack.outcome(plan, reimbursementTxId: refund.id, accountId: account.id)
    let write = try repository.apply(
      outcome, reimbursement: back, calendar: .utc, replacingRefund: refund.id)
    #expect(try repository.count() == 2)
    #expect(try repository.entry(id: refund.id)?.transaction.kind == .reimbursement)
    #expect(try repository.owedParts().isEmpty)
    #expect(write.refundBefore == refund)
    _ = try repository.revertMoneyBack(write)
    #expect(try repository.entry(id: refund.id) == refund)
    #expect(try storedRefund(refund.id, in: stack) == storedBefore)
    #expect(try repository.count() == 2)
    #expect(try repository.owedParts().first?.transactionId == bought.id)
    let replayed = try repository.apply(
      outcome, reimbursement: back, calendar: .utc, replacingRefund: refund.id)
    #expect(try repository.count() == 2)
    #expect(try repository.owedParts().isEmpty)
    _ = try repository.revertMoneyBack(replayed)
    #expect(try repository.entry(id: refund.id) == refund)
    #expect(try storedRefund(refund.id, in: stack) == storedBefore)
  }

  @Test func aMissingReturnCannotBeResurrectedByTheAnswer() throws {
    let stack = try TestSupport.makeStack()
    let repository = TransactionRepository(writer: stack.writer)
    let person = UUID()
    var draft = TransactionDraft(kind: .reimbursement, amount: AmountE4(whole: 432))
    draft.normalizeSinglePart()
    draft.parts[0].forPersonId = person
    let back = try draft.materialize()
    let plan = MoneyBack.plan(
      received: draft.amount, currency: .rub, receivedRub: draft.amount,
      rateProvisional: false, person: person, owed: [], openDebts: [])
    let outcome = MoneyBack.outcome(plan, reimbursementTxId: back.id, accountId: nil)
    #expect(throws: RefundError.notRefundable) {
      try repository.apply(outcome, reimbursement: back, replacingRefund: back.id)
    }
    #expect(try repository.count() == 0)
  }
}
