import AppCore
import AppDatabase
import AppKit
import SwiftUI
import XCTest

@testable import OhMyMoney

/// The ↓ panel and the inspector as the design draws their segments: «Оценка расхода» as three
/// segments with a mark and a name each, «Карта · Счёт» as two chips beside the account, «Цель»
/// and «Долг» after the kinds, and the amount of the inspector large above its fields.
@MainActor
final class EditorFigmaSegmentsTests: SectionFigmaHarness {
  override func setUp() async throws {
    try await super.setUp()
    try TestEnvironment.requireSwiftUIAccessibility()
  }

  func testTheSegmentsOfTheDesignKeepItsNumbers() {
    // Figma 6:86504, 6:89271, 6:86540.
    XCTAssertEqual(SegmentTrackMetrics.qualityPanel.inset, 2)
    XCTAssertEqual(SegmentTrackMetrics.qualityPanel.horizontal, 10)
    XCTAssertEqual(SegmentTrackMetrics.qualityPanel.vertical, 7)
    XCTAssertEqual(SegmentTrackMetrics.qualityPanel.text, 12)
    XCTAssertEqual(SegmentTrackMetrics.qualityInspector.inset, 3)
    XCTAssertEqual(SegmentTrackMetrics.qualityInspector.horizontal, 2)
    XCTAssertEqual(SegmentTrackMetrics.qualityInspector.vertical, 5)
    XCTAssertEqual(SegmentTrackMetrics.qualityInspector.text, 11)
    XCTAssertEqual(SegmentTrackMetrics.payWith.horizontal, 10)
    XCTAssertEqual(SegmentTrackMetrics.payWith.vertical, 7)
    XCTAssertEqual(SegmentTrackMetrics.markGap, 6)
    // Figma 6:89255: the inspector's amount is 34 semibold.
    XCTAssertEqual(
      EntryType.inspectorAmount, AppFont.system(size: 34, weight: .semibold).monospacedDigit())
  }

  private func panelWindow(_ model: EntryDraftModel) -> NSWindow {
    let window = NSWindow(
      contentRect: CGRect(x: 0, y: 0, width: 760, height: 1_800), styleMask: [.titled],
      backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    windows.append(window)
    window.contentView = NSHostingView(
      rootView: DetailsPanel(model: model, submit: {}, offersTransfer: true, showsSave: true)
        .padding(16).frame(width: 760, height: 1_800, alignment: .top).appDependencies(deps))
    window.makeKeyAndOrderFront(nil)
    settle(window, passes: 40)
    return window
  }

  private func frames(_ identifier: String, _ window: NSWindow) -> [CGRect] {
    var found: [AnyObject] = []
    guard let root = window.contentView else { return [] }
    Self.elements(in: root, into: &found) { $0.accessibilityIdentifier?() == identifier }
    return found.compactMap { $0.accessibilityFrame?() }.filter { $0.width > 0 }
  }

  private func newModel() throws -> EntryDraftModel {
    let references = try XCTUnwrap(environment.references)
    let card = PaymentMethod(name: "Debit card", kind: .card, currency: .rub, isDefault: true)
    try references.save(card)
    _ = try XCTUnwrap(environment.planning).apply(
      PlanningChange(
        upsert: PlanningRows(cards: [PaymentCard(accountId: card.id, name: "Debit")])))
    environment.refreshVocabulary()
    let model = EntryDraftModel(environment: environment)
    model.reload()
    model.draft.amount = AmountE4(whole: 250)
    model.draft.paymentMethodId = card.id
    return model
  }

  func testThePanelRatesInThreeSegmentsOfOneRow() throws {
    let window = panelWindow(try newModel())
    let good = try XCTUnwrap(frames("entry.quality.good", window).first)
    let neutral = try XCTUnwrap(frames("entry.quality.neutral", window).first)
    let bad = try XCTUnwrap(frames("entry.quality.bad", window).first)
    XCTAssertEqual(good.midY, neutral.midY, accuracy: 1)
    XCTAssertEqual(neutral.midY, bad.midY, accuracy: 1)
    XCTAssertEqual(good.width, neutral.width, accuracy: 1, "the segments share the track")
    XCTAssertEqual(neutral.width, bad.width, accuracy: 1)
    XCTAssertLessThan(good.maxX, neutral.minX + 1)
    window.contentView = nil
  }

  func testThePanelPairsCardAndAccountInOneRow() throws {
    let window = panelWindow(try newModel())
    let card = try XCTUnwrap(frames("entry.payWith.card", window).first)
    let account = try XCTUnwrap(frames("entry.payWith.account", window).first)
    let picker = try XCTUnwrap(frames("entry.account", window).first)
    XCTAssertEqual(card.midY, account.midY, accuracy: 1)
    XCTAssertEqual(card.midY, picker.midY, accuracy: 8, "the account stands beside the pair")
    XCTAssertLessThan(account.maxX, picker.minX + 1)
    window.contentView = nil
  }

  func testThePanelHasGoalAndDebtAfterTheKinds() throws {
    let window = panelWindow(try newModel())
    let refund = try XCTUnwrap(frames("entry.kind.reimbursement", window).first)
    let goal = try XCTUnwrap(frames("entry.kind.goal", window).first)
    let debt = try XCTUnwrap(frames("entry.kind.debt", window).first)
    XCTAssertEqual(goal.midY, refund.midY, accuracy: 1)
    XCTAssertGreaterThan(goal.minX, refund.maxX - 1)
    XCTAssertGreaterThan(debt.minX, goal.maxX - 1)
    window.contentView = nil
  }

  func testAGoalTabBringsTheGoalField() throws {
    let model = try newModel()
    let window = panelWindow(model)
    XCTAssertTrue(frames("entry.goal", window).isEmpty, "no goal field for a plain expense")
    let tab = try XCTUnwrap(frames("entry.kind.goal", window).first)
    XCTAssertGreaterThan(tab.width, 0)
    window.contentView = nil
  }
}
