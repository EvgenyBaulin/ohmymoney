import AppCore
import XCTest

@testable import OhMyMoney

// Synthetic data only.

/// «Сумма «около N»» in the form of a bill (3.4, п. 4.4): a utility bill of about 4 000 ₽ gets a
/// band — ±N % of its amount, or worked out from the history of charges —, kept in the payment's
/// terms as a subscription's is; a charge outside the band is a line of «Стоит посмотреть»
/// (`FloatingAmount.notices`, covered in `SubscriptionsTests`). Here: what the form writes, and
/// that it writes nothing it does not have to.
final class FloatingBillChoiceTests: XCTestCase {
  private let utilities = ScheduledPayment(
    name: "Synthetic utilities", kind: .bill, amountE4: AmountE4(whole: 4_000), day: 25,
    nextDate: DateOnly(year: 2026, month: 12, day: 25))

  func testANewBillTurnedFloatingGetsItsTermsWithTheOwnersTolerance() throws {
    var choice = FloatingChoice(nil)
    XCTAssertFalse(choice.isOn)
    XCTAssertNil(choice.terms(for: utilities, stored: nil), "off and nothing stored: no write")
    choice.isOn = true
    choice.fromHistory = false
    choice.percent = 10
    let terms = try XCTUnwrap(choice.terms(for: utilities, stored: nil))
    XCTAssertEqual(terms.paymentId, utilities.id)
    XCTAssertTrue(terms.floating)
    XCTAssertEqual(terms.tolerancePercent, 10)
    // The band of «около 4 000 ₽ ±10 %» is 3 600–4 400.
    let band = FloatingAmount.band(payment: utilities, terms: terms, history: [])
    XCTAssertEqual(band.low, AmountE4(whole: 3_600))
    XCTAssertEqual(band.high, AmountE4(whole: 4_400))
    XCTAssertEqual(band.position(of: AmountE4(whole: 5_900)), .above)
  }

  func testTheToleranceFromTheHistoryIsNone() throws {
    var choice = FloatingChoice(nil)
    choice.isOn = true
    let terms = try XCTUnwrap(choice.terms(for: utilities, stored: nil))
    XCTAssertNil(terms.tolerancePercent)
    XCTAssertEqual(
      FloatingAmount.band(payment: utilities, terms: terms, history: []).tolerancePercent,
      FloatingAmount.defaultTolerancePercent)
  }

  func testStoredTermsOpenAsTheyAreAndUnchangedWriteNothing() {
    let stored = SubscriptionTerms(
      paymentId: utilities.id, floating: true, tolerancePercent: 12, needed: true)
    let choice = FloatingChoice(stored)
    XCTAssertTrue(choice.isOn)
    XCTAssertFalse(choice.fromHistory)
    XCTAssertEqual(choice.percent, 12)
    XCTAssertNil(choice.terms(for: utilities, stored: stored))
  }

  func testTurningItOffKeepsEveryOtherField() throws {
    let stored = SubscriptionTerms(
      paymentId: utilities.id, floating: true, tolerancePercent: 12, needed: true)
    var choice = FloatingChoice(stored)
    choice.isOn = false
    let terms = try XCTUnwrap(choice.terms(for: utilities, stored: stored))
    XCTAssertFalse(terms.floating)
    XCTAssertNil(terms.tolerancePercent)
    XCTAssertTrue(terms.needed, "the other terms stay")
  }

  func testASubscriptionIsLeftToItsOwnSheet() {
    var subscription = utilities
    subscription.kind = .subscription
    var choice = FloatingChoice(nil)
    choice.isOn = true
    XCTAssertNil(choice.terms(for: subscription, stored: nil))
  }
}
