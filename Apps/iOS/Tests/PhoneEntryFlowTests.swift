import AppCore
import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

/// The way a new operation is written on the phone, in the real root: the «+», the line over the
/// keyboard, the ↓ panel and «Записать».
@MainActor
final class PhoneEntryFlowTests: PhoneRootTestCase {
  /// Writes are dated by the real clock: on the fixed day of the pictures today's operation would
  /// stand ahead of it and ask «Записать или запланировать?».
  override class var fixedNow: Date? { nil }

  var prompt: String { environment.language("entry.phone.placeholder", table: "Entry") }

  /// The field of the line: the one with the keyboard, else the lowest on screen (a tab not on
  /// show may keep a line of its own in the tree).
  func lineField() -> UITextField? {
    var found: [UITextField] = []
    func find(_ view: UIView) {
      guard !view.isHidden, view.alpha > 0.01 else { return }
      if let field = view as? UITextField,
        field.placeholder == prompt || field.attributedPlaceholder?.string == prompt
      {
        found.append(field)
      }
      view.subviews.forEach(find)
    }
    find(window)
    if let focused = found.first(where: \.isFirstResponder) { return focused }
    return found.filter { window.bounds.intersects($0.convert($0.bounds, to: window)) }
      .max { $0.convert($0.bounds, to: window).minY < $1.convert($1.bounds, to: window).minY }
  }

  func lineFieldCount() -> Int {
    var count = 0
    func find(_ view: UIView) {
      if let field = view as? UITextField,
        field.placeholder == prompt || field.attributedPlaceholder?.string == prompt
      {
        count += 1
      }
      view.subviews.forEach(find)
    }
    find(window)
    return count
  }

  func tapPlus() throws {
    let plus = try XCTUnwrap(
      harness.leaves(of: window).first { $0.label == plusTitle }, "the «+» on screen")
    XCTAssertTrue(plus.element.accessibilityActivate())
    harness.settle(window, passes: 30)
    harness.settleStable(window)
  }

  /// The line the «+» brings up stands whole on the screen, over nothing of the bar, and takes
  /// the keyboard; every control on it is a finger wide.
  func assertTheLineIsUpAndClear(_ page: String) throws {
    let leaves = harness.leaves(of: window)
    let send = try XCTUnwrap(
      leaves.first { $0.label == environment.language("entry.save", table: "Entry") },
      "\(page): the send arrow of the line")
    let field = try XCTUnwrap(lineField(), "\(page): the field of the line")
    let fieldFrame = field.convert(field.bounds, to: window)
    // The line asks for the keyboard as it appears and again a moment later.
    for _ in 0..<20 where !field.isFirstResponder { harness.settle(window, passes: 3) }
    func responder(_ view: UIView) -> UIView? {
      view.isFirstResponder ? view : view.subviews.lazy.compactMap(responder).first
    }
    XCTAssertTrue(
      field.isFirstResponder,
      "\(page): the line has the keyboard; key \(window.isKeyWindow), responder"
        + " \(String(describing: responder(window))), fields \(lineFieldCount())")
    let bar = barItems(leaves)
    for frame in [send.frame, fieldFrame] {
      XCTAssertLessThanOrEqual(
        frame.maxY, size.height - window.safeAreaInsets.bottom + 0.5,
        "\(page): the line reaches into the home indicator")
      for item in bar where item.frame.intersects(frame) {
        XCTFail("\(page): the bar item «\(item.label)» stands over the line")
      }
    }
    XCTAssertNil(leaves.first { $0.label == plusTitle }, "\(page): the «+» stays with the line up")
    XCTAssertTrue(bar.isEmpty, "\(page): the bar stays under the line: \(bar.map(\.label))")
    // Room for the prompt: the field is no sliver between the symbols.
    XCTAssertGreaterThanOrEqual(fieldFrame.width, 80, "\(page): the field is \(fieldFrame.width)")
    for leaf in leaves
    where leaf.isControl && leaf.frame.width >= 1 && leaf.frame.maxY > fieldFrame.minY - 20
      && leaf.frame.minY < fieldFrame.maxY + 20
      && !bar.contains(where: { $0.element === leaf.element })
    {
      XCTAssertGreaterThanOrEqual(
        min(leaf.frame.width, leaf.frame.height), 43.5,
        "\(page): «\(leaf.label)» is \(Int(leaf.frame.width)) × \(Int(leaf.frame.height))")
    }
  }

