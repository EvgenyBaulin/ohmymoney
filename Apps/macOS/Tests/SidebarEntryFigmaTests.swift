import AppCore
import AppDatabase
import AppKit
import SwiftUI
import XCTest

@testable import OhMyMoney

/// The «Счета» block of the sidebar and the entry bar as the design draws them (Figma 5:35222,
/// 88:71025): a bank with its accounts and total, the accounts of no group under «БЕЗ ГРУППЫ»,
/// no «+» and no «Всего» row beside the name; the capsule at the numbers of the frame, with the
/// room under the page that keeps the last row from running behind it.
@MainActor
final class SidebarEntryFigmaTests: SectionFigmaHarness {

  private let blackId = UUID()
  private let savingsId = UUID()
  private let cashId = UUID()
  private let bank = AccountGroup(name: "Т-Банк")

  override func book(today: DateOnly) -> DataSnapshot {
    let black = PaymentMethod(
      id: blackId, name: "Black", currency: .rub, isDefault: true, groupId: bank.id)
    let savings = PaymentMethod(
      id: savingsId, name: "Накопительный", currency: .rub, groupId: bank.id)
    let cash = PaymentMethod(id: cashId, name: "Наличные", currency: .rub)
    let dataset = Dataset(paymentMethods: [black, savings, cash], accountGroups: [bank])
    return DataSnapshot.build(
      dataset: dataset, calendar: .system, today: today,
      context: SnapshotContext(rubPerUnit: [:], localeIdentifier: "ru"),
      version: DataVersion(load: 0))
  }

  /// A bank with two accounts is one section with its group; an account of no group is a
  /// section of its own without one — the block the sidebar names «БЕЗ ГРУППЫ».
  func testABankHoldsItsAccountsAndTheLooseOnesStandApart() throws {
    let accounts = try XCTUnwrap(compute.snapshot?.planning.accounts)
      .ordered(locale: Locale(identifier: "ru"))
    let grouped = accounts.sections.filter { $0.group != nil }
    let loose = accounts.sections.filter { $0.group == nil }
    XCTAssertEqual(grouped.count, 1, "one bank")
    XCTAssertEqual(grouped.first?.group?.name, "Т-Банк")
    XCTAssertEqual(
      Set(grouped.first?.accounts.map(\.account.name) ?? []), ["Black", "Накопительный"],
      "the bank's two accounts stand under it")
    XCTAssertEqual(loose.count, 1, "the accounts of no group are one block")
    XCTAssertEqual(loose.first?.accounts.map(\.account.name), ["Наличные"])
    XCTAssertNotEqual(grouped.first?.sidebarId, loose.first?.sidebarId)
  }

  /// «СЧЕТА» stands alone: no «+» beside it and no «Всего» row under it; the header itself is
  /// what opens all the accounts (0312), and its menu holds what the «+» held.
  func testTheHeaderHasNoPlusAndNoTotalRow() throws {
    TestEnvironment.enableAccessibilityTree()
    let window = mainWindow(.overview, width: 1440)
    settle(window, passes: 40)
    var outlines: [NSOutlineView] = []
    Self.allSubviews(of: try XCTUnwrap(window.contentView), into: &outlines)
    let sidebar = try XCTUnwrap(outlines.first { $0.convert($0.bounds, to: nil).minX < 1 })
    var ids: Set<String> = []
    func walk(_ element: Any, depth: Int) {
      guard depth < 16, let object = element as? NSObject else { return }
      if let id = WindowAccessibility.attribute(object, "accessibilityIdentifier") as? String,
        !id.isEmpty
      {
        ids.insert(id)
      }
      for child in WindowAccessibility.attribute(object, "accessibilityChildren") as? [Any] ?? [] {
        walk(child, depth: depth + 1)
      }
    }
    let deadline = Date().addingTimeInterval(10)
    repeat {
      for row in 0..<sidebar.numberOfRows {
        if let cell = sidebar.view(atColumn: 0, row: row, makeIfNecessary: true) {
          walk(cell, depth: 0)
        }
      }
      if ids.contains("sidebar.accounts.header") { break }
      settle(window, passes: 10)
    } while Date() < deadline
    XCTAssertTrue(ids.contains("sidebar.accounts.header"), "«СЧЕТА» is in the sidebar")
    XCTAssertFalse(ids.contains("sidebar.accounts.add"), "the design draws no «+»")
    XCTAssertFalse(ids.contains("sidebar.accounts.total"), "the design draws no «Всего» row")
  }

  /// The capsule is the frame's 520 × 50, and the page keeps room under it, so the last row of
  /// a scrolling page stands above the capsule and none is hidden behind it.
  func testTheBarKeepsTheLastRowClearOfIt() throws {
    try TestEnvironment.requireScreen(width: 1_440)
    TestEnvironment.enableAccessibilityTree()
    let window = mainWindow(.overview, width: 1440, height: 560)
    settle(window, passes: 40)
    let capsule = try frame(of: "entry.line.capsule", in: window)
    XCTAssertEqual(capsule.width, 520, accuracy: 1, "Figma 88:71025")
    XCTAssertEqual(capsule.height, 50, accuracy: 1, "Figma 88:71025")

    var scrolls: [NSScrollView] = []
    Self.allSubviews(of: try XCTUnwrap(window.contentView?.superview), into: &scrolls)
    let page = try XCTUnwrap(
      scrolls.first { scroll in
        var tables: [NSTableView] = []
        Self.allSubviews(of: scroll, into: &tables)
        return tables.isEmpty && scroll.frame.height > 300
      }, "no page")
    XCTAssertGreaterThanOrEqual(
      page.contentInsets.bottom, capsule.height,
      "the page keeps less room than the capsule takes: its last row would sit behind it")
  }

  /// At rest the capsule folds the attachment, the question mode and the ↓ panel away; they stay
  /// one action of the line away for VoiceOver (and in the key loop for Tab).
  func testTheLineOffersTheFoldedButtonsAsAccessibilityActions() throws {
    TestEnvironment.enableAccessibilityTree()
    let window = mainWindow(.overview, width: 1440)
    settle(window, passes: 40)
    _ = try frame(of: "entry.line.capsule", in: window)
    let capsule = try XCTUnwrap(find("entry.line.capsule", in: window))
    let names =
      (WindowAccessibility.attribute(
        capsule as! NSObject, "accessibilityCustomActions") as? [NSAccessibilityCustomAction] ?? [])
      .map(\.name)
    for key in [
      ("questions.mode.label", "Questions"), ("entry.details", "Entry"),
      ("import.attachment.add", "Import"),
    ] {
      let name = environment.language(key.0, table: key.1)
      XCTAssertTrue(names.contains(name), "the line offers no action «\(name)»: \(names)")
    }
  }
}
