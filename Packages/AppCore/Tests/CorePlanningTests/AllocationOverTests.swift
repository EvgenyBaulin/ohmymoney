import CoreAccounting
import CoreAnalytics
import CoreKit
import Foundation
import Testing

@testable import CorePlanning

/// The sheet says so when the lines ask for more than is left, asks a second time only for what
/// is still unallocated, and says «нет курса» instead of a silent zero.
@Suite("The allocation sheet: more than there is, a second visit, a missing rate")
struct AllocationOverTests {
  typealias B = B3Book

  private func setup(
    income amount: String, currency: CurrencyCode = .rub, rub: String? = nil
  )
    -> (AllocationTests.Setup, UUID)
  {
    var setup = AllocationTests.Setup()
    let income = setup.book.operation(
      .income, amount, on: B.day(10, 5), category: setup.salary, currency: currency,
      rub: rub, account: setup.main)
    return (setup, income)
  }

  @Test func theLinesAskingMoreThanIsLeftAreOverspent() {
    var (setup, income) = setup(income: "100000")
    setup.book.scheduled = [
      ScheduledPayment(
        name: "Аренда", amountE4: B.rub("40000"), freq: .monthly, day: 20,
        nextDate: B.day(10, 20))
    ]
    let sheet = setup.sheet(income, today: B.day(10, 5))
    #expect(sheet.unallocatedE4 == B.rub("60000"))
    #expect(sheet.overspentE4(chosenE4: B.rub("90000")) == B.rub("30000"))
    #expect(sheet.overspentE4(chosenE4: B.rub("60000")) == nil)
    #expect(sheet.overspentE4(chosenE4: .zero) == nil)
  }

  /// «10 % in the cushion» written once is 10 %: the second visit offers the rule nothing, it
  /// does not take another 10 % of what is left (that would be 19 % after two visits).
  @Test func aRuleMetInFullOffersNothingOnASecondVisit() {
    var (setup, income) = setup(income: "100000")
    setup.book.rules = [AllocationRule(target: .goal(setup.trip.id), amount: .percent(10))]
    let first = setup.sheet(income, today: B.day(10, 5))
    #expect(first.lines.first?.suggestedE4 == B.rub("10000"))
    let written = Allocation.write(
      sheet: first, chosen: ["goal:\(setup.trip.id.uuidString)": B.rub("10000")],
      income: setup.book.entry(income), goals: setup.book.goals, ids: { UUID() })
    setup.book.entries += written.contributions
    setup.book.transfers += written.transfers
    let again = setup.sheet(income, today: B.day(10, 5))
    #expect(again.earlierE4 == B.rub("10000"))
    #expect(again.lines.first?.suggestedE4 == .zero)
  }

  @Test func aRuleMetInPartOffersTheRestOfItsOwnPercent() {
    var (setup, income) = setup(income: "100000")
    setup.book.rules = [AllocationRule(target: .goal(setup.trip.id), amount: .percent(30))]
    let first = setup.sheet(income, today: B.day(10, 5))
    let written = Allocation.write(
      sheet: first, chosen: ["goal:\(setup.trip.id.uuidString)": B.rub("20000")],
      income: setup.book.entry(income), goals: setup.book.goals, ids: { UUID() })
    setup.book.entries += written.contributions
    setup.book.transfers += written.transfers
    #expect(
      setup.sheet(income, today: B.day(10, 5)).lines.first?.suggestedE4 == B.rub("10000"))
  }

  @Test func aFixedSumWithoutARateIsMarkedNotZeroedInSilence() {
    var (setup, income) = setup(income: "1500", currency: .usd, rub: "135000")
    setup.book.rules = [
      AllocationRule(
        target: .account(setup.savings), amount: .fixed(B.rub("5000"), .rub), sort: 0)
    ]
    let sheet = setup.sheet(income, today: B.day(10, 5))
    let line = sheet.lines.first { $0.kind == .account(setup.savings) }
    #expect(line?.suggestedE4 == .zero)
    #expect(line?.note == .noRate)
  }
}