  /// «На iPhone плохо получается вводить новые операции»: from a tab with a «+» the line comes
  /// up whole, clear of the bar, with the keyboard. (Planning has no line, 0583.)
  private func assertThePlusBringsTheLineUp(on title: String) async throws {
    try await openTab(title)
    try tapPlus()
    try assertTheLineIsUpAndClear(title)
    harness.attachPicture(of: window, named: "line-\(title)", to: self)
  }

  func testThePlusBringsTheLineUpOnOverview() async throws {
    try await assertThePlusBringsTheLineUp(on: barTitles[0])
  }

  func testThePlusBringsTheLineUpOnOperations() async throws {
    try await assertThePlusBringsTheLineUp(on: barTitles[1])
  }

  func testThePlusBringsTheLineUpOnAccounts() async throws {
    try await assertThePlusBringsTheLineUp(on: barTitles[3])
  }

  /// Typed and sent, the line writes the operation, goes away with its keyboard and gives the
  /// «+» and the bar back.
  func testTheLineWritesWhatIsTypedAndGoesAway() async throws {
    try knowTheCoffee()
    let transactions = try XCTUnwrap(environment.transactions)
    let before = try transactions.count()
    try tapPlus()
    let field = try XCTUnwrap(lineField(), "the field of the line")
    XCTAssertTrue(field.isFirstResponder, "the line has the keyboard")
    field.insertText("кофе 250")
    harness.settleStable(window)
    harness.attachPicture(of: window, named: "line-typed", to: self)
    // The words get the room the symbols that start a line leave once something is typed.
    let typed = field.convert(field.bounds, to: window)
    XCTAssertGreaterThanOrEqual(typed.width, 150, "the field is \(typed.width) while typing")
    let send = try XCTUnwrap(
      harness.leaves(of: window).first {
        $0.label == environment.language("entry.save", table: "Entry")
      }, "the send arrow")
    XCTAssertFalse(send.traits.contains(.notEnabled), "the arrow is offered for «кофе 250»")
    XCTAssertTrue(send.element.accessibilityActivate())
    harness.settle(window, passes: 30)
    harness.settleStable(window)
    XCTAssertEqual(try transactions.count(), before + 1, "the line wrote the operation")
    XCTAssertNil(lineField(), "the line went away after the write")
    XCTAssertNotNil(
      harness.leaves(of: window).first { $0.label == plusTitle }, "the «+» is back")
    XCTAssertEqual(barItems(harness.leaves(of: window)).count, 5, "the bar is back")
    harness.attachPicture(of: window, named: "line-saved", to: self)
  }

  /// A coffee written before, in «Кофе»: the line takes the category of the same words from it.
  func knowTheCoffee() throws {
    let category = CoreKit.Category(kind: .expense, name: "Кофе", quality: .neutral)
    try XCTUnwrap(environment.references).save(category)
    var draft = TransactionDraft(amount: AmountE4(whole: 200), note: "кофе")
    draft.normalizeSinglePart()
    draft.parts[0].categoryId = category.id
    draft.occurredAt = environment.now().addingTimeInterval(-86_400)
    try XCTUnwrap(environment.transactions).save(try draft.materialize())
    environment.refreshVocabulary()
  }

  /// The keyboard, as the safe area it takes: 336 pt of a phone's screen, home indicator in.
  func raiseTheKeyboard() {
    controller.additionalSafeAreaInsets.bottom = 336 - window.safeAreaInsets.bottom
    harness.settle(window, passes: 20)
    harness.settleStable(window)
  }

