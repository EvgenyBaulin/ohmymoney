import CoreKit
import Foundation
import Testing

@testable import CorePlanning

@Suite("What to do now")
struct WhatToDoNowTests {
  private let today = DateOnly(year: 2026, month: 11, day: 5)

  private func payment(_ name: String, due: DateOnly?, active: Bool = true) -> ScheduledPayment {
    var payment = ScheduledPayment(name: name, amountE4: AmountE4(whole: 100))
    payment.nextDate = due
    payment.active = active
    return payment
  }

  @Test func nothingToDoIsAnEmptyList() {
    let list = WhatToDoNow.list(
      payments: [
        payment("later", due: today.adding(days: 1)), payment("off", due: today, active: false),
      ],
      reviews: [DoNowSource(id: "a", count: 0)], today: today)
    #expect(list.isEmpty)
    #expect(list.more == 0)
  }

  @Test func overdueAndTodayComeFirstOldestFirst() {
    let today1 = payment("today", due: today)
    let old = payment("old", due: today.adding(days: -5))
    let older = payment("older", due: today.adding(days: -9))
    let list = WhatToDoNow.list(
      payments: [today1, old, older], reviews: [DoNowSource(id: "r", count: 4)], today: today)
    #expect(list.items.map(\.paymentId) == [older.id, old.id, today1.id])
    #expect(list.items.map { $0.isOverdue(today: today) } == [true, true, false])
    #expect(list.more == 1)
  }

  @Test func aPartQuestionComesBeforeTheDuePayment() {
    let payment = payment("Rent", due: today)
    let due = today.adding(days: -2)
    let question = DoNowItem(
      id: "close:\(payment.id.uuidString):\(due.iso)", action: .closeRemainder,
      paymentId: payment.id, day: due)
    let list = WhatToDoNow.list(
      payments: [payment], partQuestions: [question],
      reviews: [DoNowSource(id: "inbox", count: 1)], today: today)
    #expect(list.items.map(\.action) == [.closeRemainder, .post, .review])
    #expect(list.items.first?.paymentId == payment.id)
    #expect(list.items.first?.day == due)
  }

  @Test func reviewComesBeforeStatementsAndAfterPayments() {
    let list = WhatToDoNow.list(
      payments: [payment("p", due: today)],
      reviews: [DoNowSource(id: "inbox", count: 3)],
      statements: [DoNowSource(id: "bank", count: 1)], today: today)
    #expect(list.items.map(\.action) == [.post, .review, .load])
    #expect(list.items[1].count == 3)
    #expect(list.more == 0)
  }

  @Test func atMostThreeAndTheRestIsCounted() {
    let payments = (1...5).map { payment("p\($0)", due: today.adding(days: -$0)) }
    let list = WhatToDoNow.list(
      payments: payments, statements: [DoNowSource(id: "s", count: 2)], today: today)
    #expect(list.items.count == WhatToDoNow.limit)
    #expect(list.items.allSatisfy { $0.action == .post })
    #expect(list.more == 3)
  }

  @Test func theOrderDoesNotDependOnTheInputOrder() {
    let payments = [payment("b", due: today), payment("a", due: today)]
    let first = WhatToDoNow.list(payments: payments, today: today)
    let second = WhatToDoNow.list(payments: payments.reversed(), today: today)
    #expect(first == second)
  }

  @Test func anIncomeThatDidNotComeAsksAfterPaymentsAndBeforeReviews() {
    let late = OverdueIncomeItem(
      incomeId: UUID(), name: "Project", due: today.adding(days: -3), rub: AmountE4(whole: 10),
      isOneOff: true)
    let recurring = OverdueIncomeItem(
      incomeId: UUID(), name: "Salary", due: today.adding(days: -4), rub: AmountE4(whole: 10),
      isOneOff: false)
    let list = WhatToDoNow.list(
      payments: [payment("p", due: today)], overdueIncomes: [late, recurring],
      reviews: [DoNowSource(id: "inbox", count: 3)], today: today)
    // A recurring income asks too (about that due alone), the oldest due first.
    #expect(list.items.map(\.action) == [.post, .income, .income])
    #expect(list.items[1].incomeId == recurring.incomeId)
    #expect(list.items[1].recurring)
    #expect(list.items[2].incomeId == late.incomeId)
    #expect(list.items[2].day == late.due)
    #expect(!list.items[2].recurring)
    #expect(list.more == 1)
  }

  @Test func oneItemPerIncomeWhateverHowManyDueDatesPassed() {
    let id = UUID()
    let first = OverdueIncomeItem(
      incomeId: id, name: "Project", due: today.adding(days: -9), rub: nil, isOneOff: true)
    let second = OverdueIncomeItem(
      incomeId: id, name: "Project", due: today.adding(days: -2), rub: nil, isOneOff: true)
    let list = WhatToDoNow.list(payments: [], overdueIncomes: [second, first], today: today)
    #expect(list.items.count == 1)
    #expect(list.items.first?.day == first.due)
  }
  /// «Заявление на досрочку» (0398, 0575): the application for an early repayment the owner
  /// planned asks from its day of filing through the day of the repayment, after the payments due
  /// and before the incomes that did not come; the other debt reminders stay in the full list.
  @Test func aPrepayApplicationAsksAfterDuePaymentsAndBeforeIncomes() throws {
    let debt = UUID()
    let fileBy = today.adding(days: -1)
    let prepayOn = today.adding(days: 2)
    let reminders: [DebtReminder] = [
      .creditHistory(half: HalfYear(containing: today)),
      .prepayNotice(
        debtId: debt, fileBy: fileBy, prepayOn: prepayOn, amountE4: AmountE4(whole: 50_000)),
      .pledgeDue(debtId: UUID(), returnBy: today, overdue: false),
    ]
    let prepay = DoNowSources.prepayNotices(reminders)
    #expect(prepay.count == 1)
    let item = try #require(prepay.first)
    #expect(item.action == .prepay)
    #expect(item.debtId == debt)
    #expect(item.day == fileBy)
    #expect(item.scheduled == prepayOn)
    #expect(item.amountE4 == AmountE4(whole: 50_000))
    // «Готово» here puts the line of «Стоит посмотреть» away too: one key for both.
    #expect(item.id == reminders[1].id)
    let late = OverdueIncomeItem(
      incomeId: UUID(), name: "Project", due: today.adding(days: -3), rub: nil, isOneOff: true)
    let list = WhatToDoNow.list(
      payments: [payment("p", due: today)], overdueIncomes: [late], prepayNotices: prepay,
      reviews: [DoNowSource(id: "inbox", count: 3)], today: today)
    #expect(list.items.map(\.action) == [.post, .prepay, .income])
    #expect(list.more == 1)
  }

  @Test func twoPrepayApplicationsAskTheEarliestFilingFirst() {
    let early = DebtReminder.prepayNotice(
      debtId: UUID(), fileBy: today.adding(days: -2), prepayOn: today, amountE4: AmountE4(whole: 1))
    let later = DebtReminder.prepayNotice(
      debtId: UUID(), fileBy: today, prepayOn: today.adding(days: 1), amountE4: AmountE4(whole: 1))
    let list = WhatToDoNow.list(
      payments: [], prepayNotices: DoNowSources.prepayNotices([later, early]), today: today)
    #expect(list.items.map(\.id) == [early.id, later.id])
  }
}
