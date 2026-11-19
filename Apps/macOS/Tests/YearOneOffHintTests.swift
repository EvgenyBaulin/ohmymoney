import AppCore
import XCTest

@testable import OhMyMoney

// Synthetic data only.

/// «Похоже на разовую — исключить из плана года?» all the way to the page «Год»: a big purchase
/// that is more than half of its category's year, with at least two purchases in the category,
/// is a card of the page; «Отметить разовой» takes it away and ⌘Z brings it back.
@MainActor
final class YearOneOffHintTests: DebtsScenarioCase {
  private func page() async throws -> YearPage {
    try await YearPage.load(
      try snapshot, analysis: AnalysisFacade(), span: .rolling, dismissed: [], monthEnd: nil,
      firstWeekday: 1)
  }

  func testABigPurchaseOfACategoryIsACardOfThePageAndMarkingMovesIt() async throws {
    let big = try spend(20_000, on: today.adding(days: -40), account: card)
    try spend(5_000, on: today.adding(days: -20), account: card)
    try await show()
    let first = try await page()
    let hint = try XCTUnwrap(first.oneOffHints.first)
    XCTAssertEqual(hint.transactionId, big.id)
    XCTAssertEqual(hint.categoryId, home.id)
    XCTAssertEqual(hint.amount, money(20_000))
    XCTAssertEqual(hint.categoryTotal, money(25_000))
    XCTAssertEqual(first.name(of: hint), "Home")

    let actions = YearActions(deps)
    XCTAssertTrue(actions.markOneOff(hint))
    try await show()
    let marked = try await page().oneOffHints
    XCTAssertTrue(marked.isEmpty)

    try await undo()
    let back = try await page().oneOffHints
    XCTAssertEqual(back.map(\.transactionId), [big.id])
  }

  func testAPurchaseAloneInItsCategoryIsNoCard() async throws {
    try spend(20_000, on: today.adding(days: -40), account: card)
    try await show()
    let hints = try await page().oneOffHints
    XCTAssertTrue(hints.isEmpty)
  }

  func testAPurchaseOfHalfOfTheCategoryOrLessIsNoCard() async throws {
    try spend(10_000, on: today.adding(days: -40), account: card)
    try spend(10_000, on: today.adding(days: -20), account: card)
    try await show()
    let hints = try await page().oneOffHints
    XCTAssertTrue(hints.isEmpty, "exactly half is not more than half")
  }
}
