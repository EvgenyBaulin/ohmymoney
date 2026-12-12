import AppCore
import AppKit
import SwiftUI
import XCTest

@testable import OhMyMoney

@MainActor
final class DebtsHangTests: XCTestCase {
  private let today = DateOnly(year: 2026, month: 12, day: 3)

  private func measured<T>(_ name: String, _ work: () throws -> T) rethrows -> T {
    let clock = ContinuousClock()
    let start = clock.now
    let result = try work()
    let elapsed = start.duration(to: clock.now)
    print("Debts timing: \(name): \(elapsed)")
    XCTAssertLessThan(elapsed, .milliseconds(100), "\(name) took \(elapsed)")
    return result
  }

  private func models() -> (DebtsBoard, DebtsLadderCard?, [CreditCardDebtLine]) {
    let debts = (0..<12).map { index in
      Debt(
        direction: index == 10 ? .owedToMe : .iOwe,
        type: index == 0 ? .creditCard : index == 11 ? .installment : .loan,
        name: "Synthetic debt \(index)", interestRate: index == 11 ? 0 : 12,
        monthlyPaymentE4: index == 2 ? nil : AmountE4(whole: index == 1 ? 100 : 10_000),
        paymentDay: 15, origin: index == 11 ? .purchase : .existing,
        repayMonths: index == 2 ? 36 : nil, parts: index == 11 ? 6 : nil,
        pause: index == 3
          ? DebtPause(
            from: DateOnly(year: 2026, month: 11, day: 1),
            to: DateOnly(year: 2027, month: 1, day: 31)) : nil)
    }
    var journal = debts.map {
      DebtEntry(
        debtId: $0.id, date: DateOnly(year: 2026, month: 9, day: 1),
        amountE4: AmountE4(whole: 1_000_000), kind: .borrowed)
    }
    journal += debts.prefix(6).map {
      DebtEntry(
        debtId: $0.id, date: DateOnly(year: 2026, month: 10, day: 15),
        amountE4: -AmountE4(whole: 10_000), kind: .payment)
    }
    let book = PlanningBook(debtEntries: journal)
    let ledger = Ledger(dataset: Dataset(debts: debts, planning: book), calendar: .utc)
    let overview = DebtsOverview.build(
      ledger: ledger, book: book, today: today, rubPerUnit: [:])
    let states = Dictionary(uniqueKeysWithValues: overview.iOwe.map { ($0.id, $0.dues) })
    let balances = Dictionary(uniqueKeysWithValues: overview.iOwe.map { ($0.id, $0.balance) })
    let candidates = measured("LadderSection candidates") {
      DebtLadder.candidates(
        debts: debts, states: states, balances: balances, accounts: .empty,
        settings: .standard, rubPerUnit: [:])
    }
    let board = measured("DebtsBoard.init") { DebtsBoard(overview: overview, people: []) }
    let ladder = measured("DebtsLadderCard.init") {
      DebtsLadderCard(
        candidates: candidates, extra: AmountE4(whole: 1_000), method: .avalanche,
        start: today.monthKey)
    }
    let cards = (0..<11).map { index in
      CreditCardDebtLine(
        accountId: UUID(), name: "Synthetic credit card \(index)", currency: .rub,
        debtE4: AmountE4(whole: 10_000), debtRub: AmountE4(whole: 10_000),
        missedDue: DateOnly(year: 2026, month: 11, day: 30))
    }
    return (board, ladder, cards)
  }

  func testBoardModelsFinishWithinMainThreadBudget() {
    _ = models()
  }

  func testTwelveDebtBoardLaysOutWithinTwoSeconds() throws {
    executionTimeAllowance = 60
    let (board, ladder, cards) = models()
    let environment = AppEnvironment()
    let previous = environment.language.choice
    defer { environment.language.choice = previous }
    for language: AppLanguage.Choice in [.russian, .english] {
      environment.language.choice = language
      for width: CGFloat in [800, 1_208, 1_208.5] {
        let view = DebtsBoardView(
          board: board, ladder: ladder, cardDebts: cards, withoutRate: 0, reviewCount: 0,
          select: { _ in }, delete: { _ in }, create: {}, review: {}
        ).appDependencies(.forTests(environment))
        let window = NSWindow(
          contentRect: CGRect(x: 0, y: 0, width: width, height: 860), styleMask: [.titled],
          backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer {
          window.contentView = nil
          window.close()
        }
        let clock = ContinuousClock()
        let start = clock.now
        // dependencies: handed to `view` where it is built, above.
        window.contentView = NSHostingView(rootView: view)
        window.orderFront(nil)
        for _ in 0..<12 {
          window.layoutIfNeeded()
          window.displayIfNeeded()
          RunLoop.main.run(until: Date().addingTimeInterval(0.01))
        }
        let elapsed = start.duration(to: clock.now)
        print("Debts layout: \(language), \(width): \(elapsed)")
        XCTAssertLessThan(elapsed, .seconds(2))
      }
    }
  }
}
