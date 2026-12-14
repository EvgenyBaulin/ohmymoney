import CoreAnalytics
import CoreKit
import Foundation

/// A note, not a calculation: ordinary cashback is not taxed, but a prize or a gift from a bank
/// over 4 000 rubles a year may be. The note counts only the accruals the owner's own words call
/// a prize, a gift or a promotion; it never works the tax out and names no threshold figure.
public struct CashbackTaxNote: Hashable, Sendable {
  public var year: Int
  /// The promotional accruals of the year, in rubles.
  public var totalRub: AmountE4

  public init(year: Int, totalRub: AmountE4) {
    self.year = year
    self.totalRub = totalRub
  }
}

public enum CashbackTax {
  /// Prizes and gifts past this sum in a year are taxed by law. It decides whether the note
  /// shows; the note's text does not print it.
  public static let giftFreeYearlyE4 = AmountE4(whole: 4_000)

  /// The words of a promotional accrual, lowercased: a promotion, a prize, a gift, a draw.
  public static let promoWords = [
    "акци", "приз", "подар", "розыгрыш", "промо", "promo", "prize", "gift", "giveaway", "draw",
  ]

  /// An accrual in the cashback category is promotional when its comment or its place says so.
  static func isPromo(_ text: String) -> Bool {
    let words = text.lowercased().split { !$0.isLetter && !$0.isNumber }
    // Stems allow inflections («акции», «prizes»), but must start a word: «транзакции» is no
    // promotion.
    return words.contains { word in promoWords.contains { word.hasPrefix($0) } }
  }

  /// The promotional accruals of `today`'s year in rubles, shown once the year's sum passes the
  /// free sum. Ordinary cashback, however large, never brings the note.
  public static func note(ledger: Ledger, today: DateOnly) -> CashbackTaxNote? {
    guard let cashbackId = ledger.dataset.settings.cashbackCategoryId else { return nil }
    let categories = Set([cashbackId] + ledger.tree.children(of: cashbackId).map(\.id))
    let places = Dictionary(
      ledger.dataset.places.map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first })
    var total = AmountE4.zero
    for row in ledger.incomeRows(in: .year(today.year)) {
      guard let categoryId = row.categoryId, categories.contains(categoryId),
        let entry = ledger.entry(row.transactionId)
      else { continue }
      let place = entry.transaction.placeId.flatMap { places[$0] } ?? ""
      guard isPromo((entry.transaction.note ?? "") + " " + place) else { continue }
      total += row.amountRubE4
    }
    guard total > giftFreeYearlyE4 else { return nil }
    return CashbackTaxNote(year: today.year, totalRub: total)
  }
}