  /// Over the keyboard the panel opened by «↓» stands whole between the line and the status bar:
  /// its kinds and its close button on screen, its «Записать» reached by scrolling it, and
  /// «Записать» writes what the line and the panel say.
  func testOverTheKeyboardThePanelFitsAndItsSaveWrites() async throws {
    try knowTheCoffee()
    let transactions = try XCTUnwrap(environment.transactions)
    let before = try transactions.count()
    try tapPlus()
    raiseTheKeyboard()
    let field = try XCTUnwrap(lineField(), "the field of the line")
    field.insertText("кофе 250")
    harness.settleStable(window)
    let chevron = try XCTUnwrap(
      harness.leaves(of: window).first {
        $0.label == environment.language("entry.details", table: "Entry")
      }, "the chevron of the panel")
    XCTAssertTrue(chevron.element.accessibilityActivate())
    harness.settle(window, passes: 30)
    harness.settleStable(window)
    harness.attachPicture(of: window, named: "panel-keyboard", to: self)
    let fieldFrame = field.convert(field.bounds, to: window)
    XCTAssertLessThanOrEqual(
      fieldFrame.maxY, size.height - 336 + 0.5, "the line stands above the keyboard")
    let close = try XCTUnwrap(
      harness.leaves(of: window).first { $0.label == environment.language("action.close") },
      "the close button of the panel")
    XCTAssertGreaterThanOrEqual(
      close.frame.minY, window.safeAreaInsets.top, "the panel's top is under the status bar")
    XCTAssertGreaterThanOrEqual(
      min(close.frame.width, close.frame.height), 43.5, "× is \(close.frame.size)")
    XCTAssertNil(
      harness.leaves(of: window).first { $0.label == "Esc" }, "a key a phone does not have")
    // The panel's own «Записать», at the foot of its fields: wider than the arrow of the line.
    let saveTitle = environment.language("entry.save", table: "Entry")
    var save = harness.leaves(of: window).first {
      $0.label == saveTitle && $0.frame.width > 50 && $0.frame.maxY < fieldFrame.minY
    }
    if save == nil {
      scrollEverythingToTheEnd()
      save = harness.leaves(of: window).first {
        $0.label == saveTitle && $0.frame.width > 50 && $0.frame.maxY < fieldFrame.minY
      }
    }
    let button = try XCTUnwrap(save, "«Записать» of the panel above the line")
    XCTAssertGreaterThanOrEqual(button.frame.minY, window.safeAreaInsets.top)
    XCTAssertTrue(button.element.accessibilityActivate())
    harness.settle(window, passes: 30)
    harness.settleStable(window)
    XCTAssertEqual(try transactions.count(), before + 1, "«Записать» of the panel wrote it")
  }

  /// «↓» opens the panel of the details over the line: its fields and «Записать» are on screen,
  /// above the line, clear of the top of the screen.
  func testTheDetailsPanelOpensWholeAboveTheLine() async throws {
    try tapPlus()
    // A phone's line offers its chevron once something is typed, as the design draws it.
    try XCTUnwrap(lineField(), "the field of the line").insertText("кофе 250")
    harness.settleStable(window)
    let details = try XCTUnwrap(
      harness.leaves(of: window).first {
        $0.label == environment.language("entry.details", table: "Entry")
      }, "the chevron of the panel")
    XCTAssertTrue(details.element.accessibilityActivate())
    harness.settle(window, passes: 30)
    harness.settleStable(window)
    harness.attachPicture(of: window, named: "panel", to: self)
    let leaves = harness.leaves(of: window)
    let field = try XCTUnwrap(lineField(), "the field of the line")
    let fieldFrame = field.convert(field.bounds, to: window)
    let amount = try XCTUnwrap(
      leaves.first { $0.label == environment.language("entry.amount", table: "Entry") },
      "the amount of the panel among \(leaves.map(\.label).suffix(40))")
    XCTAssertLessThan(amount.frame.maxY, fieldFrame.minY, "the panel stands above the line")
    XCTAssertGreaterThanOrEqual(
      amount.frame.minY, window.safeAreaInsets.top, "the panel's top is under the status bar")
    let bar = barItems(leaves)
    for item in bar where item.frame.intersects(fieldFrame) {
      XCTFail("the bar item «\(item.label)» stands over the line with the panel open")
    }
  }

  /// What the line asks for on a phone names no key a phone does not have: no Return, no arrows.
  func testTheQuestionsOfTheLineNameNoKeysOnAPhone() {
    for choice in [AppLanguage.Choice.russian, .english] {
      environment.language.choice = choice
      for gap in [EntryGap.category, .subcategory] {
        let text = EntryLineMessage.gap(gap).text(environment)
        XCTAssertFalse(text.contains("Return"), text)
        XCTAssertFalse(text.contains("↓"), text)
        XCTAssertTrue(
          text.contains(environment.language("entry.save", table: "Entry")),
          "names the button: \(text)")
      }
    }
  }
}
