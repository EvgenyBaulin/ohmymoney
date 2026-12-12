import CoreCSV
import CoreKit
import Testing

@Suite("Amount changes in statement merges")
struct StatementAmountChangeTests {
  private let day = DateOnly(year: 2026, month: 11, day: 5)

  @Test func changedAmountsAreAvailableForThePreview() throws {
    let manual = StatementManualEntry(id: "sample", day: day, amount: AmountE4(whole: -12_000))
    let bank = ImportedOperation(
      profileID: "sample", sourceIndex: 0, moment: StatementMoment(day: day),
      amount: AmountE4(whole: -12_040), description: "Synthetic purchase")
    let change = try #require(StatementAmountChange(manual: manual, bank: bank))
    #expect(change.before == AmountE4(whole: 12_000))
    #expect(change.after == AmountE4(whole: 12_040))
  }

  @Test func equalAmountsNeedNoChangeLabel() {
    let manual = StatementManualEntry(id: "sample", day: day, amount: AmountE4(whole: -250))
    let bank = ImportedOperation(
      profileID: "sample", sourceIndex: 0, moment: StatementMoment(day: day),
      amount: AmountE4(whole: -250), description: "Synthetic purchase")
    #expect(StatementAmountChange(manual: manual, bank: bank) == nil)
  }

  @Test func decliningAMergeKeepsTheBankRowAndLeavesOtherChangesAlone() {
    let bank = ImportedOperation(
      profileID: "sample", sourceIndex: 0, moment: StatementMoment(day: day),
      amount: AmountE4(whole: -12_000), description: "Synthetic purchase")
    let rows = [
      StatementPreviewRow(
        index: 0, operation: bank, disposition: .manualMerge(entryID: "manual"),
        isOwnTransfer: false),
      StatementPreviewRow(
        index: 1, operation: bank, disposition: .statusUpgrade(existingID: "held"),
        isOwnTransfer: false),
    ]
    let preview = StatementPreview(
      profileID: "sample", header: StatementHeader(), rows: rows,
      declined: [], unparsed: [], checks: [], usedLegacyEncoding: false)
    let declined = preview.decliningManualMerges(at: [0, 1])
    #expect(declined.rows[0].disposition == .new)
    #expect(declined.rows[0].operation == bank)
    #expect(declined.rows[0].startsTicked)
    #expect(declined.rows[1] == rows[1])
    #expect(preview.rows == rows)
    #expect(preview.decliningManualMerges(at: []).rows == rows)
  }
}
