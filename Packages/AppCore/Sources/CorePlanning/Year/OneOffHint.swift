import CoreAnalytics
import CoreKit
import Foundation

/// «Похоже на разовую — исключить из плана года?»: one purchase that is more than half of what
/// its category cost over the last year and is not marked «разовая». The plan of the year
/// reads that mark (`SpendingHistory`), so the question is whether this purchase should come
/// back next year.
public struct OneOffHint: Hashable, Sendable, Identifiable {
  public var transactionId: UUID
  /// The top-level category the purchase is filed under, the one the year plan keeps its row for.
  public var categoryId: UUID
  public var day: DateOnly
  /// The purchase, in rubles.
  public var amount: AmountE4
  /// What the whole category cost in the last year, the purchase included.
  public var categoryTotal: AmountE4

  public init(
    transactionId: UUID, categoryId: UUID, day: DateOnly, amount: AmountE4, categoryTotal: AmountE4
  ) {
    self.transactionId = transactionId
    self.categoryId = categoryId
    self.day = day
    self.amount = amount
    self.categoryTotal = categoryTotal
  }

  public var id: String { "oneOff:\(transactionId.uuidString)" }
}

public enum OneOffHints {
  /// The share of a category's year above which a purchase is called out (more than a half).
  public static let shareBasisPoints = 5_000
  /// A category with a single purchase has nothing to compare it with: at least this many.
  public static let minPurchases = 2
  /// The most hints on the page: the dearest purchases first.
  public static let shown = 3

  /// The hints for `today`, over the 12 months back from it. Only my spending counts (the rule
  /// of `SpendingHistory`); an operation already marked «разовая» is neither a hint nor part of
  /// the category's total. `dismissed` holds `OneOffHint.id`s the owner put off.
  public static func hints(
    ledger: Ledger, today: DateOnly, dismissed: Set<String> = []
  ) -> [OneOffHint] {
    let from = today.adding(months: -12)
    var perPurchase: [UUID: [UUID: (amount: AmountE4, day: DateOnly)]] = [:]
    var total: [UUID: AmountE4] = [:]
    for row in ledger.rows where row.day > from && row.day <= today && SpendingHistory.counts(row) {
      // A scheduled payment recurs by design; it is never «one-off».
      if case .scheduled = row.link { continue }
      guard let categoryId = row.rootCategoryId ?? row.categoryId else { continue }
      total[categoryId, default: .zero] += row.contribution
      let known = perPurchase[categoryId]?[row.transactionId]
      perPurchase[categoryId, default: [:]][row.transactionId] = (
        (known?.amount ?? .zero) + row.contribution, row.day
      )
    }
    var found: [OneOffHint] = []
    for (categoryId, purchases) in perPurchase {
      let sum = total[categoryId] ?? .zero
      guard purchases.count >= minPurchases, sum.raw > 0 else { continue }
      for (transactionId, purchase) in purchases where purchase.amount.raw > 0 {
        // purchase / sum > 1/2, in integers.
        guard purchase.amount.raw * 10_000 > sum.raw * Int64(shareBasisPoints) else { continue }
        let hint = OneOffHint(
          transactionId: transactionId, categoryId: categoryId, day: purchase.day,
          amount: purchase.amount, categoryTotal: sum)
        if !dismissed.contains(hint.id) { found.append(hint) }
      }
    }
    return Array(
      found.sorted { $0.amount != $1.amount ? $0.amount > $1.amount : $0.id < $1.id }.prefix(shown))
  }
}
