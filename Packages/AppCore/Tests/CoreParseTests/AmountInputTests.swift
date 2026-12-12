import CoreKit
import Foundation
import Testing

@testable import CoreParse

@Suite("Amount field reading")
struct AmountInputTests {
  @Test(arguments: ["5 000×", "99999999999999999999", "abc", "1/0", "12++"])
  func unreadableTextHasNoAmount(_ text: String) {
    #expect(AmountInput.read(text) == nil)
  }

  @Test func clearingAndRepairingTheFieldHaveExplicitValues() {
    #expect(AmountInput.read(" \n ") == .zero)
    #expect(AmountInput.read("5000×2") == AmountE4(whole: 10000))
    #expect(AmountInput.read("−12.50") == (try? AmountE4(decimal: Decimal(string: "-12.5")!)))
  }
}
