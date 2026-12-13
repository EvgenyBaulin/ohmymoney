import Foundation
import Testing

@testable import OhMyMoney

@MainActor
@Suite("Synthetic PDF character layout")
struct StatementPDFTextTests {
  private func characters(_ text: String, x: CGFloat, y: CGFloat) -> [StatementPDFText.Fragment] {
    text.enumerated().map { index, character in
      .init(
        text: String(character), minX: x + CGFloat(index) * 5,
        maxX: x + CGFloat(index + 1) * 5, y: y, height: 10)
    }
  }

  @Test func aTurnedPageIsReadCharacterByCharacter() {
    let selections: [StatementPDFText.Fragment] = [
      .init(text: "Heading", minX: 0, maxX: 40, y: 200, height: 10),
      .init(text: "Header", minX: 0, maxX: 40, y: 180, height: 10),
      .init(text: "FIRST\nSECOND", minX: 0, maxX: 40, y: 80, height: 30),
    ]
    // PDF text order is column-major; geometry must put the two columns on two rows.
    let glyphs =
      characters("FIRST", x: 0, y: 100)
      + characters("SECOND", x: 0, y: 80)
      + characters("12,00", x: 100, y: 100)
      + characters("34,00", x: 100, y: 80)
    #expect(
      StatementPDFText.layoutPage(selections, rotation: 90, characters: { glyphs }) == [
        "FIRST    12,00", "SECOND    34,00",
      ])
  }

  @Test func leavesNormalSelectionsUnchanged() {
    let selections: [StatementPDFText.Fragment] = [
      .init(text: "15.09.2026", minX: 56, maxX: 100, y: 509, height: 10),
      .init(text: "SAMPLE SHOP", minX: 199, maxX: 280, y: 509, height: 10),
      .init(text: "10:15", minX: 56, maxX: 80, y: 498, height: 11),
    ]
    var called = false
    let lines = StatementPDFText.layoutPage(selections) {
      called = true; return []
    }
    #expect(!called)
    #expect(lines == StatementPDFText.layout(selections))
    #expect(lines == ["15.09.2026    SAMPLE SHOP", "10:15"])
  }

  @Test func spacesAndGeometricGapsBreakWords() {
    let glyphs =
      characters("AB CD", x: 0, y: 100)
      + characters("EF", x: 28, y: 100)  // 3pt, at the word-gap threshold
      + characters("GH", x: 48, y: 100)  // 10pt, a column gap
    #expect(StatementPDFText.layoutCharacters(glyphs) == ["AB CDEF    GH"])
  }

  @Test func aWideGapBetweenRowsBecomesABlankLine() {
    let rows: [(y: CGFloat, text: String)] = [
      (100, "first"), (88.5, "first, wrapped"), (77, "first, last"), (59, "second"),
      (47.5, "second, wrapped"),
    ]
    #expect(
      StatementPDFText.separatingRows(rows) == [
        "first", "first, wrapped", "first, last", "", "second", "second, wrapped",
      ])
    // Too few lines to know the page's usual spacing: nothing is added.
    #expect(StatementPDFText.separatingRows([(100, "a"), (60, "b")]) == ["a", "b"])
  }

  @Test func wordsPrintedOverEachOtherKeepTheTextOrder() {
    // Two lines of one cell reported on one baseline: by position alone they interleave.
    let row: [StatementPDFText.Fragment] = [
      .init(text: "AMOUNT", minX: 0, maxX: 40, y: 100, height: 10, order: 0),
      .init(text: "FIRST", minX: 100, maxX: 130, y: 100, height: 10, order: 10),
      .init(text: "LINE", minX: 132, maxX: 160, y: 100, height: 10, order: 11),
      .init(text: "SECOND", minX: 100, maxX: 140, y: 100, height: 10, order: 20),
      .init(text: "ROW", minX: 142, maxX: 165, y: 100, height: 10, order: 21),
    ]
    #expect(
      StatementPDFText.cellsInTextOrder(row).map(\.text) == [
        "AMOUNT", "FIRST", "LINE", "SECOND", "ROW",
      ])
    // Side by side without overlap, position decides as before.
    let plain: [StatementPDFText.Fragment] = [
      .init(text: "B", minX: 20, maxX: 30, y: 100, height: 10, order: 0),
      .init(text: "A", minX: 0, maxX: 10, y: 100, height: 10, order: 1),
    ]
    #expect(StatementPDFText.cellsInTextOrder(plain).map(\.text) == ["A", "B"])
  }

  @Test func aQuarterTurnPutsTheCharacterUpright() {
    let box = CGRect(x: 0, y: 0, width: 600, height: 800)
    let fragment = StatementPDFText.upright(
      "A", CGRect(x: 500, y: 40, width: 10, height: 6), rotation: 90, box: box)
    #expect(fragment.minX == 40)
    #expect(fragment.maxX == 46)
    #expect(fragment.y == 90)
    #expect(fragment.height == 10)
  }
}
