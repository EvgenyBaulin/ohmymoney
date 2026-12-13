import CoreAccounting
import CoreAnalytics
import CoreKit
import CoreSample
import Foundation
import Testing

@testable import CorePlanning

/// One small synthetic history per date and zone. No wall clock, system zone or real data.
@Suite("Core computations with a substituted today", .serialized)
struct ShiftedTodayTests {
  static let days: [DateOnly] = {
    let edges = [
      "2026-01-31", "2026-02-28", "2028-02-29", "2026-03-01", "2026-03-29",
      "2026-03-31", "2026-10-25", "2026-12-31", "2027-01-01",
    ].map { DateOnly(iso: $0)! }
    var random = SeededRandom(seed: 20_261_213)
    var extra: [DateOnly] = []
    while extra.count < 12 {
      let candidate = DateOnly(year: 2026, month: 1, day: 1)
        .adding(days: random.int(in: 0...1095))
      if !edges.contains(candidate) && !extra.contains(candidate) { extra.append(candidate) }
    }
    return edges + extra
  }()

  private func realDay(_ day: DateOnly, in calendar: CalendarContext) {
    // Foundation normalizes February 30: a round trip must preserve all three components.
    #expect(calendar.day(of: calendar.startOfDay(day)) == day)
    #expect((1...12).contains(day.month))
    #expect((1...calendar.daysInMonth(day.monthKey)).contains(day.day))
  }

  private func wholeE4(_ amounts: [AmountE4]) throws {
    for amount in amounts {
      #expect(try AmountE4(decimal: amount.decimal) == amount)
      #expect(amount.decimal * 10_000 == Decimal(amount.raw))
    }
    let sum = amounts.reduce(Decimal.zero) { $0 + $1.decimal }
    #expect(try AmountE4(decimal: sum) == AmountE4.sum(amounts))
  }

