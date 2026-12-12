import CoreKit
import Foundation

public enum AmountInput {
  // An invalid edit must remain distinguishable from the last readable amount.
  public static func read(_ text: String) -> AmountE4? {
    guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return .zero }
    guard let value = try? ExpressionEvaluator.evaluate(text) else { return nil }
    return try? AmountE4(decimal: value)
  }
}
