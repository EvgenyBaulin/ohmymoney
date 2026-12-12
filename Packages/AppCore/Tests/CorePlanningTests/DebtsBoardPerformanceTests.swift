import CoreAnalytics
import CoreKit
import Foundation
import Testing

@testable import CorePlanning

@Suite("Synthetic debts board performance", .serialized)
struct DebtsBoardPerformanceTests {
  private let today = DateOnly(year: 2026, month: 12, day: 3)

  private func measured<T>(_ name: String, _ work: () -> T) -> T {
    let clock = ContinuousClock()
    let start = clock.now
    let result = work()
    let elapsed = start.duration(to: clock.now)
    print("Debts timing: \(name): \(elapsed)")
    #expect(elapsed < .milliseconds(100), "\(name) took \(elapsed)")
    return result
  }

  @Test(
    .timeLimit(.minutes(1)),
    arguments: [
      "card", "old", "belowInterest", "noPayment", "zeroPayment", "pause", "wizard",
      "owedToMe", "instalments", "zeroInstalment", "zeroAmountInstalment", "overdue", "oldPause",
      "oldPauseLowPayment",
    ])
  func boardCoreCalls(shape: String) throws {
    var debt = Debt(
      direction: shape == "owedToMe" ? .owedToMe : .iOwe,
      type: shape == "card"
        ? .creditCard
        : ["instalments", "zeroAmountInstalment"].contains(shape) ? .installment : .loan,
      name: shape, interestRate: 12,
      monthlyPaymentE4: AmountE4(
        whole: ["belowInterest", "oldPauseLowPayment"].contains(shape) ? 100 : 10_000),
      paymentDay: 15)
    if shape == "noPayment" || shape == "wizard" { debt.monthlyPaymentE4 = nil }
    if shape == "zeroPayment" { debt.monthlyPaymentE4 = .zero }
    if shape == "wizard" { debt.repayMonths = 36 }
    if debt.type == .installment { debt.parts = 6 }
    let old = shape.hasPrefix("old")
    let first = DateOnly(year: old ? 1927 : 2026, month: 9, day: 1)
    if shape == "pause" || shape.hasPrefix("oldPause") {
      debt.pause = DebtPause(
        from: DateOnly(year: 2026, month: 11, day: 1),
        to: DateOnly(year: 2027, month: 1, day: 31))
    }
    let journal = [
      DebtEntry(
        debtId: debt.id, date: first,
        amountE4: shape == "zeroAmountInstalment" ? .zero : AmountE4(whole: 1_000_000),
        kind: .borrowed)
    ]
    let typed =
      shape == "zeroInstalment"
      ? [
        DebtInstalmentStep(debtId: debt.id, fromIndex: 0, amountE4: .zero),
        DebtInstalmentStep(debtId: debt.id, fromIndex: 3, amountE4: AmountE4(whole: 10_000)),
      ] : []
    let book = PlanningBook(debtEntries: journal)
    let ledger = Ledger(
      dataset: Dataset(debts: [debt], planning: book, debtInstalments: typed), calendar: .utc)
    let states = measured("\(shape) states") {
      DebtDues.states(debts: [debt], ledger: ledger, journal: journal, today: today)
    }
    let state = try #require(states[debt.id])
    let firstUnpaid = measured("\(shape) firstUnpaid") { state.firstUnpaid }
    if let firstUnpaid {
      _ = measured("\(shape) owed due") { state.owed(firstUnpaid) }
      _ = measured("\(shape) isUnpaid") { state.isUnpaid(firstUnpaid) }
    }
    _ = measured("\(shape) unpaid") { state.unpaid(through: today) }
    _ = measured("\(shape) owed through") { state.owed(through: today) }
    _ = measured("\(shape) firstIndex") { state.firstIndex(onOrAfter: today) }
    let accounts = AccountsSnapshot.empty
    let candidates = measured("\(shape) candidates") {
      DebtLadder.candidates(
        debts: [debt], states: states, balances: [:], accounts: accounts,
        settings: DebtSettings(), rubPerUnit: [:])
    }
    _ = measured("\(shape) plan") {
      DebtLadder.plan(candidates, extraRub: .zero, method: .avalanche, start: today.monthKey)
    }
    _ = measured("\(shape) compare") {
      DebtLadder.compare(candidates, extraRub: AmountE4(whole: 1_000), start: today.monthKey)
    }
    _ = measured("\(shape) load") {
      DebtLoad.load(
        debts: [debt], ledger: ledger, today: today, income: AmountE4(whole: 100_000),
        rubPerUnit: [:], dues: states)
    }
    _ = measured("\(shape) credit card lines") {
      CreditCardDebts.lines(states: [:], accounts: accounts, debts: [debt])
    }
  }

