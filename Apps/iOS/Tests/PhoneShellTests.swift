import AppCore
import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

@MainActor
final class PhoneShellTests: XCTestCase {
  func testOnlyTheActiveSectionExpandsItsLabel() {
    let colors = NavBarColors(
      theme: .fallback, colorScheme: .light, contrast: .standard)
    func size(active: Bool) -> CGSize {
      UIHostingController(
        rootView: NavBarButton(
          title: "Операции", symbol: "list.bullet", isActive: active, colors: colors, action: {}
        )
        .fixedSize()
      ).sizeThatFits(in: CGSize(width: 500, height: 500))
    }
    XCTAssertGreaterThan(size(active: true).width, size(active: false).width)
    XCTAssertGreaterThanOrEqual(size(active: false).height, 44)
  }

  func testEveryTabNamesItselfByDefaultAndTheSettingKeepsTheNameOnTheOpenOne() {
    XCTAssertEqual(PhoneTabLabels.activeOnlyKey, "phone.tabLabels.activeOnly")
    XCTAssertFalse(UserDefaults.standard.bool(forKey: PhoneTabLabels.activeOnlyKey))
    let colors = NavBarColors(theme: .fallback, colorScheme: .light, contrast: .standard)
    func size(active: Bool, labelsOnAll: Bool) -> CGSize {
      UIHostingController(
        rootView: NavBarButton(
          title: "Операции", symbol: "list.bullet", isActive: active, colors: colors,
          labelsOnAll: labelsOnAll, action: {}
        )
        .fixedSize()
      ).sizeThatFits(in: CGSize(width: 500, height: 500))
    }
    // With names everywhere an inactive tab is wider than its bare symbol and the open one does
    // not grow beside its name any more: the name sits under the symbol for both, and only its
    // semibold weight (Figma 628:52370) makes the open one a little wider.
    XCTAssertGreaterThan(
      size(active: false, labelsOnAll: true).width, size(active: false, labelsOnAll: false).width)
    XCTAssertEqual(
      size(active: true, labelsOnAll: true).width, size(active: false, labelsOnAll: true).width,
      accuracy: 3)
    XCTAssertGreaterThanOrEqual(size(active: false, labelsOnAll: true).height, 44)
  }

  func testTheTabLabelSettingIsNamedInBothLanguages() throws {
    for language in ["en", "ru"] {
      let path = try XCTUnwrap(Bundle.main.path(forResource: language, ofType: "lproj"))
      let bundle = try XCTUnwrap(Bundle(path: path))
      for key in ["appearance.tabLabels.activeOnly", "appearance.tabLabels.hint"] {
        XCTAssertNotEqual(
          bundle.localizedString(forKey: key, value: "MISSING", table: "Appearance"), "MISSING",
          "\(key) in \(language)")
      }
    }
  }

  func testFourSectionsAndMoreFitThePhoneAtBothSizes() {
    let router = PhoneRouter()
    for width in [CGFloat(320), 440] {
      let layout = NavLayout.make(width: Double(width), isPad: false)
      XCTAssertEqual(layout.visible.count, 4)
      XCTAssertEqual(layout.barCount, 5)
      for item in layout.visible + [.calendar] {
        router.open(nav: item)
        let bar = PhoneTabBar(
          layout: layout, router: router,
          title: { _ in "Операции" }, moreTitle: "Ещё")
        let size = UIHostingController(rootView: bar).sizeThatFits(
          in: CGSize(width: width, height: 200))
        XCTAssertLessThanOrEqual(size.width, width + 0.5)
        XCTAssertGreaterThanOrEqual(size.height, 44)
      }
    }
  }

