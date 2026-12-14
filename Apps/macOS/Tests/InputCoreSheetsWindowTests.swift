import AppCore
import AppKit
import SwiftUI
import XCTest

@testable import OhMyMoney

@MainActor
final class InputCoreSheetsWindowTests: DebtsScenarioCase {
  private var window: NSWindow?

  override func tearDown() async throws {
    window?.contentView = nil
    window?.close()
    window = nil
    try await super.tearDown()
  }

  private func host<V: View>(_ view: V) throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let window = NSWindow(
      contentRect: CGRect(x: 0, y: 0, width: 440, height: 420), styleMask: [.titled],
      backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = NSHostingView(rootView: view.appDependencies(deps))
    self.window = window
    window.makeKeyAndOrderFront(nil)
    pump()
  }

  private func pump() {
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
  }

  private func element(label: String, role: NSAccessibility.Role? = nil) -> NSObject? {
    guard let window else { return nil }
    let deadline = Date().addingTimeInterval(3)
    repeat {
      if let found = WindowAccessibility.elements(in: window).first(where: { candidate in
        let matchesRole =
          role.map { wanted in
            WindowAccessibility.attribute(candidate, "accessibilityRole") as? String
              == wanted.rawValue
          } ?? true
        return matchesRole && WindowAccessibility.text(of: candidate) == label
      }) {
        return found
      }
      pump()
    } while Date() < deadline
    return nil
  }

  private struct AmountForm: View {
    @State private var amount = AmountE4(whole: 5000)

    var body: some View {
      VStack {
        AmountField(amount: $amount).accessibilityLabel("Synthetic amount")
        Button("Save synthetic amount") {}
          .disablesOnUnreadableAmount()
      }
      .sheetFrame(width: 440, height: 420)
    }
  }

  /// Types into the field as the keyboard does, through the window's field editor: an
  /// accessibility value set on the cell does not reach the text SwiftUI keeps.
  private func type(_ text: String, into field: NSObject) throws {
    let window = try XCTUnwrap(window)
    WindowAccessibility.click(field, in: window)
    pump()
    let editor = try XCTUnwrap(window.firstResponder as? NSTextView, "the field editor")
    editor.insertText(
      text, replacementRange: NSRange(location: 0, length: editor.string.utf16.count))
    pump()
  }

  /// Whether the button is on. The getter of the attribute is `isAccessibilityEnabled`, so the
  /// value is asked by key and not through `WindowAccessibility.attribute`.
  private func isEnabled(_ button: NSObject) -> Bool? {
    button.value(forKey: "accessibilityEnabled") as? Bool
  }

  /// The field's own label follows the prompt it shows («0, Synthetic amount»).
  private func amountField(_ label: String) -> NSObject? {
    guard let window else { return nil }
    return WindowAccessibility.elements(in: window).first {
      WindowAccessibility.attribute($0, "accessibilityRole") as? String
        == NSAccessibility.Role.textField.rawValue
        && WindowAccessibility.text(of: $0).hasSuffix(label)
    }
  }

  func testUnreadableAmountIsVisibleAndSaveStaysOffUntilItIsRepaired() throws {
    try host(AmountForm())
    let field = try XCTUnwrap(amountField("Synthetic amount"))
    let save = try XCTUnwrap(element(label: "Save synthetic amount", role: .button))
    XCTAssertEqual(isEnabled(save), true)
    try type("5000×", into: field)
    // The caption under the field carries the label given to the field too, so it is found by
    // what it says.
    let words = environment.language("amount.unreadable")
    XCTAssertTrue(
      WindowAccessibility.elements(in: try XCTUnwrap(window)).contains {
        WindowAccessibility.attribute($0, "accessibilityValue") as? String == words
      }, "the field says it does not read")
    XCTAssertEqual(isEnabled(save), false)
    try type("5000×2", into: field)
    XCTAssertEqual(isEnabled(save), true)
  }

  func testSplitSheetNamesTheOtherPayerAndKeepsTheCategorySplitReachable() throws {
    let payer = Person(name: "Alex")
    let guest = Person(name: "Sam")
    let model = EntryDraftModel(references: nil, transactions: nil, calendar: calendar)
    model.people = [payer, guest]
    model.setTotal(money(6000))
    model.chooseBillPayer(payer.id, participants: [guest.id])
    try host(EntrySplitSheet(model: model))
    let table = "SplitEditor"
    XCTAssertNotNil(
      element(label: environment.language("entry.split.sharing.paidByOther", table: table)))
    XCTAssertNotNil(element(label: environment.language("entry.split.sharing.payer", table: table)))
    XCTAssertNotNil(
      element(
        label: environment.language("entry.split.sharing.byCategory", table: table), role: .button))
    let apply = try XCTUnwrap(
      element(
        label: environment.language("entry.split.sharing.apply", table: table), role: .button))
    WindowAccessibility.press(apply)
    pump()
    XCTAssertEqual(model.billPayerId, payer.id)
    XCTAssertEqual(model.otherPaidRecording?.draft.amount, money(2000))
  }

  private struct ChargeForm: View {
    @State var charge: FormCharge

    var body: some View {
      ChargeRow(charge: $charge).sheetFrame(width: 440, height: 420)
    }
  }

  func testAnApproximateChargeIsLabelledOnTheSheetInBothLanguages() throws {
    var charge = FormCharge()
    charge.refresh(FormAccounts.Charge(currency: .rub, amount: money(1800), provisional: true))
    for language in [AppLanguage.Choice.russian, .english] {
      environment.language.choice = language
      try host(ChargeForm(charge: charge))
      XCTAssertNotNil(
        element(label: environment.language("entry.rate.approximate", table: "Entry")))
      window?.contentView = nil
      window?.close()
    }
  }
}
