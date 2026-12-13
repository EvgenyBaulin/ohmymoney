import CoreKit
import Foundation
import Testing

@testable import CoreCSV

/// A spreadsheet statement read like a delimited one; every row is invented.
@Suite("Spreadsheet statements")
struct StatementSpreadsheetTests {
  private static let header = [
    "Тип счёта", "Номер счета", "Валюта", "Дата операции", "Референс проводки",
    "Описание операции", "Приход", "Расход",
  ]

  private static func row(
    _ day: String, _ text: String, _ income: String, _ expense: String
  )
    -> [String]
  {
    ["Текущий", "40817000000000000001", "RUR", day, "REF", text, income, expense]
  }

  @Test func theHeaderBelowATitleIsFoundAndZeroColumnsAreEmpty() throws {
    let rows =
      [["Выписка по счёту"], Self.header]
      + [
        Self.row("24.11.2026", "Комиссия за обслуживание", "0", "150"),
        Self.row("2026-11-25 14:30", "SAMPLE SHOP", "0", "1234.5"),
        Self.row("26.11.2026", "Пополнение", "5000", "0"),
      ]
    guard case .parsed(let result) = StatementImporter.parseTable(rows) else {
      Issue.record("not recognised")
      return
    }
    #expect(result.profileID == "alfa-table-v1")
    #expect(result.unparsed.isEmpty)
    #expect(result.operations.count == 3)
    #expect(result.operations[0].amount == (try AmountE4(decimal: -150)))
    #expect(result.operations[0].kind == .bankFee)
    #expect(result.operations[1].amount == (try AmountE4(decimal: Decimal(string: "-1234.5")!)))
    #expect(result.operations[1].moment.minuteOfDay == 14 * 60 + 30)
    #expect(result.operations[2].amount == (try AmountE4(decimal: 5000)))
  }

  @Test func aRowWithBothColumnsFilledIsNotGuessed() {
    let rows = [Self.header, Self.row("24.11.2026", "X", "10", "20")]
    guard case .parsed(let result) = StatementImporter.parseTable(rows) else {
      Issue.record("not recognised")
      return
    }
    #expect(result.operations.isEmpty)
    #expect(result.unparsed.count == 1)
  }

  @Test func anUnknownTableIsReportedWithItsFirstRow() {
    guard case .unknownFormat(let hint) = StatementImporter.parseTable([["a", "b"], ["1", "2"]])
    else {
      Issue.record("expected unknownFormat")
      return
    }
    #expect(hint == ["a", "b"])
  }

  @Test func aWorkbookReadsEndToEnd() {
    let data = Data(base64Encoded: Self.workbook.filter { !$0.isWhitespace }) ?? Data()
    guard case .parsed(let result)? = StatementImporter.parseSpreadsheet(data) else {
      Issue.record("workbook not read")
      return
    }
    #expect(result.profileID == "alfa-table-v1")
    #expect(result.operations.count == 3)
    #expect(result.header.accountNumber == "40817000000000000001")
  }

  @Test func textThatIsNotAWorkbookIsNotOne() {
    #expect(StatementImporter.parseSpreadsheet(Data("a;b\n1;2\n".utf8)) == nil)
  }

