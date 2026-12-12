import AppCore

/// Whether a figure of a bank's screen that is worked out over every account — the tax on
/// interest, the count of cards — holds a covered hidden account. Such a figure stays whole
/// (a tax without the hidden deposit would be wrong) and says «часть скрыта» beside it, never
/// how much (0541).
enum BankHiddenPart {
  /// A hidden account earns interest.
  static func interest(_ snapshot: DataSnapshot) -> Bool {
    guard !snapshot.hiding.isEmpty else { return false }
    return snapshot.ledger.dataset.paymentMethods.contains {
      !$0.archived && $0.interest != nil && snapshot.hiding.isHidden($0.id)
    }
  }

  /// A hidden account holds a card the count includes.
  static func cards(_ snapshot: DataSnapshot) -> Bool {
    guard !snapshot.hiding.isEmpty else { return false }
    return CardCount.ownCards(dataset: snapshot.ledger.dataset).contains {
      snapshot.hiding.isHidden($0.accountId)
    }
  }
}
