import Foundation
import PDFKit

/// Reads the text layer of a PDF statement into lines laid out the way the page is: the cells of
/// one table row stand on one line, left to right. The reader of a statement (`CoreCSV`) works on
/// such lines. PDFKit hands back text column by column; here every piece of text is put back
/// where its position on the page says.
enum StatementPDFText {
  /// Pieces whose baselines are closer than this (in points) are one line.
  static let lineTolerance: CGFloat = 2.5

  /// One piece of text with where it stands on its page.
  struct Fragment: Equatable {
    var text: String
    var minX: CGFloat
    var maxX: CGFloat
    var y: CGFloat
    var height: CGFloat = 0
    /// Place in the page's text order; breaks ties between pieces printed over each other.
    var order: Int = 0
  }

  /// The lines of a document, page after page. Empty when the file has no text layer (a scan).
  static func lines(of document: PDFDocument) -> [String] {
    var result: [String] = []
    for index in 0..<document.pageCount {
      guard let page = document.page(at: index) else { continue }
      let selection = page.selection(for: page.bounds(for: .mediaBox))
      let fragments: [Fragment] = (selection?.selectionsByLine() ?? []).compactMap { piece in
        guard let text = piece.string?.trimmingCharacters(in: .whitespaces), !text.isEmpty else {
          return nil
        }
        let bounds = piece.bounds(for: page)
        return Fragment(
          text: text, minX: bounds.minX, maxX: bounds.maxX, y: bounds.minY, height: bounds.height)
      }
      let rotation = ((page.rotation % 360) + 360) % 360
      let box = page.bounds(for: .mediaBox)
      result += layoutPage(fragments, rotation: rotation) {
        // One selection per character: `page.string` with `characterBounds(at:)` pairs a
        // character with its neighbour's box on some PDFs (a Raiffeisen statement), and the
        // rebuilt words lose letters. A selection's own text and box always belong together.
        var characters: [Fragment] = []
        // A one-character range past the end of a word selects that word's last glyph again;
        // the same box twice is one character.
        var previous: CGRect?
        for offset in 0..<page.numberOfCharacters {
          guard let piece = page.selection(for: NSRange(location: offset, length: 1)),
            let character = piece.string, !character.isEmpty
          else { continue }
          let pieceBounds = piece.bounds(for: page)
          if let previous, previous.equalTo(pieceBounds), !pieceBounds.isEmpty { continue }
          previous = pieceBounds
          if character.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            characters.append(Fragment(text: character, minX: 0, maxX: 0, y: 0))
            continue
          }
          var fragment = upright(character, pieceBounds, rotation: rotation, box: box)
          fragment.order = offset
          characters.append(fragment)
        }
        return characters
      }
    }
    return result
  }

  static func lines(at url: URL) -> [String] {
    guard let document = PDFDocument(url: url) else { return [] }
    return lines(of: document)
  }

  static func lines(from data: Data) -> [String] {
    guard let document = PDFDocument(data: data) else { return [] }
    return lines(of: document)
  }

  /// A turned page (a Raiffeisen statement is landscape stored at 90°) is read character by
  /// character in its upright frame: PDFKit's line selections there run along the page's own
  /// axis, so every "line" is a column of the table. An upright page keeps the line selections.
  static func layoutPage(
    _ selections: [Fragment], rotation: Int = 0, characters: () -> [Fragment]
  ) -> [String] {
    rotation != 0 ? layoutCharacters(characters()) : layout(selections)
  }

  /// A character's box in the frame of the page as it is shown, turned by `rotation` degrees
  /// clockwise: `minX`/`maxX` run along the printed line, `y` grows upwards.
  static func upright(_ text: String, _ bounds: CGRect, rotation: Int, box: CGRect) -> Fragment {
    switch rotation {
    case 90:
      return Fragment(
        text: text, minX: bounds.minY, maxX: bounds.maxY, y: box.maxX - bounds.maxX,
        height: bounds.width)
    case 180:
      return Fragment(
        text: text, minX: box.maxX - bounds.maxX, maxX: box.maxX - bounds.minX,
        y: box.maxY - bounds.maxY, height: bounds.height)
    case 270:
      return Fragment(
        text: text, minX: box.maxY - bounds.maxY, maxX: box.maxY - bounds.minY,
        y: bounds.minX, height: bounds.width)
    default:
      return Fragment(
        text: text, minX: bounds.minX, maxX: bounds.maxX, y: bounds.minY, height: bounds.height)
    }
  }

  /// Characters in PDF text order, with spaces retained as word boundaries. Their bounds
  /// may be empty; whitespace never contributes geometry. Pure for synthetic page tests.
  static func layoutCharacters(_ characters: [Fragment]) -> [String] {
    var words: [Fragment] = []
    var word: Fragment?
    func finish() {
      if let word { words.append(word) }
      word = nil
    }
    for character in characters {
      if character.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
        finish()
        continue
      }
      guard character.height > 0, character.y.isFinite, character.minX.isFinite,
        character.maxX.isFinite
      else { continue }
      if var open = word,
        abs(open.y - character.y) <= lineTolerance,
        character.minX >= open.minX,
        character.minX - open.maxX <= 0.3 * character.height
      {
        open.text += character.text
        open.maxX = max(open.maxX, character.maxX)
        word = open
      } else {
        finish()
        word = character
      }
    }
    finish()
    return separatingRows(rows(words, inclusiveGap: true))
  }

  /// Words of one row left to right, except inside a cell whose words overlap: a cell of two
  /// lines that PDFKit reports on one baseline (a Raiffeisen description) keeps the page's text
  /// order there, or the words of its two lines would interleave.
  static func cellsInTextOrder(_ row: [Fragment]) -> [Fragment] {
    var cells: [(pieces: [Fragment], end: CGFloat, overlaps: Bool)] = []
    for fragment in row.sorted(by: { $0.minX < $1.minX }) {
      if let last = cells.last, fragment.minX - last.end < 10 {
        cells[cells.count - 1].overlaps = last.overlaps || fragment.minX < last.end - 0.5
        cells[cells.count - 1].pieces.append(fragment)
        cells[cells.count - 1].end = max(last.end, fragment.maxX)
      } else {
        cells.append(([fragment], fragment.maxX, false))
      }
    }
    return cells.flatMap { cell in
      cell.overlaps ? cell.pieces.sorted { $0.order < $1.order } : cell.pieces
    }
  }

  /// A blank line where the gap above a line is clearly wider than the page's usual line
  /// spacing: a table drawn without rules (a Raiffeisen statement) parts its rows only by such
  /// a gap, and a cell's wrapped text sits closer than that.
  static func separatingRows(_ rows: [(y: CGFloat, text: String)]) -> [String] {
    let gaps = zip(rows, rows.dropFirst()).map { $0.y - $1.y }.filter { $0 > 0 }.sorted()
    guard gaps.count >= 3 else { return rows.map(\.text) }
    let usual = gaps[gaps.count / 2]
    var lines: [String] = []
    for (index, row) in rows.enumerated() {
      if index > 0, rows[index - 1].y - row.y > 1.25 * usual { lines.append("") }
      lines.append(row.text)
    }
    return lines
  }

  /// The pieces of one page as lines: top to bottom, and each line left to right with a few
  /// spaces between pieces that were apart on the page. Pure, so a test can lay out a page it
  /// made up.
  static func layout(_ fragments: [Fragment]) -> [String] {
    layout(fragments, inclusiveGap: false)
  }

  private static func layout(_ fragments: [Fragment], inclusiveGap: Bool) -> [String] {
    rows(fragments, inclusiveGap: inclusiveGap).map(\.text)
  }

  private static func rows(
    _ fragments: [Fragment], inclusiveGap: Bool
  ) -> [(y: CGFloat, text: String)] {
    let ordered = fragments.sorted { $0.y > $1.y }
    var rows: [[Fragment]] = []  // top to bottom
    var rowY: CGFloat = 0
    for fragment in ordered {
      if let last = rows.last, abs(rowY - fragment.y) <= lineTolerance {
        rows[rows.count - 1] = last + [fragment]
      } else {
        rows.append([fragment])
        rowY = fragment.y
      }
    }
    return rows.map { row in
      var line = ""
      var previousEnd: CGFloat?
      let pieces = inclusiveGap ? cellsInTextOrder(row) : row.sorted { $0.minX < $1.minX }
      for fragment in pieces {
        if let previousEnd {
          let gap = fragment.minX - previousEnd
          line += (inclusiveGap ? gap >= 10 : gap > 10) ? "    " : " "
        }
        line += fragment.text
        previousEnd = fragment.maxX
      }
      return (row.first?.y ?? 0, line)
    }
  }
}
