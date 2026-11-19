import CoreBridge
import Testing

/// The bridge answers from Swift with the numbers of the core: the library links, every call
/// returns, and money crosses as exact units.
struct CoreBridgeTests {
  @Test("A rate reads the way the core reads it")
  func parsesARate() throws {
    #expect(try parseDecimal(text: "1 250,50") == "1250.5")
    #expect(try parseDecimal(text: "1 5") == nil)
  }

  @Test("An amount out of range is an error of the core, not a crash")
  func refusesAnAmountOutOfRange() {
    #expect(throws: BridgeError.self) { try amountFromDecimal(text: "99999999999999999") }
  }

  @Test("Shares add up to the amount")
  func allocatesExactly() throws {
    #expect(try allocated(amount: 100, weights: [1, 1, 1], whole: 3) == [33, 33, 34])
    #expect(try amountText(raw: 12_345_000, styleName: "point") == "1,234.50")
    #expect(try typedNumberCanonical(text: "1500,5") == "1,500.5")
  }
}
