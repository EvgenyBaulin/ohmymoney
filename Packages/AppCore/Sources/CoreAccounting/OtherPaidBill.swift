import CoreKit
import Foundation

public enum OtherPaidBill {
  public enum Failure: Error {
    case unsupportedDraft
  }

  public struct Recording: Sendable {
    public var draft: TransactionDraft
    public var debt: Debt
    public var total: AmountE4
    public var shareCount: Int

    public func opening(for entry: TransactionEntry, calendar: CalendarContext) -> DebtEntry {
      DebtRules.makeEntry(
        debtId: debt.id, kind: .borrowed, amountE4: draft.amount,
        fullAmountE4: total, share: Decimal(1) / Decimal(shareCount),
        date: calendar.day(of: entry.transaction), description: draft.note,
        transactionId: entry.id)
    }
  }

  // The payer is part of the company even when only the other guests were named.
  public static func company(payer: UUID, participants: [UUID]) -> [UUID] {
    var seen: Set<UUID> = []
    return (participants + [payer]).filter { seen.insert($0).inserted }
  }

  public static func myShare(total: AmountE4, payer: UUID, participants: [UUID]) -> AmountE4 {
    total.split(into: company(payer: payer, participants: participants).count + 1)[0]
  }

  // A purchase debt counts the expense now and keeps its repayment from counting it again.
  public static func prepare(
    _ source: TransactionDraft, payer: Person, participants: [UUID]
  ) throws -> Recording {
    guard source.kind == .expense, source.amount > .zero,
      !source.parts.isEmpty, source.unallocated.isZero,
      source.parts.allSatisfy({ $0.amount > .zero && $0.goalId == nil && $0.refundOfPartId == nil }
      ),
      source.debtId == nil, source.creditDebtId == nil
    else { throw Failure.unsupportedDraft }
    let amount = myShare(total: source.amount, payer: payer.id, participants: participants)
    let debt = Debt(
      direction: .iOwe, type: .personal, name: payer.name, personId: payer.id,
      currency: source.currency, paymentsAreExpenses: false, origin: .purchase,
      note: source.note)
    var draft = source
    draft.amount = amount
    draft.amountExpression = nil
    draft.paymentMethodId = nil
    draft.cardId = nil
    draft.accountCurrency = nil
    draft.accountAmount = nil
    draft.cashback = nil
    draft.creditDebtId = debt.id
    let shares = amount.allocated(
      proportionallyTo: source.parts.map(\.amount), outOf: source.amount)
    draft.parts = zip(source.parts, shares).compactMap { original, share in
      guard share > .zero else { return nil }
      var part = original
      part.amount = share
      part.amountExpression = nil
      part.reimbursable = false
      part.debtorPersonId = nil
      part.reimbursementStatus = nil
      part.forWhom = .me
      part.forPersonId = nil
      return part
    }
    return Recording(
      draft: draft, debt: debt, total: source.amount,
      shareCount: company(payer: payer.id, participants: participants).count + 1)
  }
}