  @Test(.timeLimit(.minutes(1)))
  func twelveDebtsWithPaymentsBelowInterest() {
    let debts = (0..<12).map { index in
      let id = UUID()
      return LadderDebt(
        id: id, source: .debt(id), name: "Synthetic \(index)",
        balanceRub: AmountE4(whole: 1_000_000), ratePercent: 12,
        minimumRub: AmountE4(whole: 100))
    }
    let plan = measured("12 debts plan at horizon") {
      DebtLadder.plan(debts, extraRub: .zero, method: .avalanche, start: today.monthKey)
    }
    #expect(plan.months == nil)
    #expect(plan.firstMonths.count == 24)
    let comparison = measured("12 debts comparison at horizon") {
      DebtLadder.compare(debts, extraRub: AmountE4(whole: 1_000), start: today.monthKey)
    }
    let reference = DebtLadder.plan(
      debts, extraRub: AmountE4(whole: 1_000), method: .snowball, start: today.monthKey)
    #expect(comparison.snowball == reference)
    #expect(comparison.avalanche.method == .avalanche)
    #expect(comparison.snowball.method == .snowball)
    #expect(comparison.monthsSaved == nil)
  }

  @Test(.timeLimit(.minutes(1)))
  func elevenCreditCardsIncludingOneAlreadyRepresentedByADebt() {
    let lines = (0..<11).map { index in
      let account = PaymentMethod(
        name: "Synthetic card \(index)",
        credit: CreditCardTerms(
          limitE4: AmountE4(whole: 100_000), purchaseRate: 12, minPercent: 5))
      let balance = AmountE4(whole: -50_000)
      return AccountsSnapshot.AccountLine(
        account: account,
        keys: [
          AccountsSnapshot.KeyLine(
            key: BalanceKey(accountId: account.id, currency: .rub), balance: balance,
            rub: balance, anchorAt: nil, isHeld: true)
        ], totalRub: balance, unknown: 0)
    }
    let accounts = AccountsSnapshot(
      sections: [
        AccountsSnapshot.Section(group: nil, accounts: lines, totalRub: nil, inSummary: true)
      ], inSummaryTotalRub: nil, unanchored: [], withoutRate: [], balances: .empty)
    let states = Dictionary(
      uniqueKeysWithValues: lines.map {
        ($0.account.id, CreditCardState(phase: .debt, debtE4: AmountE4(whole: 50_000)))
      })
    let represented = Debt(direction: .iOwe, type: .creditCard, name: "Synthetic card 0")
    let shown = measured("11 credit cards lines") {
      CreditCardDebts.lines(states: states, accounts: accounts, debts: [represented])
    }
    #expect(shown.count == 10)
    let candidates = measured("11 credit cards candidates") {
      DebtLadder.candidates(
        debts: [], states: [:], balances: [:], accounts: accounts, settings: .standard,
        rubPerUnit: [:])
    }
    #expect(candidates.count == 11)
  }

  @Test(arguments: [0, 1, 14, 366], [1, 28, 30, 31])
  func pauseDatesMatchTheBoundedSchedule(everyDays: Int, paymentDay: Int) {
    let first = DateOnly(year: 1927, month: 1, day: paymentDay)
    func plain(_ index: Int) -> DateOnly {
      if everyDays > 0 { return first.adding(days: index * everyDays) }
      return DebtDueState.payday(paymentDay, in: first.monthKey.adding(months: index))
    }
    let pauses = [
      DebtPause(from: first.adding(days: -40), to: first.adding(days: -1)),
      DebtPause(from: first.adding(days: -1), to: first),
      DebtPause(from: first.adding(days: 1), to: first.adding(days: 2)),
      DebtPause(from: plain(1), to: plain(3)),
      DebtPause(from: plain(1).adding(days: 1), to: plain(3).adding(days: -1)),
      DebtPause(from: plain(1_198), to: plain(1_205)),
      DebtPause(from: plain(1_200), to: plain(1_205)),
    ]
    for pause in pauses {
      var state = DebtDueState(
        debtId: UUID(), firstDue: first, paidCount: 0, owes: true, paymentDay: paymentDay)
      state.pause = pause
      if everyDays > 0 { state.steps = DebtSteps(everyDays: everyDays, firstDue: first) }
      let skipped = (0..<1_200).filter { pause.contains(plain($0)) }
      for index in [0, 1, 2, 3, 10, 1_198, 1_199, 1_200] {
        let shift = skipped.first.map { index >= $0 ? skipped.count : 0 } ?? 0
        #expect(state.due(index) == plain(index + shift))
      }
    }
  }
}
