import CoreKit
import Foundation

/// Dates and descriptions straddle the amount row. Collect all anchors before assigning
/// description fragments, so text above an operation and across page breaks is retained.
enum StatementRaiffeisenPDFParser {
  static func parse(
    lines: [String], profile: StatementProfile, layout: StatementPDFTextLayout
  ) -> StatementParseResult {
    func regex(_ pattern: String) -> NSRegularExpression? {
      try? NSRegularExpression(pattern: pattern)
    }
    func groups(_ expression: NSRegularExpression?, _ text: String) -> [String]? {
      guard let expression,
        let match = expression.firstMatch(in: text, range: NSRange(text.startIndex..., in: text))
      else { return nil }
      return (0..<match.numberOfRanges).map { index in
        Range(match.range(at: index), in: text).map { String(text[$0]) } ?? ""
      }
    }
    let row = regex(layout.rowPattern)
    let time = regex(layout.timePattern)
    let posted = regex(#"^(\d{2}\.\d{2}\.\d{4})(?:\s+(?!\d{2}:\d{2})(.*))?$"#)
    let pending = regex(#"^В обработке(?:\s+\d+)?(?:\s+(.*))?$"#)
    let skips = layout.skipPatterns.compactMap(regex)
    let period = regex(layout.periodPattern)
    let account = regex(layout.accountPattern)
    let income = regex(layout.footerIncomePattern)
    let expense = regex(layout.footerExpensePattern)
    var header = StatementHeader()
    // A blank line (a wide gap on the page) or page furniture ends a table row; `block`
    // numbers the rows, so text of a row goes to the operation of that row.
    var content: [(source: Int, text: String, block: Int)] = []
    var block = 0
    var rowsByGaps = false
    var inTable = false
    var inFooter = false
    for (source, raw) in lines.enumerated() {
      let text = StatementText.collapse(raw)
      if let values = groups(period, text) {
        header.periodFrom = StatementDateText.day(values[1])
        header.periodTo = StatementDateText.day(values[2])
      }
      if let values = groups(account, text) {
        header.accountNumber = StatementText.digits(values[1])
      }
      if let values = groups(income, text) {
        header.footerIncome = StatementAmount.parse(values[1])?.magnitude
        inFooter = true
      }
      if let values = groups(expense, text) {
        header.footerExpense = StatementAmount.parse(values[1])?.magnitude
        inFooter = true
      }
      if text.hasPrefix("Дата операции Номер") { inTable = true }
      // Page furniture does not contribute to line distance across a page break.
      if text.isEmpty || !inTable || inFooter || skips.contains(where: { groups($0, text) != nil })
      {
        if content.last?.block == block {
          block += 1
          if text.isEmpty { rowsByGaps = true }
        }
        continue
      }
      content.append((source, text, block))
    }

    struct Anchor {
      var line: Int
      var fields: [String]
      var moment: StatementMoment?
      var document: String?
      var postedOn: DateOnly?
      var status: StatementStatus
      var parts: [(line: Int, text: String)]
    }
    var anchors: [Anchor] = []
    for (index, item) in content.enumerated() {
      guard let fields = groups(row, item.text) else { continue }
      var prefix = fields[1]
      var moment: StatementMoment?
      var postedOn: DateOnly?
      var status = StatementStatus.unknown
      // The bank's own file puts the executed date (or «В обработке N») in front of the
      // document number on the amount row, and the moment one or two rows above it, with
      // a description row between them when the moment row carries no description.
      if let values = groups(posted, prefix) {
        postedOn = StatementDateText.day(values[1])
        if postedOn != nil { status = .posted }
        prefix = values.count > 2 ? values[2] : ""
      } else if let values = groups(pending, prefix) {
        status = .pending
        prefix = values[1]
      }
      if let values = groups(time, prefix) {
        moment = StatementDateText.moment(values[1])
        prefix = values[2]
      } else {
        let floor = anchors.last?.line ?? -1
        var above = index - 1
        while above > floor, above >= index - 3, moment == nil {
          if let values = groups(time, content[above].text) {
            moment = StatementDateText.moment(values[1])
          }
          above -= 1
        }
      }
      if status == .unknown, index + 1 < content.count {
        let below = content[index + 1].text
        if let values = groups(posted, below) {
          postedOn = StatementDateText.day(values[1])
          if postedOn != nil { status = .posted }
        } else if groups(pending, below) != nil {
          status = .pending
        }
      }
      anchors.append(
        Anchor(
          line: index, fields: fields, moment: moment,
          document: prefix.isEmpty ? nil : prefix, postedOn: postedOn, status: status,
          parts: fields[4].isEmpty ? [] : [(index, fields[4])]))
    }
    let anchorByLine = Dictionary(
      uniqueKeysWithValues: anchors.indices.map { (anchors[$0].line, $0) })
    var previousPart: (owner: Int, text: String)?
    for (index, item) in content.enumerated() {
      if let owner = anchorByLine[index] {
        if let part = anchors[owner].parts.first { previousPart = (owner, part.text) }
        continue
      }
      var description = item.text
      var descriptionOnly = true
      if let values = groups(time, description) {
        description = values[2]
        descriptionOnly = false
      } else if rowsByGaps {
        // The bank's file keeps the executed date on the amount row: a date here is text.
      } else if let values = groups(posted, description) {
        description = values[2]
        descriptionOnly = false
      } else if let values = groups(pending, description) {
        description = values[1]
        descriptionOnly = false
      }
      guard !description.isEmpty, !anchors.isEmpty else { continue }
      let owner: Int
      // Without gaps (text that lost its geometry) the nearest anchor decides instead.
      let rowAnchors =
        rowsByGaps
        ? anchors.indices.filter { content[anchors[$0].line].block == item.block } : []
      if rowAnchors.count == 1 {
        owner = rowAnchors[0]
      } else if descriptionOnly, let previousPart,
        description.unicodeScalars.first?.properties.isLowercase == true
          || leavesDescriptionUnfinished(previousPart.text)
      {
        owner = previousPart.owner
      } else {
        var nearest = 0
        for candidate in anchors.indices.dropFirst() {
          // Later anchor wins a tie, unless this is a continuation of the part above.
          if abs(anchors[candidate].line - index) <= abs(anchors[nearest].line - index) {
            nearest = candidate
          }
        }
        owner = nearest
      }
      anchors[owner].parts.append((index, description))
      previousPart = (owner, description)
    }

    var result = StatementParseResult(
      profileID: profile.id, header: header, operations: [], declined: [], unparsed: [],
      checks: [], usedLegacyEncoding: false)
    let rules = StatementRuleSet(profile.descriptionRules)
    for (position, anchor) in anchors.enumerated() {
      let amount = StatementAmount.parse(anchor.fields[2])
      guard let moment = anchor.moment else {
        result.unparsed.append(
          StatementUnparsedLine(
            sourceIndex: content[anchor.line].source, reason: .badDate, amount: amount))
        continue
      }
      guard let amount else {
        result.unparsed.append(
          StatementUnparsedLine(
            sourceIndex: content[anchor.line].source, reason: .badAmount, amount: nil))
        continue
      }
      let description = StatementText.collapse(
        joinWrapped(anchor.parts.sorted { $0.line < $1.line }.map(\.text), atGaps: rowsByGaps))
      let card = anchor.fields[5]
      let accountAmount = StatementAmount.parse(anchor.fields[3])
      var operation = ImportedOperation(
        profileID: profile.id, sourceIndex: position, accountRef: header.accountNumber ?? "",
        cardTail: card.isEmpty ? nil : card, moment: moment, postedOn: anchor.postedOn,
        status: anchor.status, amount: amount, currency: .rub, accountAmount: accountAmount,
        accountCurrency: accountAmount == nil ? nil : .rub, description: description,
        documentID: anchor.document)
      if let reading = rules.read(description, isIncome: !amount.isNegative, hasCard: !card.isEmpty)
      {
        operation.apply(reading)
      }
      result.operations.append(operation)
    }
    StatementPDFTextParser.appendChecks(to: &result)
    return result
  }

  /// The lines of a wrapped cell as one text. In the bank's own layout (`atGaps`) a line that
  /// ends in a hyphen, comma, full stop or slash was broken right after it, inside the text
  /// («счета отправителя-4070…», «yandex.ru»), where the bank's CSV has no space; any other
  /// break was a space.
  static func joinWrapped(_ parts: [String], atGaps: Bool) -> String {
    var text = ""
    for part in parts {
      if let last = text.last, !atGaps || !"-,./".contains(last) { text += " " }
      text += part
    }
    return text
  }

  private static func leavesDescriptionUnfinished(_ text: String) -> Bool {
    if let last = text.last, "-‐‑–—,".contains(last) { return true }
    let lastWord = text.split(separator: " ").last.map(String.init) ?? ""
    let word = lastWord.hasSuffix(":") ? String(lastWord.dropLast()) : lastWord
    return [
      "банк", "получателя", "сообщение", "средств", "на", "по", "в", "с", "со", "к", "от",
      "для", "из", "о", "об", "до", "через", "за",
    ].contains(word.lowercased())
  }

}
