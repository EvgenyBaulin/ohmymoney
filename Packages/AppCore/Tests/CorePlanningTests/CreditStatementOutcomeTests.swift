import CoreAccounting
import CoreAnalytics
import CoreKit
import Foundation
import Testing

@testable import CorePlanning

/// The three ends of a credit card statement: paid in full, the minimum paid (the grace period is
/// lost and interest runs), the minimum not paid (overdue).
@Suite("Credit statement outcome")
struct CreditStatementOutcomeTests {
  private func day(_ text: String) -> DateOnly { DateOnly(iso: text)! }
  private func money(_ value: Int64) -> AmountE4 { AmountE4(whole: value) }

  private func run(paid: String?, today: String) throws -> (CreditStatement, CreditCardNow) {
    let books = CreditCardTests.books(
      CreditCardTests.twoPurchases,
      transfers: paid.map {
        [
          CreditCardTests.transfer(
            31, $0, on: "2026-11-12", from: CreditCardTests.mainId, to: CreditCardTests.cardId)
        ]
      } ?? [],
      today: today)
    let manual = CreditStatementOverride(
      accountId: books.account.id, closesOn: day("2026-11-05"), minimumE4: money(3200),
      due: day("2026-11-20"))
    let list = CreditStatements.statements(
      account: books.account, terms: books.account.credit!, movements: books.movements,
      balances: books.balances, through: books.today, calendar: .utc, overrides: [manual])
    let now = CreditStatements.now(
      account: books.account, terms: books.account.credit!, statements: list,
      movements: books.movements, balances: books.balances, today: books.today, calendar: .utc)
    return (try #require(list.last), now)
  }

  @Test func threeOutcomesAfterTheDueDay() throws {
    let full = try run(paid: "30000", today: "2026-11-25")
    #expect(full.0.outcome == .paidInFull)
    #expect(full.1.minimumOverdueDue == nil)
    let minimum = try run(paid: "3200", today: "2026-11-25")
    #expect(minimum.0.outcome == .minimumPaid)
    #expect(minimum.1.minimumOverdueDue == nil)
    let none = try run(paid: nil, today: "2026-11-25")
    #expect(none.0.outcome == .overdue)
    #expect(none.1.minimumOverdueDue == day("2026-11-20"))
    #expect(none.1.minimumOverdueE4 == money(3200))
  }

  @Test func dueDayItselfStillWaits() throws {
    let waiting = try run(paid: nil, today: "2026-11-20")
    #expect(waiting.0.outcome == .waiting)
    #expect(waiting.1.minimumOverdueDue == nil)
    let after = try run(paid: nil, today: "2026-11-21")
    #expect(after.0.outcome == .overdue)
  }

  @Test func overdueMinimumReminderIsNotPutAwayByGraceLine() throws {
    let none = try run(paid: nil, today: "2026-11-25")
    let id = UUID(uuidString: "00000000-0000-0000-0000-0000000000A1")!
    let list = DebtReminders.list(
      debts: [], costs: [], cards: [id: none.1], today: day("2026-11-25"), dismissed: [],
      creditHistoryEnabled: false, creditHistoryDone: nil)
    #expect(
      list.contains(
        .cardMinimumOverdue(accountId: id, due: day("2026-11-20"), minimumE4: money(3200))))
    let kept = try run(paid: "3200", today: "2026-11-25")
    let other = DebtReminders.list(
      debts: [], costs: [], cards: [id: kept.1], today: day("2026-11-25"), dismissed: [],
      creditHistoryEnabled: false, creditHistoryDone: nil)
    #expect(!other.contains { if case .cardMinimumOverdue = $0 { true } else { false } })
  }
}
