import CoreAccounting
import CoreAnalytics
import CoreKit
import Foundation

/// «Остаток сентября — X»: what is left of the month just past, and where to put it.
public struct MonthRestOffer: Hashable, Sendable {
  /// The month the rest is of.
  public var month: MonthKey
  public var amountE4: AmountE4
  /// `nil`: ask the owner and remember.
  public var target: MonthRestTarget?

  public init(month: MonthKey, amountE4: AmountE4, target: MonthRestTarget?) {
    self.month = month
    self.amountE4 = amountE4
    self.target = target
  }
}

/// The rest of the month just past: «Остаток сентября — X».
public enum MonthRest {
  /// The last day of a month the offer is made on.
  public static let lastOfferDay = 10

  /// From the 1st through the 10th, until the owner allocated or declined it
  /// (`monthRestDone`): the balance at the end of the previous month less outstanding payments.
  /// When the earlier balances are unknown, the current free sum less income received this
  /// month is used. Nothing is offered at zero or with no count.
  /// Where to: the cushion while it has a goal not reached, else the target the owner
  /// chose last (a goal only while it is live), else `nil` — the owner is asked.
  public static func offer(
    today: DateOnly, free: FreeMoney, settings: AllocationSettings, cushion: CushionStatus,
    goals: [GoalStatus], ledger: Ledger? = nil,
    rubPerUnit: [CurrencyCode: Decimal] = [:], now: Date? = nil
  ) -> MonthRestOffer? {
    guard today.day <= lastOfferDay else { return nil }
    let month = today.monthKey.previous
    guard settings.monthRestDone != month, let main = free.main else { return nil }
    let base = ledger.map {
      previousBalance(
        ledger: $0, today: today, currentFree: main, rubPerUnit: rubPerUnit,
        now: now ?? $0.calendar.endOfDay(today))
    } ?? main
    let amount = base - free.plan.scheduled - free.plan.debts
    guard amount.raw > 0 else { return nil }
    var target: MonthRestTarget?
    if let goal = cushion.goal, !goal.reached, cushion.state != .noAccounts {
      target = .cushion
    } else {
      switch settings.monthRestTarget {
      case .cushion?: target = cushion.state == .noAccounts ? nil : .cushion
      case .goal(let id)?:
        target = goals.contains { $0.goal.id == id && !$0.goal.archived } ? .goal(id) : nil
      case nil: target = nil
      }
    }
    return MonthRestOffer(month: month, amountE4: amount, target: target)
  }

  private static func previousBalance(
    ledger: Ledger, today: DateOnly, currentFree: AmountE4,
    rubPerUnit: [CurrencyCode: Decimal], now: Date
  ) -> AmountE4 {
    let boundary = ledger.calendar.startOfDay(today.monthKey.firstDay).addingTimeInterval(-0.001)
    let current = AccountsSnapshot.build(
      dataset: ledger.dataset, now: now, calendar: ledger.calendar,
      rubPerUnit: rubPerUnit, localeIdentifier: "en_US")
    let previous = AccountsSnapshot.build(
      dataset: ledger.dataset, now: boundary, calendar: ledger.calendar,
      rubPerUnit: rubPerUnit, localeIdentifier: "en_US")
    let keys = current.sections.filter(\.inSummary).flatMap(\.accounts).flatMap(\.keys)
      .filter { $0.balance != nil }
    if !keys.isEmpty, let total = previous.inSummaryTotalRub,
      keys.allSatisfy({ previous.balances.balance($0.key, at: boundary) != nil })
    {
      return total
    }
    let incomes = Set(ledger.dataset.entries.filter {
      !$0.transaction.isDeleted && $0.transaction.kind == .income
    }.map(\.id))
    var received = AmountE4.zero
    for line in keys {
      for movement in current.balances.movements(line.key, after: boundary, through: now) {
        guard case .operation(let id) = movement.source, incomes.contains(id) else { continue }
        let rate = line.key.currency == .rub ? 1 : rubPerUnit[line.key.currency]
        if let rate, let rubles = try? AmountE4(decimal: movement.amountE4.decimal * rate) {
          received += rubles
        }
      }
    }
    return currentFree - received
  }

}
