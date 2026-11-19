import CoreKit
import Foundation

/// What is wrong with a purchase paid with points that count only somewhere.
public enum PointsScopeIssue: Hashable, Sendable {
  /// The points count only at another place (`PointsScope.placeId`).
  case otherPlace
  /// The points count only on another category; `parts` is how many parts lie outside it.
  case otherCategory(parts: Int)
}

/// Points of a shop or an app tied to one place or to one category (`PaymentMethod.pointsScope`):
/// they are earned only on purchases there and spent only there. A subcategory counts as its
/// category. A scope with both a place and a category takes a purchase only at that place and in
/// that category. Points without a scope are earned and spent anywhere, as before schema 35.
///
/// The place is the operation's, the category each part's own: of a receipt with groceries and a
/// toy only the groceries earn the points of a grocery programme. An id that names no place or
/// category in the data is kept as the scope and simply matches no purchase.
public enum PointsScopeRules {
  /// Whether a purchase of `categoryId` at `placeId` is inside `scope`. No scope — anything is.
  public static func covers(
    _ scope: PointsScope?, categoryId: UUID?, placeId: UUID?, tree: CategoryTree
  ) -> Bool {
    guard let scope, !scope.isEmpty else { return true }
    if let place = scope.placeId, place != placeId { return false }
    if let category = scope.categoryId, !isWithin(categoryId, category, tree: tree) {
      return false
    }
    return true
  }

  /// Whether `categoryId` is `ancestor` or hangs under it, the walk bounded so a broken chain of
  /// parents cannot hang the caller.
  public static func isWithin(_ categoryId: UUID?, _ ancestor: UUID, tree: CategoryTree) -> Bool {
    guard var current = categoryId else { return false }
    var seen: Set<UUID> = []
    while seen.insert(current).inserted {
      if current == ancestor { return true }
      guard let parent = tree.category(current)?.parentId else { return false }
      current = parent
    }
    return false
  }

  /// The scope the cashback of `holderAccount` is earned under: the scope of the account its
  /// cashback comes to as points (`cashbackPointsAccountId`), or its own when it holds its points
  /// itself. `nil` — no scope: every purchase earns.
  public static func earningScope(
    of holderAccount: UUID?, accounts: [UUID: PaymentMethod]
  ) -> PointsScope? {
    guard let holderAccount, let account = accounts[holderAccount] else { return nil }
    if let points = account.cashbackPointsAccountId, points != account.id {
      return accounts[points]?.pointsScope?.nonEmpty
    }
    return account.pointsScope?.nonEmpty
  }

  /// What is wrong with paying `parts` at `placeId` from `account`; nothing when the account has
  /// no scope or the purchase is inside it. Only an expense spends points: income to a points
  /// account is how points arrive, a refund gives them back. A part without a category is not
  /// held against the scope — the owner has not said yet what it was. Recording is never refused
  /// for it (0560): the caller shows it as a note.
  public static func spendingIssues(
    kind: TransactionKind, categories: [UUID?], placeId: UUID?,
    account: PaymentMethod?, tree: CategoryTree
  ) -> [PointsScopeIssue] {
    guard kind == .expense, let scope = account?.pointsScope?.nonEmpty else { return [] }
    var found: [PointsScopeIssue] = []
    if let place = scope.placeId, place != placeId { found.append(.otherPlace) }
    if let category = scope.categoryId {
      let outside = categories.filter { categoryId in
        guard let categoryId else { return false }
        return !isWithin(categoryId, category, tree: tree)
      }.count
      if outside > 0 { found.append(.otherCategory(parts: outside)) }
    }
    return found
  }

  /// The same for a saved operation.
  public static func spendingIssues(
    _ entry: TransactionEntry, account: PaymentMethod?, tree: CategoryTree
  ) -> [PointsScopeIssue] {
    spendingIssues(
      kind: entry.transaction.kind, categories: entry.parts.map(\.categoryId),
      placeId: entry.transaction.placeId, account: account, tree: tree)
  }

  /// The same for the ↓ panel, before anything is saved.
  public static func spendingIssues(
    _ draft: TransactionDraft, account: PaymentMethod?, tree: CategoryTree
  ) -> [PointsScopeIssue] {
    spendingIssues(
      kind: draft.kind, categories: draft.parts.map(\.categoryId), placeId: draft.placeId,
      account: account, tree: tree)
  }

  /// The accounts a purchase of `categoryId` at `placeId` may be paid from as far as points go:
  /// every account without a scope and the scoped ones whose scope takes the purchase.
  public static func spendable(
    _ accounts: [PaymentMethod], categoryId: UUID?, placeId: UUID?, tree: CategoryTree
  ) -> [PaymentMethod] {
    accounts.filter {
      covers($0.pointsScope, categoryId: categoryId, placeId: placeId, tree: tree)
    }
  }
}
