import SwiftUI
import XCTest

@testable import OhMyMoney

/// The numbers of the settings sections the design draws (Figma «Настройки · Оформление»
/// 6:168900, «Настройки · Приватность» 6:94917).
@MainActor
final class SettingsSectionsFigmaTests: XCTestCase {
  func testAppearanceMeasuresFollowTheDesign() {
    typealias M = SettingsControlMetrics
    XCTAssertEqual(M.trackPadding, 2)
    XCTAssertEqual(M.trackRadius, 17)
    XCTAssertEqual(M.choiceRadius, 15)
    XCTAssertEqual(M.choiceHorizontal, 14)
    XCTAssertEqual(M.choiceVertical, 6)
    XCTAssertEqual(M.blockGap, 18)
    XCTAssertEqual(M.labelGap, 8)
    XCTAssertEqual(M.themeTile, CGSize(width: 104, height: 58))
    XCTAssertEqual(M.themeTileRadius, 10)
    XCTAssertEqual(M.themeGap, 10)
    XCTAssertEqual(M.accentCircle, 26)
    XCTAssertEqual(M.accentFollowsPadding, CGSize(width: 12, height: 6))
    XCTAssertEqual(M.fontAndCurrencyGap, 40)
    #if os(macOS)
      XCTAssertEqual(AccentSwatches.diameter + 6, 26)
    #endif
  }

  #if os(macOS)
    func testAppearanceInitiallyExposesSixThemeButtonsAndTheFullCatalogAction() throws {
      // The buttons are found in the accessibility tree, which SwiftUI builds only for an
      // assistive client: the test asks for it itself rather than count on a test before it.
      try TestEnvironment.requireSwiftUIAccessibility()
      let environment = AppEnvironment()
      let deps = AppDependencies.forTests(environment)
      let view = MacThemeTiles(
        chosen: .theme01, scheme: .light,
        name: { environment.language($0.nameKey, table: "Themes") },
        chosenLabel: "Chosen", open: { _ in }
      )
      .appDependencies(deps)
      let host = NSHostingView(rootView: view)
      let window = NSWindow(
        contentRect: NSRect(x: 0, y: 0, width: 704, height: 200),
        styleMask: [.titled], backing: .buffered, defer: false)
      window.isReleasedWhenClosed = false
      defer { window.close() }
      window.contentView = host
      window.orderFront(nil)
      host.layoutSubtreeIfNeeded()
      RunLoop.main.run(until: Date().addingTimeInterval(0.1))
      var buttons: [String] = []
      func walk(_ item: Any, depth: Int) {
        guard depth < 40, let object = item as? NSObject else { return }
        func attribute(_ name: String) -> Any? {
          let selector = NSSelectorFromString(name)
          guard object.responds(to: selector) else { return nil }
          return object.perform(selector)?.takeUnretainedValue()
        }
        if attribute("accessibilityRole") as? String == "AXButton",
          let label = attribute("accessibilityLabel") as? String
        {
          buttons.append(label)
        }
        for child in attribute("accessibilityChildren") as? [Any] ?? [] {
          walk(child, depth: depth + 1)
        }
      }
      walk(host, depth: 0)
      let expected = MacThemeTiles.featuredThemes.map {
        environment.language($0.id.nameKey, table: "Themes")
      }
      XCTAssertEqual(expected.count, 6)
      for label in expected { XCTAssertTrue(buttons.contains(label), label) }
      XCTAssertTrue(
        buttons.contains(environment.language("appearance.themes.all", table: "Appearance")))
      XCTAssertEqual(buttons.filter { expected.contains($0) }.count, 6)
      XCTAssertEqual(ThemeCatalog.all.count, 30)
    }
  #endif

  func testTheOrderOfTheSchemeIsLightDarkAuto() {
    XCTAssertEqual(AppearanceSettingsView.schemeOrder, [.light, .dark, .system])
  }

  #if os(macOS)
    func testCardMeasuresFollowTheDesign() {
      typealias M = SettingsCardMetrics
      XCTAssertEqual(M.radius, 12)
      XCTAssertEqual(M.rowHorizontal, 16)
      XCTAssertEqual(M.rowVertical, 14)
      XCTAssertEqual(M.rowGap, 12)
      XCTAssertEqual(M.iconSlot, 24)
      XCTAssertEqual(M.textGap, 2)
    }

    /// A row of a card with a title and a hint is the slot's height or the two lines' plus the
    /// 14 above and below — the card never squeezes it.
    func testACardRowHasItsPadding() {
      let row = SettingsCardRow(symbol: "lock", title: "Title", hint: "Hint") { Color.clear }
        .frame(width: 600)
      // dependencies: none — a bare control sized alone reads nothing from the app.
      let host = NSHostingView(rootView: row)
      let size = host.fittingSize
      XCTAssertGreaterThanOrEqual(size.height, 24 + 2 * 14)
      XCTAssertLessThan(size.height, 100)
    }

    func testTheSegmentedTrackIsAsTallAsItsChoicesAndTwoPoints() {
      var value = 0
      let control = SettingsSegmented(
        selection: Binding(get: { value }, set: { value = $0 }), choices: [0, 1, 2],
        title: { "Choice \($0)" }, identifier: "t")
      // dependencies: none — a bare control sized alone reads nothing from the app.
      let size = NSHostingView(rootView: control).fittingSize
      XCTAssertGreaterThanOrEqual(size.height, 2 * 2 + 2 * 6 + 12)
      XCTAssertLessThan(size.height, 2 * 2 + 2 * 6 + 24)
      XCTAssertGreaterThan(size.width, 3 * 28)
    }
  #endif
}