  /// Written by Python's zipfile with inline strings: a title row, the header, three rows.
  private static let workbook = """
    UEsDBBQAAAAAADQPjV2zJFANBQEAAAUBAAAPAAAAeGwvd29ya2Jvb2sueG1sPD94bWwgdmVyc2lvbj0iMS4wIiBlbm
    NvZGluZz0iVVRGLTgiPz48d29ya2Jvb2sgeG1sbnM9Imh0dHA6Ly9zY2hlbWFzLm9wZW54bWxmb3JtYXRzLm9yZy9z
    cHJlYWRzaGVldG1sLzIwMDYvbWFpbiIgeG1sbnM6cj0iaHR0cDovL3NjaGVtYXMub3BlbnhtbGZvcm1hdHMub3JnL2
    9mZmljZURvY3VtZW50LzIwMDYvcmVsYXRpb25zaGlwcyI+PHNoZWV0cz48c2hlZXQgbmFtZT0iUyIgc2hlZXRJZD0i
    MSIgcjppZD0icklkMSIvPjwvc2hlZXRzPjwvd29ya2Jvb2s+UEsDBBQAAAAAADQPjV3B8htmywAAAMsAAAAaAAAAeG
    wvX3JlbHMvd29ya2Jvb2sueG1sLnJlbHM8P3htbCB2ZXJzaW9uPSIxLjAiIGVuY29kaW5nPSJVVEYtOCI/PjxSZWxh
    dGlvbnNoaXBzIHhtbG5zPSJodHRwOi8vc2NoZW1hcy5vcGVueG1sZm9ybWF0cy5vcmcvcGFja2FnZS8yMDA2L3JlbG
    F0aW9uc2hpcHMiPjxSZWxhdGlvbnNoaXAgSWQ9InJJZDEiIFR5cGU9IngiIFRhcmdldD0id29ya3NoZWV0cy9zaGVl
    dDEueG1sIi8+PC9SZWxhdGlvbnNoaXBzPlBLAwQUAAAAAAA0D41dW3l6ylgIAABYCAAAGAAAAHhsL3dvcmtzaGVldH
    Mvc2hlZXQxLnhtbDw/eG1sIHZlcnNpb249IjEuMCIgZW5jb2Rpbmc9IlVURi04Ij8+PHdvcmtzaGVldCB4bWxucz0i
    aHR0cDovL3NjaGVtYXMub3BlbnhtbGZvcm1hdHMub3JnL3NwcmVhZHNoZWV0bWwvMjAwNi9tYWluIj48c2hlZXREYX
    RhPjxyb3cgcj0iMSI+PGMgcj0iQTEiIHQ9ImlubGluZVN0ciI+PGlzPjx0PtCS0YvQv9C40YHQutCwINC/0L4g0YHR
    h9GR0YLRgzwvdD48L2lzPjwvYz48L3Jvdz48cm93IHI9IjIiPjxjIHI9IkEyIiB0PSJpbmxpbmVTdHIiPjxpcz48dD
    7QotC40L8g0YHRh9GR0YLQsDwvdD48L2lzPjwvYz48YyByPSJCMiIgdD0iaW5saW5lU3RyIj48aXM+PHQ+0J3QvtC8
    0LXRgCDRgdGH0LXRgtCwPC90PjwvaXM+PC9jPjxjIHI9IkMyIiB0PSJpbmxpbmVTdHIiPjxpcz48dD7QktCw0LvRjt
    GC0LA8L3Q+PC9pcz48L2M+PGMgcj0iRDIiIHQ9ImlubGluZVN0ciI+PGlzPjx0PtCU0LDRgtCwINC+0L/QtdGA0LDR
    htC40Lg8L3Q+PC9pcz48L2M+PGMgcj0iRTIiIHQ9ImlubGluZVN0ciI+PGlzPjx0PtCg0LXRhNC10YDQtdC90YEg0L
    /RgNC+0LLQvtC00LrQuDwvdD48L2lzPjwvYz48YyByPSJGMiIgdD0iaW5saW5lU3RyIj48aXM+PHQ+0J7Qv9C40YHQ
    sNC90LjQtSDQvtC/0LXRgNCw0YbQuNC4PC90PjwvaXM+PC9jPjxjIHI9IkcyIiB0PSJpbmxpbmVTdHIiPjxpcz48dD
    7Qn9GA0LjRhdC+0LQ8L3Q+PC9pcz48L2M+PGMgcj0iSDIiIHQ9ImlubGluZVN0ciI+PGlzPjx0PtCg0LDRgdGF0L7Q
    tDwvdD48L2lzPjwvYz48L3Jvdz48cm93IHI9IjMiPjxjIHI9IkEzIiB0PSJpbmxpbmVTdHIiPjxpcz48dD7QotC10L
    rRg9GJ0LjQuTwvdD48L2lzPjwvYz48YyByPSJCMyIgdD0iaW5saW5lU3RyIj48aXM+PHQ+NDA4MTcwMDAwMDAwMDAw
    MDAwMDE8L3Q+PC9pcz48L2M+PGMgcj0iQzMiIHQ9ImlubGluZVN0ciI+PGlzPjx0PlJVUjwvdD48L2lzPjwvYz48Yy
    ByPSJEMyIgdD0iaW5saW5lU3RyIj48aXM+PHQ+MjQuMTEuMjAyNjwvdD48L2lzPjwvYz48YyByPSJFMyIgdD0iaW5s
    aW5lU3RyIj48aXM+PHQ+UkVGMDAxPC90PjwvaXM+PC9jPjxjIHI9IkYzIiB0PSJpbmxpbmVTdHIiPjxpcz48dD7Qmt
    C+0LzQuNGB0YHQuNGPINC30LAg0L7QsdGB0LvRg9C20LjQstCw0L3QuNC1PC90PjwvaXM+PC9jPjxjIHI9IkczIiB0
    PSJpbmxpbmVTdHIiPjxpcz48dD4wPC90PjwvaXM+PC9jPjxjIHI9IkgzIiB0PSJpbmxpbmVTdHIiPjxpcz48dD4xNT
    A8L3Q+PC9pcz48L2M+PC9yb3c+PHJvdyByPSI0Ij48YyByPSJBNCIgdD0iaW5saW5lU3RyIj48aXM+PHQ+0KLQtdC6
    0YPRidC40Lk8L3Q+PC9pcz48L2M+PGMgcj0iQjQiIHQ9ImlubGluZVN0ciI+PGlzPjx0PjQwODE3MDAwMDAwMDAwMD
    AwMDAxPC90PjwvaXM+PC9jPjxjIHI9IkM0IiB0PSJpbmxpbmVTdHIiPjxpcz48dD5SVVI8L3Q+PC9pcz48L2M+PGMg
    cj0iRDQiIHQ9ImlubGluZVN0ciI+PGlzPjx0PjI1LjExLjIwMjY8L3Q+PC9pcz48L2M+PGMgcj0iRTQiIHQ9ImlubG
    luZVN0ciI+PGlzPjx0PlJFRjAwMjwvdD48L2lzPjwvYz48YyByPSJGNCIgdD0iaW5saW5lU3RyIj48aXM+PHQ+U0FN
    UExFIFNIT1A8L3Q+PC9pcz48L2M+PGMgcj0iRzQiIHQ9ImlubGluZVN0ciI+PGlzPjx0PjA8L3Q+PC9pcz48L2M+PG
    Mgcj0iSDQiIHQ9ImlubGluZVN0ciI+PGlzPjx0PjEgMjM0LDUwPC90PjwvaXM+PC9jPjwvcm93Pjxyb3cgcj0iNSI+
    PGMgcj0iQTUiIHQ9ImlubGluZVN0ciI+PGlzPjx0PtCi0LXQutGD0YnQuNC5PC90PjwvaXM+PC9jPjxjIHI9IkI1Ii
    B0PSJpbmxpbmVTdHIiPjxpcz48dD40MDgxNzAwMDAwMDAwMDAwMDAwMTwvdD48L2lzPjwvYz48YyByPSJDNSIgdD0i
    aW5saW5lU3RyIj48aXM+PHQ+UlVSPC90PjwvaXM+PC9jPjxjIHI9IkQ1IiB0PSJpbmxpbmVTdHIiPjxpcz48dD4yNi
    4xMS4yMDI2PC90PjwvaXM+PC9jPjxjIHI9IkU1IiB0PSJpbmxpbmVTdHIiPjxpcz48dD5SRUYwMDM8L3Q+PC9pcz48
    L2M+PGMgcj0iRjUiIHQ9ImlubGluZVN0ciI+PGlzPjx0PtCf0L7Qv9C+0LvQvdC10L3QuNC1PC90PjwvaXM+PC9jPj
    xjIHI9Ikc1IiB0PSJpbmxpbmVTdHIiPjxpcz48dD41MDAwPC90PjwvaXM+PC9jPjxjIHI9Ikg1IiB0PSJpbmxpbmVT
    dHIiPjxpcz48dD4wPC90PjwvaXM+PC9jPjwvcm93Pjwvc2hlZXREYXRhPjwvd29ya3NoZWV0PlBLAQIUAxQAAAAAAD
    QPjV2zJFANBQEAAAUBAAAPAAAAAAAAAAAAAACAAQAAAAB4bC93b3JrYm9vay54bWxQSwECFAMUAAAAAAA0D41dwfIb
    ZssAAADLAAAAGgAAAAAAAAAAAAAAgAEyAQAAeGwvX3JlbHMvd29ya2Jvb2sueG1sLnJlbHNQSwECFAMUAAAAAAA0D4
    1dW3l6ylgIAABYCAAAGAAAAAAAAAAAAAAAgAE1AgAAeGwvd29ya3NoZWV0cy9zaGVldDEueG1sUEsFBgAAAAADAAMA
    ywAAAMMKAAAAAA==
    """
}
