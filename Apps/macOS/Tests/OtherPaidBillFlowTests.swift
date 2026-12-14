import AppCore
import AppDatabase
import XCTest

@testable import OhMyMoney

@MainActor
final class OtherPaidBillFlowTests: DebtsScenarioCase {
  func testAnotherPersonPaidDinnerAndRepaymentDoesNotSpendItTwice() async throws {
    let payer = Person(name: "Alex")
    let guest = Person(name: "Sam")
    let references = try XCTUnwrap(environment.references)
    try references.save(payer)
    try references.save(guest)
    let model = EntryDraftModel(
      references: references, transactions: environment.transactions, calendar: calendar)
    model.reload()
    model.setTotal(money(6000))
    model.draft.occurredAt = noon(today.adding(days: -1))
    model.draft.parts[0].categoryId = home.id
    model.chooseBillPayer(payer.id, participants: [guest.id])
    XCTAssertFalse(model.needsCharge)
    XCTAssertNil(model.saveRefusalKey)
    let written = try XCTUnwrap(EntrySave.write(model, environment: environment, store: store))
    let debt = try XCTUnwrap(written.openedCredit?.debt)
    try await show()
    XCTAssertEqual(written.entry.transaction.amountE4, money(2000))
    XCTAssertEqual(calendar.day(of: written.entry.transaction), today.adding(days: -1))
    XCTAssertEqual(try balance(debt.id), money(2000))
    XCTAssertEqual(try snapshot.planning.spentWithoutGoals, money(2000))
    let opening = try XCTUnwrap(try journal(debt.id).first)
    XCTAssertEqual(opening.fullAmountE4, money(6000))
    XCTAssertEqual(opening.transactionId, written.entry.id)
    XCTAssertTrue(
      actions.pay(
        debt, amount: money(2000), on: noon(today), paymentMethodId: card.id))
    try await show()
    XCTAssertEqual(try balance(debt.id), .zero)
    XCTAssertEqual(try snapshot.planning.spentWithoutGoals, money(2000))
    store.undo()
    store.undo()
    XCTAssertTrue(try entries().isEmpty)
    XCTAssertTrue(try debts().isEmpty)
  }

  func testTheTypedPayerCanBeRemovedWithoutLeavingADebtChoice() throws {
    let payer = Person(name: "Alex")
    let guest = Person(name: "Sam")
    let model = EntryDraftModel(references: nil, transactions: nil, calendar: .utc)
    model.people = [payer, guest]
    let parser = InputLineParser(
      vocabulary: ParserVocabulary(people: [
        .init(id: payer.id, name: payer.name), .init(id: guest.id, name: guest.name),
      ]), calendar: .utc)
    model.apply(
      parser.read("dinner 6000 paid by Alex evenly with Sam", today: today),
      amount: money(6000), today: today, whileTyping: true)
    XCTAssertEqual(model.billPayerId, payer.id)
    XCTAssertEqual(model.otherPaidRecording?.draft.amount, money(2000))
    model.apply(
      parser.read("dinner 6000", today: today),
      amount: money(6000), today: today, whileTyping: true)
    XCTAssertNil(model.billPayerId)
    XCTAssertNil(model.otherPaidRecording)
  }
  func testChangingAFarBillToTodayMovesItsDebtOpeningInTheSameWrite() async throws {
    let payer = Person(name: "Alex")
    let references = try XCTUnwrap(environment.references)
    try references.save(payer)
    let model = EntryDraftModel(
      references: references, transactions: environment.transactions, calendar: calendar)
    model.reload()
    model.setTotal(money(6000))
    model.draft.occurredAt = noon(today.adding(days: 365))
    model.chooseBillPayer(payer.id, participants: [])
    let written = try XCTUnwrap(EntrySave.write(model, environment: environment, store: store))
    let debt = try XCTUnwrap(written.openedCredit?.debt)
    let review = RecordedInputReview(
      entry: written.entry, draft: TransactionDraft(entry: written.entry), tree: model.categoryTree)
    XCTAssertTrue(store.apply(try review.todayChange(environment: environment)))
    XCTAssertEqual(try journal(debt.id).first?.date, today)
    XCTAssertEqual(try entries().count, 1)
    XCTAssertEqual(try entries().first.map { calendar.day(of: $0.transaction) }, today)
    store.undo()
    XCTAssertEqual(try journal(debt.id).first?.date, today.adding(days: 365))
  }

}
