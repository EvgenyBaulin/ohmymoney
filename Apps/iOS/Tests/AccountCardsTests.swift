import AppCore
import SwiftUI
import XCTest

@testable import OhMyMoney

/// Pin the Figma geometry because compact rows share one card background.
@MainActor
final class AccountCardsTests: XCTestCase {
  func testFigmaMetrics() {
    XCTAssertEqual(AccountCardsMetrics.cardGap, 14)
    XCTAssertEqual(AccountCardsMetrics.subtitleGap, 8)
    XCTAssertEqual(AccountCardsMetrics.captionSize, 12)
    XCTAssertEqual(AccountCardsMetrics.heroRadius, 26)
    XCTAssertEqual(AccountCardsMetrics.heroPadding, 18)
    XCTAssertEqual(AccountCardsMetrics.heroGap, 5)
    XCTAssertEqual(AccountCardsMetrics.heroSize, 32)
    XCTAssertEqual(AccountCardsMetrics.groupRadius, 22)
    XCTAssertEqual(AccountCardsMetrics.groupPadding, 14)
    XCTAssertEqual(AccountCardsMetrics.borderWidth, 1)
    XCTAssertEqual(AccountCardsMetrics.rowGap, 10)
    XCTAssertEqual(AccountCardsMetrics.groupSize, 14)
    XCTAssertEqual(AccountCardsMetrics.headerGap, 8)
    XCTAssertEqual(AccountCardsMetrics.tileSize, 34)
    XCTAssertEqual(AccountCardsMetrics.tileRadius, 10)
    XCTAssertEqual(AccountCardsMetrics.markSize, 12)
    XCTAssertEqual(AccountCardsMetrics.markRadius, 6)
    XCTAssertEqual(AccountCardsMetrics.nameSize, 13)
    XCTAssertEqual(AccountCardsMetrics.detailSize, 11)
    XCTAssertEqual(AccountCardsMetrics.detailGap, 1)
    XCTAssertEqual(AccountCardsMetrics.touchHeight, 44)
    XCTAssertEqual(AccountCardsMetrics.heroLabelOpacity, 0.8)
    XCTAssertEqual(AccountCardsMetrics.heroCaptionOpacity, 0.85)
    XCTAssertEqual(PhoneMetrics.screenMargin, 16)
  }

  func testGroupCardRetainsSnapshotAccountOrder() {
    let accounts = [PaymentMethod(name: "Zulu"), PaymentMethod(name: "Alpha")]
    let lines = accounts.map {
      AccountsSnapshot.AccountLine(account: $0, keys: [], totalRub: nil, unknown: 0)
    }
    let section = AccountsSnapshot.Section(
      group: nil, accounts: lines, totalRub: nil, inSummary: true)
    XCTAssertEqual(AccountCardsOrder.accounts(in: [section]).map(\.account.id), accounts.map(\.id))
  }
}
