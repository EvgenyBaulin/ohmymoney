import CoreKit
import Foundation
import Testing

@testable import CoreCSV

@Suite("Synthetic Raiffeisen PDF statements")
struct RaiffeisenPDFTests {
  private func parse(_ lines: [String]) throws -> StatementParseResult {
    guard case .parsed(let result) = StatementImporter.parsePDFText(lines) else {
      throw Failure.notParsed
    }
    return result
  }
  private enum Failure: Error { case notParsed }

  @Test func readsAnchorsDatesAndVerticallyCentredDescriptions() throws {
    let result = try parse(StatementFixtures.raiffeisenPDFLines())
    #expect(result.profileID == "raiffeisen-pdf-v1")
    #expect(result.operations.count == 4)
    #expect(result.unparsed.isEmpty)
    #expect(result.isImportable)
    #expect(result.checks.allSatisfy { $0.passed })
    #expect(result.header.footerIncome == AmountE4(whole: 3_500))
    #expect(result.header.footerExpense == AmountE4(raw: 27_197_500))
    #expect(result.header.accountNumber == "40817810000000000042")
    let operations = result.operations
    guard operations.count == 4 else { return }
    #expect(operations.map(\.amount.raw) == [-12_045_000, -7_152_500, 35_000_000, -8_000_000])
    #expect(operations.map(\.moment.minuteOfDay) == [1062, 684, 680, 510])
    #expect(
      operations.map(\.moment.day.iso) == ["2026-05-06", "2026-05-06", "2026-05-06", "2026-05-05"])
    #expect(operations.map(\.postedOn?.iso) == ["2026-05-06", nil, "2026-05-06", "2026-05-05"])
    #expect(operations.map(\.status) == [.posted, .pending, .posted, .posted])
    #expect(
      operations.map(\.documentID) == [
        "ZP1111111AAA0042", "ZR1111111BBB0043", nil, "ZP1111111CCC0044",
      ])
    #expect(operations.map(\.cardTail) == [nil, "4242", nil, nil])
    #expect(
      operations.map(\.kind) == [.sbpTransferOut, .purchase, .personTransferIn, .servicePayment])
    #expect(
      operations[0].description
        == "Телефон получателя 79990002233 Сообщение Идентификатор операции СБП B111222333444555A0B11111111111142 Банк получателя Банк Спутник"
    )
    #expect(operations[0].counterparty.bankName == "Банк Спутник")
    #expect(operations[1].description == "SAMPLE ORBIT CAFE")
    #expect(operations[2].counterparty.name == "Лунов Тестович Ф")
    #expect(
      operations[3].description
        == "Сервис Звезда Оплата услуг Сервис Звезда Оплата услуг Со счета: *5550042")
  }

  @Test func readsTheBanksOwnLayoutRowByRow() throws {
    let result = try parse(StatementFixtures.raiffeisenPDFRowsAtGaps())
    #expect(result.profileID == "raiffeisen-pdf-v1")
    #expect(result.unparsed.isEmpty)
    #expect(result.checks.allSatisfy { $0.passed })
    let operations = result.operations
    try #require(operations.count == 5)
    #expect(
      operations.map(\.amount.raw) == [-23_010_000, -6_400_000, 20_000_000, -10_000_000, 5_000_000])
    #expect(
      operations.map(\.moment.day.iso) == [
        "2026-03-04", "2026-03-04", "2026-03-04", "2026-03-03", "2026-03-02",
      ])
    #expect(operations.map(\.moment.minuteOfDay) == [1103, 784, 780, 550, 600])
    #expect(
      operations.map(\.postedOn?.iso) == [
        "2026-03-05", nil, "2026-03-05", "2026-03-04", "2026-03-03",
      ])
    #expect(operations.map(\.status) == [.posted, .pending, .posted, .posted, .posted])
    #expect(
      operations.map(\.documentID) == [
        "ZP0000000AAA0001", "ZR0000000BBB0002", nil, "ZP0000000CCC0003", "ZR0000000DDD0004",
      ])
    #expect(operations.map(\.cardTail) == [nil, "1234", nil, nil, nil])
    #expect(
      operations.map(\.description) == [
        "Телефон получателя 79990001122 Сообщение Идентификатор операции СБП B000111222333444A0B00000000000001 Банк получателя Банк Лун",
        "COFFEE MOON",
        "Иван Петрович С Перевод денежных средств На счет: *5550001",
        // A date inside the text stays text: the executed date is on the amount row.
        "Оплата штрафа по постановлению от 01.02.2026 Со счета: *5550001",
        // A line broken right after a hyphen or comma joins without a space, as in the CSV.
        "рублевый перевод,номер счета отправителя-40702810000000000001 На счет: *5550001",
      ])
  }

  @Test func sumsMismatchBlocksBothTheResultAndPreview() throws {
    let lines = StatementFixtures.raiffeisenPDFLines().filter { !$0.contains("ZR1111111BBB0043") }
    let result = try parse(lines)
    let footer = try #require(result.checks.first { $0.kind == .footerTotals })
    #expect(!footer.passed)
    #expect(footer.blocking)
    #expect(footer.missingExpense == AmountE4(raw: 7_152_500))
    #expect(!result.isImportable)
    let preview = StatementPreview(
      profileID: result.profileID, header: result.header, rows: [], declined: [],
      unparsed: result.unparsed, checks: result.checks, usedLegacyEncoding: false)
    #expect(!preview.isImportable)
  }

  @Test func pageFurnitureDoesNotChangeDescriptionOwnership() throws {
    let normal = try parse(StatementFixtures.raiffeisenPDFLines())
    let split = try parse(StatementFixtures.raiffeisenPDFLines(pageBreak: true))
    #expect(split == normal)
  }

  @Test func profilesDoNotConfusePDFWithCSVOrTBank() {
    let lines = StatementFixtures.raiffeisenPDFLines()
    #expect(StatementImporter.detect(textLines: lines)?.id == StatementProfiles.raiffeisenPDF.id)
    #expect(
      StatementImporter.detect(textLines: lines, profiles: [StatementProfiles.tbankPDF]) == nil)
    #expect(
      StatementImporter.detect(textLines: StatementFixtures.tbankLines())?.id
        == StatementProfiles.tbankPDF.id)
    #expect(StatementImporter.detect(textLines: [StatementFixtures.raiffeisenHeader]) == nil)
    #expect(StatementImporter.detect(headerRow: lines) == nil)
    #expect(StatementImporter.detect(textLines: [lines[0]]) == nil)
    #expect(
      StatementProfiles.raiffeisenCSV.descriptionRules
        == StatementProfiles.raiffeisenPDF.descriptionRules)
  }

  @Test func supportsAnInlineMomentAndSingleAmount() throws {
    let header = Array(StatementFixtures.raiffeisenPDFLines().prefix(6))
    let result = try parse(
      header + [
        "06.05.2026 09:12 ZDOC0042 - 12,34 ₽ SAMPLE COMET *4242",
        "07.05.2026",
        "Всего поступлений + 0,00 ₽", "Всего расходов - 12,34 ₽",
      ])
    let operation = try #require(result.operations.first)
    #expect(operation.moment.minuteOfDay == 552)
    #expect(operation.documentID == "ZDOC0042")
    #expect(operation.accountAmount == nil)
    #expect(operation.amount.raw == -123_400)
    #expect(operation.cardTail == "4242")
    #expect(result.isImportable)
  }

  @Test func missingFooterStopsTheImport() throws {
    let result = try parse(StatementFixtures.raiffeisenPDFLines().filter { !$0.contains("Всего ") })
    #expect(!result.isImportable)
    #expect(result.checks.contains { $0.kind == .footerTotals && !$0.passed })
  }
  @Test func sbpContinuationStaysAndCentredCardDescriptionGoesDown() throws {
    let result = try parse(StatementFixtures.raiffeisenPDFCentredCardLines())
    #expect(result.operations.count == 4)
    let sbp = try #require(result.operations.first)
    let card = try #require(result.operations.first { $0.cardTail == "4242" })
    #expect(sbp.kind == .sbpTransferOut)
    #expect(sbp.description.hasSuffix("Банк получателя Банк Спутник"))
    #expect(sbp.counterparty.bankName == "Банк Спутник")
    #expect(card.description == "SAMPLE ORBIT CAFE")
    #expect(card.kind == .purchase)
    #expect(result.checks.allSatisfy { $0.passed })
  }

  @Test func centredCardDescriptionAboveTheNextDatetimeGoesDown() throws {
    let result = try parse(
      StatementFixtures.raiffeisenPDFDescriptionLines(
        firstPart: "SAMPLE FIRST", continuation: "SAMPLE CENTRED CARD", secondPart: ""))
    #expect(result.operations.map(\.description) == ["SAMPLE FIRST", "SAMPLE CENTRED CARD"])
    #expect(result.operations.map(\.cardTail) == ["4242", "4343"])
    #expect(result.operations.map(\.kind) == [.purchase, .purchase])
    #expect(result.checks.allSatisfy { $0.passed })
  }

  @Test(arguments: [
    ("SAMPLE FIRST", "continued text"),
    ("SAMPLE Банк", "SYNTHETIC BANK"),
    ("SAMPLE получателя", "SYNTHETIC RECIPIENT"),
    ("SAMPLE Сообщение", "SYNTHETIC MESSAGE"),
    ("SAMPLE средств", "SYNTHETIC FUNDS"),
    ("SAMPLE на", "SYNTHETIC TARGET"),
    ("SAMPLE по", "SYNTHETIC DETAIL"),
    ("SAMPLE FIRST -", "SYNTHETIC SUFFIX"),
    ("SAMPLE FIRST,", "SYNTHETIC SUFFIX"),
  ])
  func generalContinuationsStayWithThePreviousPart(firstPart: String, continuation: String) throws {
    let result = try parse(
      StatementFixtures.raiffeisenPDFDescriptionLines(
        firstPart: firstPart, continuation: continuation))
    #expect(
      result.operations.map(\.description) == [
        firstPart + " " + continuation, "SAMPLE SECOND",
      ])
    #expect(result.checks.allSatisfy { $0.passed })
  }

}
