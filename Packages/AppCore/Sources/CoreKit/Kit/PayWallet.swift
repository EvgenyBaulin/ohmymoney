import Foundation

/// A way of paying that sits on top of a card: the phone wallet of a bank or the fast-payment
/// system's QR code. The money still leaves the card the wallet is bound to, so nothing about
/// the account changes; the wallet is only a tag the operation's note carries, to tell
/// «SberPay» from a plain card payment (question 97 В). No schema: the tag is text in the note.
public enum PayWallet: String, Hashable, Sendable, Codable, CaseIterable {
  case sberPay
  case tPay
  case mirPay
  case sbpQR

  /// The tag as it is written in the note, the same on both languages: these are brand names.
  public var tag: String {
    switch self {
    case .sberPay: "SberPay"
    case .tPay: "T-Pay"
    case .mirPay: "Mir Pay"
    case .sbpQR: "СБП QR"
    }
  }

  /// Spellings a bank's text, a statement line or an owner's note uses, folded (lower case,
  /// «ё» as «е», dashes, dots and spaces dropped).
  private static let spellings: [(PayWallet, [String])] = [
    (.sberPay, ["sberpay", "сберпей", "сберпэй", "сберпай"]),
    (
      .tPay,
      ["tpay", "тpay", "тпэй", "тпей", "tinkoffpay", "тиньоффпэй", "тинькоффпэй", "тинькоффпей"]
    ),
    (.mirPay, ["mirpay", "мирпэй", "мирпей"]),
    (.sbpQR, ["сбпqr", "qrсбп", "qrкодсбп", "сбппоqr", "оплатапоqr", "оплатаqr", "sbpqr"]),
  ]

  /// The wallet a text names, `nil` for a plain card payment. «Т-Pay», «T Pay» and «т-пэй» are
  /// one spelling.
  public static func detect(in text: String) -> PayWallet? {
    let dense = text.lowercased()
      .replacingOccurrences(of: "ё", with: "е")
      .filter { !"-‑ \u{00A0}_.".contains($0) }
    for (wallet, words) in spellings where words.contains(where: { dense.contains($0) }) {
      return wallet
    }
    return nil
  }

  /// `note` with the tag after it, once: a note that names the wallet already is left as it is,
  /// an empty note is the tag alone.
  public func tagged(_ note: String?) -> String {
    let text = (note ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
    if PayWallet.detect(in: text) == self { return text }
    return text.isEmpty ? tag : text + " · " + tag
  }
}