  @Test(arguments: days)
  func computationsKeepTheirInvariants(today: DateOnly) throws {
    let berlin = try #require(TimeZone(identifier: "Europe/Berlin"))
    for calendar in [CalendarContext.utc, CalendarContext(timeZone: berlin)] {
      let seed = UInt64(today.year * 10_000 + today.month * 100 + today.day)
      let now = calendar.endOfDay(today)
      let set = SampleDataGenerator(seed: seed).generate(
        months: 6, endingOn: today, calendar: calendar, language: "en"
      ).withEveryFeature(seed: seed, calendar: calendar, language: "en", now: now)
      let dataset = Dataset(
        entries: set.entries, links: set.links, categories: set.categories, people: set.people,
        places: set.places, events: set.events, paymentMethods: set.paymentMethods,
        debts: set.debts, goals: set.goals, planning: set.planningBook,
        settings: AnalyticsSettings(cashbackCategoryId: set.cashbackCategoryId),
        transfers: set.transfers, accountGroups: set.accountGroups,
        accountSettings: AccountSettings(storedValues: set.settings), cards: set.cards,
        cashbackRules: set.cashbackRules)
      let ledger = Ledger(dataset: dataset, calendar: calendar)
      #expect(!ledger.rows.isEmpty)
      #expect(set.lastDay == today)
      for entry in set.entries {
        #expect(entry.isBalanced)
        #expect(AmountE4.sum(entry.parts.map(\.amountRubE4)) == entry.transaction.amountRubE4)
        try wholeE4(entry.parts.map(\.amountE4) + entry.parts.map(\.amountRubE4))
        realDay(calendar.day(of: entry.transaction), in: calendar)
      }

      let rates: [CurrencyCode: Decimal] = [
        CurrencyCode.rub: Decimal(1), CurrencyCode.usd: Decimal(90),
        CurrencyCode.eur: Decimal(100),
      ]
      let planning: PlanningSnapshot = PlanningSnapshot.build(
        ledger: ledger, today: today, now: now,
        rubPerUnit: rates)
      let balances: AccountBalances = planning.accounts.balances
      #expect(!balances.keys.isEmpty)
      // The sample writer tracks final balances independently of AccountBalances.
      for key in balances.keys {
        let balance = try #require(balances[key])
        let latest = balances.anchors(key).last { $0.at <= now }
        #expect(balance.anchor?.id == latest?.balance.id)
        let moved = AmountE4.sum(balance.movements.map { $0.amountE4 })
        #expect(balance.movedSinceAnchor == moved)
        #expect(balance.amountE4 == latest.map { $0.balance.actualE4 + moved })
        #expect(balance.amountE4 == set.accountExpectations[key])
        for movement in balance.movements {
          #expect(movement.at <= now)
          if let anchorAt = balance.anchorAt { #expect(movement.at > anchorAt) }
          realDay(calendar.day(of: movement.at), in: calendar)
        }
        try wholeE4(balance.movements.map { $0.amountE4 })
      }

      for status in planning.scheduled {
        let start = try #require(status.payment.nextDate)
        for due in status.dueDates + [status.nextDue] {
          realDay(due, in: calendar)
          #expect(due >= start)
        }
      }
      #expect(!planning.expected.isEmpty)
      for status in planning.expected {
        for occurrence in status.occurrences {
          realDay(occurrence.due, in: calendar)
          realDay(occurrence.scheduled, in: calendar)
          if let start = status.income.dueDate {
            #expect(occurrence.scheduled >= start)
            #expect(occurrence.due >= start)
          }
          #expect(occurrence.remaining == max(.zero, occurrence.total - occurrence.received))
          try wholeE4([occurrence.total, occurrence.received, occurrence.remaining])
        }
      }
      for payment in planning.upcoming { realDay(payment.due, in: calendar) }
      for transfer in set.transfers { realDay(calendar.day(of: transfer), in: calendar) }
      for count in set.reconciliations { realDay(calendar.day(of: count), in: calendar) }
      let states = DebtDues.states(
        debts: set.debts, ledger: ledger, journal: set.debtEntries, today: today)
      #expect(!states.isEmpty)
      for state in states.values {
        guard let first = state.firstDue else { continue }
        realDay(first, in: calendar)
        // A bounded year of each schedule reaches February and the year boundary.
        for index in 0..<12 {
          let due = state.due(index)
          realDay(due, in: calendar)
          #expect(due >= first)
          if index > 0 { #expect(due > state.due(index - 1)) }
          try wholeE4([state.amount(ofDue: index)])
        }
      }

      // This API returns a concrete remainder even with little history: no notEnoughData.
      let remainder = MonthForecast.remainder(
        ledger: ledger, today: today, scheduledOperations: planning.matches.operationIds)
      #expect(remainder.computedFor == today)
      #expect(remainder.daysLeft == calendar.daysInMonth(today.monthKey) - today.day)
      #expect(.zero <= remainder.p10 && remainder.p10 <= remainder.middle)
      #expect(remainder.middle <= remainder.p90)
      if today == today.monthKey.lastDay { #expect(remainder.p90 == .zero) }
      let month = MonthForecast(
        spent: planning.spentThisMonth, planned: planning.planned.total, remainder: remainder)
      try wholeE4([month.p10, month.p50, month.p90])
      let plan: AccountMonthPlan = AccountMonthPlan.build(ledger: ledger, planning: planning)
      let forecast: AccountForecast = plan.forecast(remainder: remainder)
      #expect(forecast.computedFor == today)
      #expect(forecast.through == today.monthKey.lastDay)
      realDay(forecast.through, in: calendar)
      let lines: [AccountForecast.Line] = forecast.sections.flatMap { $0.lines }
      for line in lines {
        let bands: [AccountForecast.Band] =
          [line.spending, line.balance, line.balanceRub].compactMap { $0 }
        for band in bands {
          #expect(band.low <= band.middle && band.middle <= band.high)
          try wholeE4([band.low, band.middle, band.high])
        }
      }
      for flow in plan.flows {
        let additions: AmountE4 = flow.writtenAhead + flow.income + flow.interest
        let payments: AmountE4 = flow.scheduled + flow.debts
        let losses: AmountE4 = flow.reconcileLoss + flow.othersSpending
        let expectedBase: AmountE4? = flow.now.map { current in
          current + additions - payments - losses
        }
        #expect(flow.base == expectedBase)
        try wholeE4([
          flow.writtenAhead, flow.income, flow.interest, flow.scheduled, flow.debts,
          flow.reconcileLoss, flow.othersSpending,
        ])
      }
    }
  }
}
