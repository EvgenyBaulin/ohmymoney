import AppKit
import XCTest

@testable import OhMyMoney

/// «О программе» shows the libraries and their terms, and no way to pay: an app in the App Store
/// may not send people to pay its developer outside the store (owner, 02.12, after App Review
/// asked about paid features).
@MainActor
final class AboutPanelTests: XCTestCase {
  func testThePanelLinksToNoPaymentPage() {
    for choice in [AppLanguage.Choice.russian, .english] {
      let language = AppLanguage()
      language.choice = choice
      let text = AboutPanel.panelText(language)
      var links: [Any] = []
      text.enumerateAttribute(.link, in: NSRange(location: 0, length: text.length)) {
        value, _, _ in
        if let value { links.append(value) }
      }
      XCTAssertTrue(links.isEmpty, "\(links)")
      XCTAssertFalse(text.string.contains("cloudtips"))
      XCTAssertFalse(text.string.contains(choice == .russian ? "Поддержать" : "Support the author"))
    }
  }

  /// The panel names the libraries with their version and the text of the terms, in both
  /// languages; the store build (no updater) has GRDB only.
  func testThePanelCarriesTheLicensesOfTheLibraries() {
    for choice in [AppLanguage.Choice.russian, .english] {
      let language = AppLanguage()
      language.choice = choice
      let text = AboutPanel.panelText(language).string
      XCTAssertTrue(text.contains(choice == .russian ? "Благодарности" : "Acknowledgements"))
      XCTAssertTrue(text.contains("GRDB.swift 7.11.1"), text)
      XCTAssertTrue(text.contains("Permission is hereby granted"))
      XCTAssertTrue(
        text.hasPrefix(choice == .russian ? "Благодарности" : "Acknowledgements"), "libraries first"
      )
    }
    XCTAssertEqual(Licenses.all.first?.name, "GRDB.swift")
    #if APPSTORE
      XCTAssertEqual(Licenses.all.count, 1)
    #else
      XCTAssertEqual(Licenses.all.map(\.name), ["GRDB.swift", "Sparkle"])
    #endif
  }

  /// The item of the application menu opens the panel the app gives the credits to, not the
  /// standard one without them.
  func testTheMenuHasOneAboutItem() throws {
    let menu = try XCTUnwrap(NSApp.mainMenu?.items.first?.submenu, "no application menu")
    let about = menu.items.filter {
      $0.title.hasPrefix("About") || $0.title.hasPrefix("О программе")
    }
    XCTAssertEqual(about.count, 1, "\(menu.items.map(\.title))")
  }
}
