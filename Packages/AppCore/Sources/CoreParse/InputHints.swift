import CoreKit
import Foundation

/// A model can suggest only these fields. Accounting facts have no representation here.
public struct InputHints: Hashable, Sendable {
  public var accountId: UUID?
  /// A card ID; ParsedInput calls this field `cardId` (its paymentMethodId is the account).
  public var paymentMethodId: UUID?
  public var categoryId: UUID?
  public var merchant: String?
  public var forWhomPersonId: UUID?

  public init(
    accountId: UUID? = nil, paymentMethodId: UUID? = nil, categoryId: UUID? = nil,
    merchant: String? = nil, forWhomPersonId: UUID? = nil
  ) {
    self.accountId = accountId
    self.paymentMethodId = paymentMethodId
    self.categoryId = categoryId
    self.merchant = merchant
    self.forWhomPersonId = forWhomPersonId
  }
}

public enum InputHintField: String, CaseIterable, Hashable, Sendable {
  case account, card, category, merchant, forWhom
}

public struct InputHintVocabulary: Hashable, Sendable {
  public var parser: ParserVocabulary
  public var categories: [ParserVocabulary.Entry]

  public init(parser: ParserVocabulary, categories: [ParserVocabulary.Entry] = []) {
    self.parser = parser
    self.categories = categories
  }
}

public struct InputHintMerge: Hashable, Sendable {
  public var parsed: ParsedInput
  public var hintedFields: Set<InputHintField> = []

  public init(
    _ original: ParsedInput, line: String, hints: InputHints, vocabulary: InputHintVocabulary
  ) {
    parsed = original
    // Transfers and paying-for splits are exclusively the own parser's domain.
    guard original.transfer == nil else { return }
    let book = vocabulary.parser
    let words = Self.letterWords(line)
    let accounts = Set(book.paymentMethods.map(\.id))
    let card = hints.paymentMethodId.flatMap { id in
      book.cards.first {
        $0.entry.id == id
          && Self.hasMention(words, names: [$0.entry.name] + $0.entry.aliases, minimum: 4)
      }
    }
    let account = hints.accountId.flatMap { id in
      book.paymentMethods.first {
        $0.id == id && Self.hasMention(words, names: [$0.name] + $0.aliases, minimum: 4)
      }?.id
    }
    if parsed.paymentMethodId == nil, parsed.cardId == nil,
      let id = account ?? card?.accountId, accounts.contains(id)
    {
      parsed.paymentMethodId = id
      hintedFields.insert(.account)
    }
    if parsed.cardId == nil, !parsed.withoutCard, let card,
      card.accountId == parsed.paymentMethodId,
      account == nil || account == card.accountId
    {
      parsed.cardId = card.entry.id
      hintedFields.insert(.card)
    }
    if parsed.categoryId == nil, let id = hints.categoryId,
      vocabulary.categories.contains(where: { $0.id == id })
    {
      parsed.categoryId = id
      hintedFields.insert(.category)
    }
    // A merchant must name a place in this book. Do not invent dictionary entries or discard
    // an unknown place explicitly written by the owner. Numeric-only replies are never places.
    if parsed.placeId == nil, parsed.unknownPlaceName == nil, let merchant = hints.merchant {
      let name = merchant.trimmingCharacters(in: .whitespacesAndNewlines)
      let places = book.places.filter { $0.name == name }
      if !name.isEmpty, name.count <= 100, name.contains(where: \.isLetter), places.count == 1,
        Self.hasMention(words, names: [name], minimum: 4),
        !Self.repeatsAmount(name, of: original)
      {
        parsed.placeId = places[0].id
        hintedFields.insert(.merchant)
      }
    }
    // «Для кого» belongs to spending: a return («вернули 318 за Машу») names who paid back.
    if original.kind == .expense, !original.unclearReturn,
      parsed.personId == nil, parsed.forWhom == nil, parsed.unknownPersonName == nil,
      parsed.payingFor == nil, let id = hints.forWhomPersonId,
      book.people.contains(where: {
        $0.id == id && Self.hasMention(words, names: [$0.name] + $0.aliases, minimum: 3)
      })
    {
      parsed.personId = id
      parsed.forWhom = .other
      hintedFields.insert(.forWhom)
    }
  }

  private static func letterWords(_ text: String) -> [String] {
    text.lowercased().split(whereSeparator: { !$0.isLetter }).map(String.init)
  }

  /// A suggestion needs evidence in the owner's words, including a complete short name.
  /// A preposition or fragment never stands for a longer name; single-letter initials must
  /// appear as whole words rather than matching every word that begins with that letter.
  private static func hasMention(_ words: [String], names: [String], minimum: Int) -> Bool {
    names.flatMap(letterWords).contains { name in
      words.contains { word in
        if name.count == 1 { return word == name }
        let length = min(minimum, name.count)
        return word.count >= length && word.prefix(length) == name.prefix(length)
      }
    }
  }

  private static func repeatsAmount(_ name: String, of parsed: ParsedInput) -> Bool {
    guard let amount = parsed.amount else { return false }
    let read = InputLineParser(vocabulary: .empty, calendar: .utc).parse(
      name, today: parsed.date ?? DateOnly(year: 2000, month: 1, day: 1))
    return read.amount == amount && read.note.isEmpty
  }

}
