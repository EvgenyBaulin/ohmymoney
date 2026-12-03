import CoreAnalytics
import CoreKit
import Foundation
import Testing

@testable import CorePlanning

private func planningDataID(_ value: Int) -> UUID {
  UUID(uuidString: String(format: "00000000-0000-0000-0000-%012d", value))!
}

private func planningDataDay(_ iso: String) -> DateOnly { DateOnly(iso: iso)! }

@Suite("Planning extras keep their values and owner order")
struct PlanningExtrasCoverageTests {
  @Test func missingExtrasAreEmptyAndYearPlanRoundTripsThroughDataset() {
    var dataset = Dataset()
    #expect(dataset.subscriptions == .empty)
    #expect(dataset.yearPlan == .empty)

    let event = planningDataID(1)
    let otherEvent = planningDataID(2)
    let earlyId = planningDataID(3)
    let tieFirstId = planningDataID(4)
    let tieSecondId = planningDataID(5)
    let plan = YearPlanData(
      monthExceptions: [
        LimitMonthException(
          budgetId: planningDataID(9), month: MonthKey(year: 2026, month: 12),
          amountE4: AmountE4(whole: 500))
      ],
      eventItems: [
        EventBudgetItem(
          id: tieSecondId, eventId: event, title: "Later id", plannedE4: AmountE4(whole: 2),
          sort: 1),
        EventBudgetItem(
          id: earlyId, eventId: event, title: "First sort", plannedE4: AmountE4(whole: 3),
          sort: 0),
        EventBudgetItem(
          id: tieFirstId, eventId: event, title: "First id", plannedE4: AmountE4(whole: 4),
          sort: 1),
        EventBudgetItem(
          eventId: otherEvent, title: "Other event", plannedE4: AmountE4(whole: 10)),
      ],
      eventTemplates: [
        EventTemplate(
          id: "owner-template", name: "Moving", isBuiltIn: false, totalE4: AmountE4(whole: 9),
          lines: [EventTemplateLine(title: "Boxes", shareBp: 10_000)])
      ],
      buffer: MonthBufferSettings(
        amount: AmountE4(whole: 100), incomeAtSet: AmountE4(whole: 1_000)),
      bufferMarks: [planningDataID(20)])

    dataset.yearPlan = plan
    dataset.subscriptions = .empty

    #expect(dataset.yearPlan == plan)
    #expect(dataset.yearPlan.items(of: event).map(\.id) == [earlyId, tieFirstId, tieSecondId])
    #expect(dataset.yearPlan.items(of: otherEvent).map(\.title) == ["Other event"])
    #expect(dataset.yearPlan.items(of: planningDataID(99)).isEmpty)
    #expect(dataset.yearPlan.buffer.amount == AmountE4(whole: 100))
    #expect(dataset.yearPlan.bufferMarks == [planningDataID(20)])
  }
}

@Suite("Habit data derives its stored keys and marked days")
struct HabitDataCoverageTests {
  @Test func emptyDataAndDuplicateMarksCollapseOnlyInTheDerivedSets() {
    let day = planningDataDay("2026-11-30")
    let writtenAt = Date(timeIntervalSince1970: 1_800_000_000)
    let badge = HabitBadge(
      kind: .entry7, period: "2026-11-01", earnedOn: day, earnedAt: writtenAt)
    let unknown = HabitBadge(
      kindText: "future_badge", period: "2026-11", earnedOn: day, earnedAt: writtenAt)
    var dataset = Dataset()

    #expect(dataset.habits == .empty)
    #expect(HabitData().markedDays.isEmpty)
    #expect(HabitData().badgeKeys.isEmpty)

    let data = HabitData(
      badges: [badge, unknown, badge],
      noSpendDays: [
        NoSpendDay(day: day, markedAt: writtenAt),
        NoSpendDay(day: day, markedAt: writtenAt),
      ],
      settings: HabitSettings(missedDaysAfter: 6))
    dataset.habits = data

    #expect(dataset.habits == data)
    #expect(dataset.habits.markedDays == [day])
    #expect(dataset.habits.badgeKeys == ["entry7:2026-11-01", "future_badge:2026-11"])
    #expect(dataset.habits.settings.missedDaysAfter == 6)
  }
}