  func testOneMarginKeepsPageBarAndPlusOffTheEdges() {
    XCTAssertEqual(PhoneMetrics.screenMargin, 16, "Figma 56:40592: 16 of 440")
    XCTAssertEqual(PhoneMetrics.headerTop, 12, "Figma 56:40592")
    XCTAssertEqual(PhoneMetrics.headerBottom, 8, "Figma 56:40592")
    XCTAssertEqual(PhoneMetrics.headerTitlePoints, 34, "Figma 56:40592")
    XCTAssertEqual(PhoneMetrics.headerActionPoints, 15, "Figma 56:40592")
    XCTAssertEqual(PhoneEntryButton.sideMargin, PhoneMetrics.screenMargin)
    XCTAssertEqual(OverviewView.sideMargin, PhoneMetrics.screenMargin)
    XCTAssertEqual(OperationsMetrics.phonePageSide, PhoneMetrics.screenMargin)
    XCTAssertEqual(OverviewPageMetrics.phone.side, PhoneMetrics.screenMargin)
    XCTAssertEqual(SectionMetrics.side(.phone), PhoneMetrics.screenMargin)
    XCTAssertEqual(SectionMetrics.side(.pad), 32)
    XCTAssertEqual(AnalyticsMetrics.phone.side, PhoneMetrics.screenMargin)
    XCTAssertEqual(ReportsMetrics.phone.side, PhoneMetrics.screenMargin)
    XCTAssertEqual(PhoneMetrics.barBottomMargin, 20, "Figma 54:3627: 936 of 956")
    XCTAssertEqual(PhoneMetrics.barSideMargin, 22)
    XCTAssertEqual(PhoneMetrics.barHeight, 66, "Figma 56:40604")
    XCTAssertEqual(PhoneMetrics.barRadius, 32, "Figma 54:3627")
    XCTAssertEqual(PhoneMetrics.barPaddingHorizontal, 7, "Figma 54:3627")
    XCTAssertEqual(PhoneMetrics.barPaddingVertical, 5, "Figma 54:3627")
    XCTAssertEqual(PhoneMetrics.barGap, 3, "Figma 54:3627")
    XCTAssertEqual(PhoneMetrics.tabHeight, 56, "Figma 54:3627")
    XCTAssertEqual(PhoneMetrics.tabRadius, 25, "Figma 54:3627")
    XCTAssertEqual(PhoneMetrics.tabIcon, 22, "Figma 54:3627")
    XCTAssertEqual(PhoneMetrics.tabIconGap, 2, "Figma 54:3627")
    XCTAssertEqual(PhoneMetrics.tabLabelPoints, 10, "Figma 628:52337")
    XCTAssertEqual(PhoneMetrics.plusDiameter, 56, "Figma 628:52359")
    XCTAssertEqual(PhoneMetrics.plusGap, 10, "Figma 628:52359")
    XCTAssertEqual(PhoneMetrics.plusShadowOpacity, 0.16, "Figma 628:52359")
    XCTAssertEqual(PhoneMetrics.plusShadowRadius, 8, "Figma 628:52359")
    XCTAssertEqual(PhoneMetrics.plusShadowY, 4, "Figma 628:52359")
    XCTAssertEqual(PhoneTabBar.fadeHeight, 114, "Figma 49:23019")
    // Scrolling content can be lifted clear of the round «+» that floats over its bottom.
    XCTAssertGreaterThanOrEqual(
      PhoneEntryButton.scrollClearance, PhoneEntryButton.diameter + PhoneEntryButton.gapAboveBar)
  }

  func testTheBarKeepsItsMarginAndItsTabsReadableAtBothBigPhones() {
    let router = PhoneRouter()
    let colors = NavBarColors(theme: .fallback, colorScheme: .light, contrast: .standard)
    for width in [CGFloat(402), 440] {
      let layout = NavLayout.make(width: Double(width), isPad: false)
      let bar = PhoneTabBar(
        layout: layout, router: router, title: { _ in "Операции" }, moreTitle: "Ещё")
      let size = UIHostingController(rootView: bar).sizeThatFits(
        in: CGSize(width: width, height: 200))
      XCTAssertLessThanOrEqual(size.width, width + 0.5)
      // The pill inside the margins: each of the five tabs gets an equal share of what is left.
      let slot = (
        width - 2 * PhoneMetrics.barSideMargin - 2 * PhoneTabBar.innerPadding
      ) / CGFloat(layout.barCount)
      let tab = UIHostingController(
        rootView: NavBarButton(
          title: "Операции", symbol: "list.bullet", isActive: true, colors: colors,
          labelsOnAll: true, action: {}
        ).fixedSize()
      ).sizeThatFits(in: CGSize(width: 500, height: 100))
      XCTAssertGreaterThanOrEqual(slot, 44, "width \(width)")
      XCTAssertLessThanOrEqual(tab.width, slot, "the label fits at \(width)")
    }
  }

  func testPlusStandsAboveTheBarAndSavingHidesTheEntry() {
    XCTAssertEqual(PhoneEntryButton.diameter, 56)
    XCTAssertGreaterThan(
      PhoneEntryButton.bottomPadding(placement: .bottom, barHeight: 70), 70)
    let gate = PhoneEntryGate()
    XCTAssertTrue(gate.showsPlus)
    XCTAssertFalse(gate.isShown)
    gate.send(.plusTapped)
    XCTAssertTrue(gate.isShown)
    XCTAssertFalse(gate.showsPlus)
    gate.send(.saved)
    XCTAssertFalse(gate.isShown)
    XCTAssertTrue(gate.showsPlus)
    XCTAssertFalse(gate.send(.tabChanged(.operations)))
    XCTAssertFalse(gate.isShown)
  }
}
