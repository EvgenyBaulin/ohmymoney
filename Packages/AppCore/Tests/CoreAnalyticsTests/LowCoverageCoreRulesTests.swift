import CoreAccounting
import CoreKit
import CorePlanning
import Foundation
import Testing

@testable import CoreAnalytics

private func coreRuleDay(_ iso: String) -> DateOnly { DateOnly(iso: iso)! }

private func coreRuleID(_ value: Int) -> UUID {
  UUID(uuidString: String(format: "00000000-0000-0000-0000-%012d", value))!
}

@Suite("The stored monthly cashback choice")
struct CashbackChoiceBookTests {
  @Test func absentExtrasReadAsEmptyAndStoredChoicesFilterByTheirOwnerAndMonth() {
    let account = coreRuleID(1)
    let otherAccount = coreRuleID(2)
    let bank = coreRuleID(3)
    let otherBank = coreRuleID(4)
    let category = coreRuleID(5)
    let month = MonthKey(year: 2026, month: 11)
    let nextMonth = month.next
    let mapping = BankCategoryMapping(
      bankId: bank, label: "Groceries", categoryId: category)
    let otherMapping = BankCategoryMapping(
      bankId: otherBank, label: "Travel", categoryId: category)
    let percent = CashbackPercent(e4: 25_000)!
    let offer = CashbackOffer(
      accountId: account, month: month, label: "Groceries", percent: percent, chosen: true)
    let cardOffer = CashbackOffer(
      accountId: account, cardId: coreRuleID(6), month: month, label: "Transport",
      percent: percent)
    let nextMonthOffer = CashbackOffer(
      accountId: account, month: nextMonth, label: "Fuel", percent: percent)
    let otherAccountOffer = CashbackOffer(
      accountId: otherAccount, month: month, label: "Dining", percent: percent)

    var dataset = Dataset()
    #expect(dataset.cashbackChoice == .empty)
    dataset.cashbackChoice = CashbackChoiceBook(
      mappings: [mapping, otherMapping],
      offers: [offer, cardOffer, nextMonthOffer, otherAccountOffer])

    #expect(dataset.cashbackChoice.mappings(ofBank: bank) == [mapping])
    #expect(dataset.cashbackChoice.mappings(ofBank: nil).isEmpty)
    #expect(dataset.cashbackChoice.mappings(ofBank: coreRuleID(99)).isEmpty)
    #expect(dataset.cashbackChoice.offers(of: account, month: month) == [offer, cardOffer])
    #expect(dataset.cashbackChoice.offers(of: otherAccount, month: month) == [otherAccountOffer])
    #expect(
      dataset.cashbackChoice.offers(of: account, month: MonthKey(year: 2026, month: 12))
        == [nextMonthOffer])
    #expect(dataset.cashbackChoice.offers(of: coreRuleID(99), month: month).isEmpty)
  }
}

@Suite("A debt start and its monthly due")
struct DebtStartCoreRuleTests {
  private let calendar = CalendarContext.utc

  private func debt(origin: DebtOrigin = .existing, day: Int? = 5) -> Debt {
    Debt(
      id: coreRuleID(10), direction: .iOwe, type: .loan, name: "Loan", paymentDay: day,
      origin: origin)
  }

  private func entry(
    _ id: Int, date: DateOnly? = nil, occurredAt: Date? = nil, debtId: UUID = coreRuleID(10)
  ) -> DebtEntry {
    DebtEntry(
      id: coreRuleID(id), debtId: debtId, date: date, amountE4: AmountE4(whole: 1),
      kind: .borrowed, occurredAt: occurredAt)
  }

  @Test func startUsesTheEarliestDatedOrMomentOnlyJournalLine() throws {
    let earlier = coreRuleDay("2026-02-28")
    let momentDay = coreRuleDay("2026-03-02")
    let moment = calendar.startOfDay(momentDay).addingTimeInterval(12 * 60 * 60)
    let journal = [
      entry(1, date: coreRuleDay("2026-03-01")),
      entry(2, occurredAt: moment),
      entry(3),
      entry(4, date: earlier, occurredAt: calendar.startOfDay(coreRuleDay("2026-01-01"))),
    ]

    #expect(DebtStart.day(of: journal, calendar: calendar) == earlier)
    #expect(DebtStart.day(of: [entry(5)], calendar: calendar) == nil)

    let days = DebtStart.days(
      of: journal + [
        entry(
          6, date: coreRuleDay("2026-01-15"),
          debtId: coreRuleID(11))
      ], calendar: calendar)
    #expect(days == [coreRuleID(10): earlier, coreRuleID(11): coreRuleDay("2026-01-15")])
    #expect(DebtStart.days(of: [entry(7)], calendar: calendar).isEmpty)
  }

