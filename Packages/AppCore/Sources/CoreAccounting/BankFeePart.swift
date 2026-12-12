import CoreKit
import Foundation

/// What a bank's text says it took as a commission, written the way the books count it
/// (question 100 Д): for spending, a part of the same operation filed under «Комиссии» — so the
/// balance is what the bank shows and the fees show in the analytics —, for a transfer between
/// accounts (which has no parts) an operation of its own, which `TransferRules.feeDraft` makes.
public enum BankFeePart {
  /// `draft` with the commission added as its last part, or `nil` when it cannot be: not an
  /// expense, no commission, a draft whose parts do not add up, an operation whose account was
  /// charged a figure of its own (that figure is of the purchase alone), or no live «Комиссии»
  /// category of the owner's to file it in — the caller then keeps the commission as a note on
  /// the operation. This never makes a category: a write of the operation does not make one on
  /// the side.
  public static func applying(
    fee: AmountE4, to draft: TransactionDraft, categories: [CoreKit.Category]
  ) -> TransactionDraft? {
    guard draft.kind == .expense, fee > .zero, draft.accountAmount == nil else { return nil }
    var split = draft
    split.normalizeSinglePart()
    guard split.isBalanced, split.parts.allSatisfy({ $0.refundOfPartId == nil }) else {
      return nil
    }
    guard
      case .existing(let categoryId) = TransferRules.feeCategory(
        categories: categories, remembered: nil)
    else { return nil }
    let tree = CategoryTree(categories)
    var part = PartDraft(categoryId: categoryId, categorySource: .system, amount: fee)
    let decision = QualityResolver.resolve(categoryId: categoryId, categories: tree)
    part.quality = decision.quality
    part.qualitySource = decision.source
    split.parts.append(part)
    split.amount += fee
    split.amountExpression = nil
    split.feeE4 = nil
    return split
  }
}
