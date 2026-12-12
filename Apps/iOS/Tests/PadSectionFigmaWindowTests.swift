import AppCore
import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

@MainActor
final class PadSectionFigmaWindowTests: XCTestCase {
  func testPlanningPadWindowMatchesHeaderAndColumnMeasurements() async throws {
    func points(_ font: AppFont) -> CGFloat? {
      switch font.base {
      case .style(let style, _): AppFontSize.regular.points(of: style)
      case .points(let size, _, _): size
      }
    }

    XCTAssertEqual(points(SectionType.title(.pad)), 22)
    XCTAssertEqual(points(PlanningHeader.titleFont(for: .pad)), 22)
    XCTAssertEqual(points(SectionType.title(.phone)), 34)
    XCTAssertEqual(points(SectionType.title(.mac)), 22)
    XCTAssertEqual(PlanningMetrics.padColumnGap, 20)
    let standardColumns = PlanningPageLayout.padStandardColumns(
      PlanningBlockText.shown(PlanningBlocks.standard, selfEmployed: false))
    XCTAssertEqual(
      standardColumns.count, 2)
    XCTAssertEqual(
      standardColumns,
      [[.expectedIncome, .limits], [.payments, .goals]]
    )
    let planningColumns = PlanningPageLayout.padColumnWidths(forContent: 1_052)
    XCTAssertEqual(planningColumns.0, 448.43316650390625, accuracy: 0.0001)
    XCTAssertEqual(planningColumns.1, 583.56683349609375, accuracy: 0.0001)
    let harness = try await PhoneHarness.make(
      language: .russian, now: ScreenSnapshots.fixedNow)
    let shown = PhoneScreenRegistry.open(
      .tab(.planning), in: harness, size: PadSize.landscape, idiom: .pad)
    harness.settleStable(shown.window)
    let title = harness.leaves(of: shown.window, in: shown.content)
      .first { $0.label == "Планирование" && !$0.isControl }
    harness.close(shown.window)
    await harness.tearDown()
    // The header shows the section's name on the iPad, not only in the sidebar.
    XCTAssertNotNil(title, "the Planning header is on the page")
  }

  func testPlanningPadFreeCardFollowsFigma5_76519() {
    XCTAssertEqual(PlanningMetrics.padFreeInset, 18)
    XCTAssertEqual(PlanningMetrics.padFreeGap, 5)
    XCTAssertEqual(PlanningMetrics.padFreeWordsSize, 12)
    XCTAssertEqual(PlanningMetrics.padFreeFigureSize, 34)
    XCTAssertEqual(PlanningMetrics.padFreeDeductionsSize, 11)
    XCTAssertEqual(PlanningMetrics.padFreeLabelOpacity, 0.8)
    XCTAssertEqual(PlanningMetrics.padFreeSpanOpacity, 0.85)
    XCTAssertEqual(PlanningMetrics.padFreeDeductionsOpacity, 0.75)
    XCTAssertEqual(PlanningMetrics.padLimitBarHeight, 8)
    XCTAssertEqual(PlanningMetrics.padLimitBarRadius, 4)
    XCTAssertEqual(PlanningMetrics.padLimitGap, 6)
  }

  func testPadCapitalAndDebtColumnsUseFrameWidths() {
    XCTAssertEqual(CapitalMetrics.padHeroHeight, 138)
    let capital = CapitalLayout.columnWidths(forContent: 1_052, idiom: .pad)
    XCTAssertEqual(capital.0, 448.43316650390625, accuracy: 0.0001)
    XCTAssertEqual(capital.1, 583.56683349609375, accuracy: 0.0001)

    let debts = DebtsMetrics.padColumns(in: 1_060)
    XCTAssertEqual(debts.groupCard, 343.1755676269531, accuracy: 0.0001)
    XCTAssertEqual(debts.ladder, 341.64886474609375, accuracy: 0.0001)
  }
}