  @Test func paymentDayAndPurchaseOriginDecideTheFirstMonthAtMonthEnds() throws {
    let start = coreRuleDay("2026-02-28")
    let february = MonthKey(year: 2026, month: 2)

    #expect(DebtStart.firstMonth(of: debt(day: nil), startsOn: start, calendar: calendar) == nil)
    #expect(DebtStart.firstMonth(of: debt(day: 0), startsOn: start, calendar: calendar) == nil)
    #expect(
      DebtStart.firstMonth(of: debt(day: 31), startsOn: start, calendar: calendar) == february)
    #expect(
      DebtStart.firstMonth(
        of: debt(origin: .purchase, day: 28), startsOn: start, calendar: calendar)
        == february.next)
    #expect(
      DebtStart.firstMonth(
        of: debt(origin: .purchase, day: 31), startsOn: start, calendar: calendar)
        == february.next)
    #expect(DebtStart.owes(due: start.adding(days: -1), startsOn: start) == false)
    #expect(DebtStart.owes(due: start, startsOn: start))
    #expect(DebtStart.owes(due: start.adding(days: -1), startsOn: nil))
  }

  @Test func paymentInItsFirstOwedMonthOrInTheOtherwiseEmptyStartMonthCountsOnce() {
    let loan = debt()
    let start = coreRuleDay("2026-09-15")
    let startMonth = start.monthKey
    let firstMonth = startMonth.next
    let paid: (MonthKey) -> Bool = { $0 == startMonth }

    #expect(
      DebtStart.isPaid(loan, for: firstMonth, startsOn: start, calendar: calendar, paidIn: paid))
    #expect(
      DebtStart.isPaid(loan, for: startMonth, startsOn: start, calendar: calendar, paidIn: paid))
    #expect(
      !DebtStart.isPaid(
        loan, for: firstMonth.next, startsOn: start, calendar: calendar, paidIn: paid))
    #expect(
      DebtStart.isPaid(
        loan, for: startMonth, startsOn: start, calendar: calendar, paidIn: { $0 == startMonth }))

    var noDay = loan
    noDay.paymentDay = nil
    #expect(
      !DebtStart.isPaid(noDay, for: firstMonth, startsOn: start, calendar: calendar) { _ in
        false
      })
    #expect(
      DebtStart.isPaid(loan, for: firstMonth, startsOn: nil, calendar: calendar) {
        $0 == firstMonth
      })
  }
}

@Suite("Currency gains keep only rate movement")
struct CurrencyGainCoreEdgeTests {
  @Test func zeroAndNegativeBalancesUseExactDecimalValuationAndSortPairs() {
    let usdKey = BalanceKey(accountId: coreRuleID(20), currency: .usd)
    let eurKey = BalanceKey(accountId: coreRuleID(21), currency: CurrencyCode("EUR"))
    let rates = DayRates(series: [
      .usd: [
        DayRate(day: coreRuleDay("2026-09-30"), perUnit: Decimal(string: "90.5")!),
        DayRate(day: coreRuleDay("2026-10-31"), perUnit: Decimal(string: "91")!),
      ],
      CurrencyCode("EUR"): [
        DayRate(day: coreRuleDay("2026-09-30"), perUnit: 100),
        DayRate(day: coreRuleDay("2026-10-31"), perUnit: 98),
      ],
    ])
    let result = CurrencyGain(
      inputs: [
        .init(
          key: eurKey, balanceAtStart: AmountE4(whole: 10), balanceAtEnd: AmountE4(whole: 10),
          flows: []),
        .init(key: usdKey, balanceAtStart: .zero, balanceAtEnd: .zero, flows: []),
      ], rates: rates, from: coreRuleDay("2026-10-01"), to: coreRuleDay("2026-10-31"))

    #expect(result.pairs.map(\.key) == [usdKey, eurKey])
    #expect(result.pairs.map(\.gain) == [.zero, AmountE4(whole: -20)])
    #expect(result.total == AmountE4(whole: -20))
  }

  @Test func invalidPeriodStillReturnsTheSuppliedDaysAndEmptyBalancesHaveNoPairs() {
    let from = coreRuleDay("2026-10-31")
    let to = coreRuleDay("2026-10-01")
    let result = CurrencyGain(
      balances: .empty, calendar: .utc, rates: .empty, from: from, to: to)

    #expect(result.from == from && result.to == to)
    #expect(result.pairs.isEmpty && result.uncounted.isEmpty && result.unpriced.isEmpty)
    #expect(result.total == .zero)
  }
}
