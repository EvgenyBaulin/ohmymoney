import Foundation

/// Points the bank will burn: the day and how many, in the currency of the account that holds
/// them (`PaymentMethod.pointsBurn`). Typed from the bank's own app; the app does not guess when
/// points burn.
public struct PointsBurn: Hashable, Sendable, Codable {
  public var on: DateOnly
  /// How many points burn that day; `nil` — the owner did not say, which reads as all of them.
  public var amountE4: AmountE4?

  public init(on: DateOnly, amountE4: AmountE4? = nil) {
    self.on = on
    self.amountE4 = amountE4
  }
}

/// Where the points on an account may be earned and spent: the points of a shop or an app that
/// count only at one place of the books, or only on one category and its subcategories
/// (`PaymentMethod.pointsScope`). Both said: at that place and in that category. Points without a
/// scope are earned and spent anywhere (`PointsScope.covers` in `CoreAccounting`).
public struct PointsScope: Hashable, Sendable, Codable {
  /// The place (`Place.id`) the points are earned and spent at; `nil`: any place.
  public var placeId: UUID?
  /// The category the points are earned and spent on, a subcategory of it included; `nil`: any.
  public var categoryId: UUID?

  public init(placeId: UUID? = nil, categoryId: UUID? = nil) {
    self.placeId = placeId
    self.categoryId = categoryId
  }

  /// Neither a place nor a category: no scope at all.
  public var isEmpty: Bool { placeId == nil && categoryId == nil }

  /// The scope, or `nil` when it names nothing: the one form an account keeps.
  public var nonEmpty: PointsScope? { isEmpty ? nil : self }
}

/// Why a debt pauses its payments.
public enum DebtPauseKind: String, Hashable, Sendable, Codable, CaseIterable {
  /// A credit holiday the bank gave for some months.
  case holiday
  /// The loan was restructured: the payments wait while the new terms start.
  case restructuring
}

/// A stretch of days with no due on a debt, and why. A due that falls from `from` through `to`
/// is not owed; every later due moves on by as many months as were skipped, so the term is
/// carried over (`DebtDueState.due(_:)`).
public struct DebtPause: Hashable, Sendable, Codable {
  public var from: DateOnly
  public var to: DateOnly
  public var kind: DebtPauseKind

  public init(from: DateOnly, to: DateOnly, kind: DebtPauseKind = .holiday) {
    self.from = from
    self.to = to
    self.kind = kind
  }

  /// Whether `day` falls inside the pause, both ends included.
  public func contains(_ day: DateOnly) -> Bool { day >= from && day <= to }

  /// A pause must end on or after the day it starts.
  public var isValid: Bool { to >= from }
}
