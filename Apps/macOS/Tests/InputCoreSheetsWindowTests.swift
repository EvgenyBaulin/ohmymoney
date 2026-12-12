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

  func testUnreadableAmountIsVisibleAndSaveStaysOffUntilItIsRepaired() throws {
    try host(AmountForm())
    let field = try XCTUnwrap(element(label: "Synthetic amount", role: .textField))
    let setter = NSSelectorFromString("setAccessibilityValue:")
    XCTAssertTrue(field.responds(to: setter))
    _ = field.perform(setter, with: "5000×" as NSString)
    pump()
    XCTAssertNotNil(element(label: environment.language("amount.unreadable")))
    let save = try XCTUnwrap(element(label: "Save synthetic amount", role: .button))
    XCTAssertEqual(WindowAccessibility.attribute(save, "accessibilityEnabled") as? Bool, false)
    _ = field.perform(setter, with: "5000×2" as NSString)
    pump()
    XCTAssertEqual(WindowAccessibility.attribute(save, "accessibilityEnabled") as? Bool, true)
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
