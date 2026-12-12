import CoreKit
import Foundation

/// Why a rule cannot be saved as it stands. The app turns each case into a sentence.
public enum RuleProblem: Hashable, Sendable {
  /// A rule with no condition would match everything.
  case noConditions
  case noActions
  case emptyText
  case negativeAmount
  case badWeekdays
  case badTime
  /// The category (or the one an action names) is not in the dictionary.
  case unknownCategory(UUID)
  case retiredCategory(UUID)
  case systemCategory(UUID)
  /// Categories of two kinds in one rule: an income category and an expense one never meet
  /// in one operation.
  case mixedCategoryKinds
  /// Two actions fill one field: only the first would count.
  case twoActionsOnOneField(RuleField)
  case unknownTag(UUID)
  /// A rule that sets an expense category on income, or the other way round, has nothing to do:
  /// the kinds the conditions allow never take that category.
  case categoryNeverFits
  /// «More than A» and «less than B» with A not below B: no sum satisfies both.
  case contradictoryAmounts
  /// Two different kinds of operation in one rule: an operation is of one kind.
  case contradictoryKinds
  case impossibleAmount
  case retiredPlace(UUID)
  case retiredAccount(UUID)
}

public enum RuleValidator {
  /// What stops the rule being saved; empty when it is fine. `tags` is the set of live tags
  /// when the caller can name it.
  public static func problems(
    of rule: Rule, tree: CategoryTree, tags: Set<UUID>? = nil, live: RuleLiveReferences? = nil
  ) -> [RuleProblem] {
    var found: [RuleProblem] = []
    func add(_ problem: RuleProblem) { if !found.contains(problem) { found.append(problem) } }
    if rule.conditions.isEmpty { add(.noConditions) }
    if rule.actions.isEmpty { add(.noActions) }
    for condition in rule.conditions {
      switch condition {
      case .textContains(let text):
        if NameKey.fold(text).isEmpty { add(.emptyText) }
      case .amountAbove(let amount), .amountBelow(let amount):
        if amount.isNegative { add(.negativeAmount) }
      case .weekdays(let days):
        if days.isEmpty || days.contains(where: { !(1...7).contains($0) }) { add(.badWeekdays) }
      case .timeBetween(let from, let to):
        if !(0..<1440).contains(from) || !(0..<1440).contains(to) || from == to { add(.badTime) }
      case .category(let id):
        if tree[id] == nil { add(.unknownCategory(id)) }
      case .place, .account, .card, .kind:
        break
      }
    }
    let lowest = rule.conditions.compactMap { condition -> AmountE4? in
      if case .amountAbove(let amount) = condition { return amount }
      return nil
    }.max()
    let highest = rule.conditions.compactMap { condition -> AmountE4? in
      if case .amountBelow(let amount) = condition { return amount }
      return nil
    }.min()
    // Strict bounds must leave at least one stored unit, including at the edges of Int64.
    let minimum = max(0, lowest.map { Decimal($0.raw) + 1 } ?? 0)
    let maximum = min(Decimal(Int64.max), highest.map { Decimal($0.raw) - 1 } ?? Decimal(Int64.max))
    // Invalid bounds already have a problem, so feasibility is checked only for valid amounts.
    if !found.contains(.negativeAmount), minimum > maximum {
      add(lowest != nil && highest != nil ? .contradictoryAmounts : .impossibleAmount)
    }
    let transactionKinds = Set(
      rule.conditions.compactMap { condition -> TransactionKind? in
        if case .kind(let kind) = condition { return kind }
        return nil
      })
    if transactionKinds.count > 1 { add(.contradictoryKinds) }
    var seenFields: Set<RuleField> = []
    var kinds: Set<CategoryKind> = []
    for action in rule.actions {
      if action.field != .tag, !seenFields.insert(action.field).inserted {
        add(.twoActionsOnOneField(action.field))
      }
      switch action {
      case .setCategory(let id):
        guard let category = tree[id] else {
          add(.unknownCategory(id))
          continue
        }
        if category.archived || (tree.parent(of: id)?.archived ?? false) {
          add(.retiredCategory(id))
        }
        if tree.systemRole(of: id) != nil { add(.systemCategory(id)) }
        kinds.insert(category.kind)
      case .addTag(let id):
        if let tags, !tags.contains(id) { add(.unknownTag(id)) }
      case .setQuality, .setForWhom, .setForPerson, .setPlace:
        break
      }
    }
    for condition in rule.conditions {
      if case .category(let id) = condition, let category = tree[id] { kinds.insert(category.kind) }
    }
    if kinds.count > 1 { add(.mixedCategoryKinds) }
    let allowedKinds = rule.conditions.compactMap { condition -> TransactionKind? in
      if case .kind(let kind) = condition { return kind }
      return nil
    }
    if let kind = allowedKinds.first, let target = kinds.first, kinds.count == 1,
      kind.categoryKind != target
    {
      add(.categoryNeverFits)
    }
    if let live {
      for reference in deadReferences(of: rule, live: live) {
        switch reference.kind {
        case .place: add(.retiredPlace(reference.id))
        case .account: add(.retiredAccount(reference.id))
        case .card, .person, .category, .tag: break
        }
      }
    }
    return found
  }
}

/// The places, accounts, cards and people that are alive (not deleted, not in the archive): what
/// a rule can still match on or set.
public struct RuleLiveReferences: Hashable, Sendable {
  public var places: Set<UUID>
  public var accounts: Set<UUID>
  public var cards: Set<UUID>
  public var people: Set<UUID>

  public init(
    places: Set<UUID> = [], accounts: Set<UUID> = [], cards: Set<UUID> = [],
    people: Set<UUID> = []
  ) {
    self.places = places
    self.accounts = accounts
    self.cards = cards
    self.people = people
  }

  func contains(_ kind: RuleReferenceKind, _ id: UUID) -> Bool {
    switch kind {
    case .place: places.contains(id)
    case .account: accounts.contains(id)
    case .card: cards.contains(id)
    case .person: people.contains(id)
    case .category, .tag: true
    }
  }
}

/// A record a rule names that is deleted or archived: the rule can no longer fire (a condition
/// on it never matches new operations) or would set something nobody can pick any more.
public struct RuleDeadReference: Hashable, Sendable {
  public var kind: RuleReferenceKind
  public var id: UUID
}

extension RuleValidator {
  /// Dead references also cover cards and people so saved rules retain warnings beyond the place and account save checks.
  public static func deadReferences(
    of rule: Rule, live: RuleLiveReferences
  ) -> [RuleDeadReference] {
    var found: [RuleDeadReference] = []
    let named = rule.conditions.flatMap(\.references) + rule.actions.flatMap(\.references)
    for reference in named where !live.contains(reference.kind, reference.id) {
      let dead = RuleDeadReference(kind: reference.kind, id: reference.id)
      if !found.contains(dead) { found.append(dead) }
    }
    return found
  }
}
