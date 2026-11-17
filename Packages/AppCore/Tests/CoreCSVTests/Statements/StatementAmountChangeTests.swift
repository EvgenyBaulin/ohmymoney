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
}
