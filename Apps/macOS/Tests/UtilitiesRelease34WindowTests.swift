import AppCore
import AppDatabase
import AppKit
import SwiftUI
import XCTest

@testable import OhMyMoney

@MainActor
final class UtilitiesRelease34WindowTests: CapitalStoreTestCase {
  private var windows: [NSWindow] = []

  override func setUp() async throws {
    try await super.setUp()
    try TestEnvironment.requireSwiftUIAccessibility()
  }

  override func tearDown() async throws {
    for window in windows {
      window.contentView = nil
      window.close()
    }
    windows = []
    try await super.tearDown()
  }

  private func publish(_ book: UtilityBook) {
    var dataset = Dataset()
    dataset.utilities = book
    compute.applyLight(
      DataSnapshot.build(
        dataset: dataset, calendar: environment.calendar, today: environment.today,
        context: SnapshotContext(), version: DataVersion(load: 0)))
  }

  private func show(_ view: some View) -> NSWindow {
    let window = NSWindow(
      contentRect: CGRect(x: 0, y: 0, width: 640, height: 760), styleMask: [.titled],
      backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = NSHostingView(
      rootView: view.appDependencies(
        AppDependencies(environment: environment, store: store, compute: compute)))
    windows.append(window)
    window.makeKeyAndOrderFront(nil)
    settle()
    return window
  }

  private func settle() {
    RunLoop.main.run(until: Date().addingTimeInterval(0.3))
  }

  private func elements(_ window: NSWindow) -> [NSObject] {
    ([window] + window.sheets + (window.childWindows ?? [])).flatMap {
      WindowAccessibility.elements(in: $0)
    }
  }

  private func button(_ title: String, in window: NSWindow) throws -> NSObject {
    try XCTUnwrap(
      elements(window).first {
        WindowAccessibility.attribute($0, "accessibilityRole") as? String
          == NSAccessibility.Role.button.rawValue && WindowAccessibility.text(of: $0) == title
      }, title)
  }

  private func press(_ title: String, in window: NSWindow) throws {
    WindowAccessibility.press(try button(title, in: window))
    settle()
  }

  private func type(_ text: String, label: String, in window: NSWindow) throws {
    let field = try XCTUnwrap(
      elements(window).first {
        WindowAccessibility.attribute($0, "accessibilityRole") as? String
          == NSAccessibility.Role.textField.rawValue
          // The field says the prompt it shows first: «0, Показание, м³».
          && (WindowAccessibility.attribute($0, "accessibilityLabel") as? String)?.hasSuffix(
            label) == true
      }, label)
    WindowAccessibility.click(field, in: window)
    settle()
    let editor = try XCTUnwrap(window.firstResponder as? NSTextView)
    editor.insertText(
      text, replacementRange: NSRange(location: 0, length: editor.string.utf16.count))
    _ = window.makeFirstResponder(nil)
    settle()
  }

  private func readings() throws -> [UtilityReading] {
    try UtilityRepository(stack: XCTUnwrap(environment.stack)).book().readings
  }

  private func readingForm() throws -> (NSWindow, UtilityMeter) {
    let meter = UtilityMeter(name: "Synthetic water", kind: .coldWater)
    let reading = UtilityReading(
      meterId: meter.id, day: environment.today.adding(days: -1),
      valueE4: AmountE4(whole: 1_000), recordedAt: environment.now())
    XCTAssertTrue(
      store.apply(
        PlanningChange(
          upsert: PlanningRows(utilityMeters: [meter], utilityReadings: [reading]),
          at: environment.now())))
    publish(UtilityBook(meters: [meter], readings: [reading]))
    let window = show(UtilityReadingForm(meter: meter))
    let label = environment.format(
      "utilities.reading.value", table: "Utilities",
      UtilitiesText.unit(meter.unit, environment))
    try type("100", label: label, in: window)
    try press(environment.language("action.save"), in: window)
    return (window, meter)
  }

  func testOverflowIsShownOnTheUtilitiesScreenInBothLanguages() {
    for choice in [AppLanguage.Choice.russian, .english] {
      environment.language.choice = choice
      let today = environment.today
      let meter = UtilityMeter(
        name: "Synthetic power", kind: .electricity,
        tariffE4: AmountE4(whole: 1_000))
      publish(
        UtilityBook(
          meters: [meter],
          readings: [
            UtilityReading(
              meterId: meter.id, day: today.adding(days: -1), valueE4: .zero,
              recordedAt: environment.now()),
            UtilityReading(
              meterId: meter.id, day: today, valueE4: .inputLimit,
              recordedAt: environment.now()),
          ]))
      let window = show(UtilitiesScreen())
      let words = UtilitiesText.t("utilities.cost.cannotCompute", environment)
      XCTAssertTrue(elements(window).contains { WindowAccessibility.text(of: $0).contains(words) })
    }
  }

  func testReplacementWritesRestartAndOneUndoRestoresTheReadings() throws {
    for choice in [AppLanguage.Choice.russian, .english] {
      environment.language.choice = choice
      let (window, meter) = try readingForm()
      let before = try readings()
      let question = UtilitiesText.t("utilities.reading.ask.title", environment)
      XCTAssertEqual(
        question,
        choice == .russian
          ? "Замена счётчика или опечатка?" : "Meter replacement or a typo?")
      XCTAssertTrue(
        elements(window).contains { WindowAccessibility.text(of: $0).contains(question) })
      try press(UtilitiesText.t("utilities.reading.ask.replaced", environment), in: window)
      let saved = try XCTUnwrap(try readings().last { $0.meterId == meter.id && $0.restart })
      XCTAssertEqual(saved.valueE4, AmountE4(whole: 100))
      XCTAssertEqual(
        UtilityUsage.months(of: meter, readings: try readings())[
          environment.today.monthKey]?.quantityE4, .zero)
      store.undo()
      XCTAssertEqual(try readings(), before)
    }
  }

  func testTypoOffersCorrectionAndCanStillBeSavedWithoutReplacement() throws {
    for choice in [AppLanguage.Choice.russian, .english] {
      environment.language.choice = choice
      let (window, meter) = try readingForm()
      let before = try readings()
      try press(UtilitiesText.t("utilities.reading.ask.fix", environment), in: window)
      XCTAssertEqual(try readings(), before)
      XCTAssertNotNil(try button(environment.language("action.save"), in: window))
      try press(environment.language("action.save"), in: window)
      try press(UtilitiesText.t("utilities.reading.ask.keep", environment), in: window)
      let saved = try readings().filter { $0.meterId == meter.id }
      XCTAssertEqual(saved.count, 2)
      XCTAssertEqual(saved.last?.valueE4, AmountE4(whole: 100))
      XCTAssertEqual(saved.last?.restart, false)
    }
  }

  func testATypoCanBeCorrectedBeforeSaving() throws {
    for choice in [AppLanguage.Choice.russian, .english] {
      environment.language.choice = choice
      let (window, meter) = try readingForm()
      try press(UtilitiesText.t("utilities.reading.ask.fix", environment), in: window)
      let label = environment.format(
        "utilities.reading.value", table: "Utilities",
        UtilitiesText.unit(meter.unit, environment))
      try type("1010", label: label, in: window)
      try press(environment.language("action.save"), in: window)
      let saved = try readings().filter { $0.meterId == meter.id }
      XCTAssertEqual(saved.last?.valueE4, AmountE4(whole: 1_010))
      XCTAssertEqual(saved.last?.restart, false)
      XCTAssertTrue(UtilityUsage.decreases(of: meter, readings: saved).isEmpty)
    }
  }

  func testPropertyTaxTemplateIsAvailableInTheNewPaymentFormInBothLanguages() throws {
    for choice in [AppLanguage.Choice.russian, .english] {
      environment.language.choice = choice
      publish(UtilityBook())
      let window = show(ScheduledPaymentForm(original: nil, start: nil))
      try press(environment.language("form.template.propertyTax", table: "Planning"), in: window)
      let name = environment.language("form.template.propertyTax.name", table: "Planning")
      XCTAssertTrue(
        elements(window).contains {
          WindowAccessibility.attribute($0, "accessibilityValue") as? String == name
        })
      let hint = environment.language("form.template.propertyTax.hint", table: "Planning")
      XCTAssertTrue(elements(window).contains { WindowAccessibility.text(of: $0).contains(hint) })
      XCTAssertTrue(try XCTUnwrap(environment.planning).book().scheduled.isEmpty)
    }
  }
}
