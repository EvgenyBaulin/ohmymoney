import SwiftUI
import XCTest

@testable import OhMyMoney

final class PurchasesTouchMetricsTests: XCTestCase {
  func testPhoneAndPadUseTheirFigmaMetrics() {
    XCTAssertEqual(PurchasesMetrics.pageSide(.pad), 28)
    XCTAssertEqual(PurchasesMetrics.pageTop(.phone), 8)
    XCTAssertEqual(PurchasesMetrics.pageBottom(.phone), 96)
    XCTAssertEqual(PurchasesMetrics.columnGap(.pad), 16)
    XCTAssertEqual(PurchasesMetrics.listRadius(.phone), 22)
    XCTAssertEqual(PurchasesMetrics.listRadius(.pad), 22)
    XCTAssertEqual(PurchasesMetrics.rowVertical(.phone), 12)
    XCTAssertEqual(PurchasesMetrics.rowVertical(.pad), 11)
    XCTAssertEqual(PurchasesMetrics.rowHorizontal(.phone), 16)
    XCTAssertEqual(PurchasesMetrics.tabSize(.phone), 13)
    XCTAssertEqual(PurchasesMetrics.tabSize(.pad), 12)
    XCTAssertEqual(PurchasesMetrics.tabVertical(.phone), 6)
    XCTAssertEqual(PurchasesMetrics.tabRadius(.phone), 999)
    XCTAssertEqual(PurchasesType.cardTitle(.phone).points(at: .regular), 16)
    XCTAssertEqual(PurchasesType.cardFigure(.pad).points(at: .regular), 15)
    XCTAssertEqual(PurchasesType.action(.phone).points(at: .regular), 15)
  }
}
