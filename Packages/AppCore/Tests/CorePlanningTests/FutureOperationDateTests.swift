import CoreKit
import CorePlanning
import Testing

@Suite("Future operation dates")
struct FutureOperationDateTests {
  private let today = DateOnly(year: 2026, month: 11, day: 17)

  @Test(arguments: [-1, 0, 1, 60, 61, 365])
  func onlyDatesFurtherThanSixtyDaysAsk(_ days: Int) {
    let date = today.adding(days: days)
    #expect(OperationAhead.requiresDateConfirmation(on: date, today: today) == (days > 60))
    #expect(OperationAhead.daysAhead(on: date, today: today) == (days > 0 ? days : nil))
  }
}
