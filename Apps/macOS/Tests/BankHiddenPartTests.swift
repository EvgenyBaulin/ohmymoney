import AppCore
import XCTest

@testable import OhMyMoney

/// The tax on interest and the card count hold every account, hidden ones too (the tax would be
/// wrong otherwise); while the hidden accounts are covered the cards say «часть скрыта», as the
/// other totals do (0541), and never say how much.
@MainActor
final class BankHiddenPartTests: XCTestCase {
  private let today = DateOnly(year: 2026, month: 11, day: 1)

  private func snapshot(
    hiddenEarns: Bool, hiddenCard: Bool, covered: Bool
  ) -> DataSnapshot {
    let open = PaymentMethod(name: "Open", isDefault: true)
    var secret = PaymentMethod(name: "Vault")
    secret.hidden = true
    if hiddenEarns { secret.interest = DepositTerms(rate: 15, period: .monthly) }
    var dataset = Dataset()
    dataset.paymentMethods = [open, secret]
    dataset.cards = [PaymentCard(accountId: open.id, name: "Own")]
    if hiddenCard { dataset.cards.append(PaymentCard(accountId: secret.id, name: "Vault card")) }
    let whole = DataSnapshot.build(
      dataset: dataset, calendar: .system, today: today, context: SnapshotContext(),
      version: DataVersion(load: 0))
    return covered
      ? whole.presented(hiding: HiddenAccounts(accounts: dataset.paymentMethods)) : whole
  }

  func testTheInterestTaxSaysPartHiddenOnlyWhenACoveredAccountEarns() {
    XCTAssertTrue(
      BankHiddenPart.interest(snapshot(hiddenEarns: true, hiddenCard: false, covered: true)))
    XCTAssertFalse(
      BankHiddenPart.interest(snapshot(hiddenEarns: false, hiddenCard: false, covered: true)))
    XCTAssertFalse(
      BankHiddenPart.interest(snapshot(hiddenEarns: true, hiddenCard: false, covered: false)),
      "revealed: nothing is hidden")
  }

  func testTheCardCountSaysPartHiddenOnlyWhenACoveredAccountHoldsACard() {
    XCTAssertTrue(
      BankHiddenPart.cards(snapshot(hiddenEarns: false, hiddenCard: true, covered: true)))
    XCTAssertFalse(
      BankHiddenPart.cards(snapshot(hiddenEarns: false, hiddenCard: false, covered: true)))
    XCTAssertFalse(
      BankHiddenPart.cards(snapshot(hiddenEarns: false, hiddenCard: true, covered: false)))
  }

  func testTheCountStillHoldsTheHiddenCard() {
    let shown = snapshot(hiddenEarns: false, hiddenCard: true, covered: true)
    XCTAssertEqual(CardCount.ownCards(dataset: shown.ledger.dataset).count, 2)
  }
}
