import AppCore
import AppDatabase
import AppKit
import XCTest

@testable import OhMyMoney

/// The questions asked before a new operation is written (`EntrySaveQuestions`): the line at the
/// bottom and the form at the side save through the same code, so one set of drafts gives one
/// list of questions in both. The scenarios run on the fixed clock of `AccountsScenarioDatabaseCase`
/// (noon, 16 September 2026, UTC calendar), so no time zone of the Mac matters.
@MainActor
final class EntrySaveQuestionsTests: AccountsScenarioDatabaseCase {
  private let terms = CreditCardTerms(
    limitE4: AmountE4(whole: 150_000), grace: .statement(day: 5, payDays: 25))

  private func model(
    on account: PaymentMethod, amount: Int64, currency: CurrencyCode = .rub,
    editing: Bool = false
  ) throws -> EntryDraftModel {
    let model = EntryDraftModel(
      references: try XCTUnwrap(environment.references),
      transactions: try XCTUnwrap(environment.transactions), calendar: .utc,
      editsSavedOperation: editing)
    model.reload()
    model.applyDefaults(today: today)
    model.draft.kind = .expense
    model.draft.paymentMethodId = account.id
    model.draft.currency = currency
    model.setTotal(rub(amount))
    model.draft.occurredAt = noon
    return model
  }

  /// Every question the draft has to answer, one after the other, each answered «Записать всё
  /// равно» (the way both save paths go on after it).
  private func asked(
    _ model: EntryDraftModel, _ money: EntrySaveQuestions.Money
  ) -> [EntrySaveQuestions.Kind] {
    var kinds: [EntrySaveQuestions.Kind] = []
    while let question = EntrySaveQuestions.next(
      for: model, environment: environment, money: money, now: Date()), kinds.count < 8
    {
      kinds.append(question.kind)
      switch question.kind {
      case .ahead: model.aheadAnswered = true
      case .repeated: model.repeatConfirmed = true
      case .pause: model.pauseAnswered = true
      case .mileage: model.mileageAnswered = true
      }
    }
    return kinds
  }

  /// What the line says under itself after the draft is written: the limit first.
  private enum Noted: Equatable { case overLimit, minBalance }

  private func noted(_ model: EntryDraftModel, _ money: EntrySaveQuestions.Money) -> [Noted] {
    let notes = SpendNotes.of(model, money: money)
    return (notes.overLimit == nil ? [] : [.overLimit])
      + (notes.belowMinimum == nil ? [] : [.minBalance])
  }

  /// A card with `available` left of its limit, an opening balance and a balance to keep.
  private func card(
    opening: Int64, minimum: Int64?, available: Int64
  ) async throws -> (
    PaymentMethod, EntrySaveQuestions.Money
  ) {
    let account = try await make(
      PaymentMethod(name: "Т-Банк", kind: .card, currency: .rub, credit: terms),
      openings: [.rub: rub(opening)])
    if let minimum {
      var draft = BankConditionsDraft()
      draft.minBalance = "\(minimum)"
      XCTAssertTrue(
        BankConditionsStore.write(
          try draft.conditions(accountId: account.id, cardId: nil, currency: .rub).get(),
          environment))
    }
    let stack = try XCTUnwrap(environment.stack)
    let dataset = try await DatasetRepository(writer: stack.writer).load(version: 0)
    let snapshot = AccountsSnapshot.build(
      dataset: dataset, now: moment, calendar: environment.calendar, rubPerUnit: [:],
      localeIdentifier: "en")
    let now = CreditCardNow(
      availableE4: rub(available), limitE4: rub(150_000), debtE4: rub(150_000 - available))
    return (
      account,
      EntrySaveQuestions.Money(cards: [account.id: now], balances: (snapshot, dataset.bankData))
    )
  }

  func testSpendingPastTheLimitIsNotAskedAboutButNoted() async throws {
    let (account, money) = try await card(opening: 400_000, minimum: nil, available: 5_000)
    let draft = try model(on: account, amount: 7_500)
    XCTAssertEqual(asked(draft, money), [])
    XCTAssertEqual(noted(draft, money), [.overLimit])
    let notes = SpendNotes.of(draft, money: money)
    XCTAssertEqual(notes.overLimit?.over, rub(2_500))
    XCTAssertEqual(notes.lines(environment).count, 1)
  }

  func testSpendingBelowTheKeptBalanceIsNotAskedAboutButNoted() async throws {
    let (account, money) = try await card(opening: 55_000, minimum: 50_000, available: 100_000)
    let draft = try model(on: account, amount: 15_000)
    XCTAssertEqual(asked(draft, money), [])
    XCTAssertEqual(noted(draft, money), [.minBalance])
    let notes = SpendNotes.of(draft, money: money)
    XCTAssertEqual(notes.belowMinimum?.afterE4, rub(40_000))
    XCTAssertEqual(notes.belowMinimum?.minimumE4, rub(50_000))
  }

  func testBothAreNotedLimitFirstAndNothingIsAsked() async throws {
    let (account, money) = try await card(opening: 55_000, minimum: 50_000, available: 5_000)
    let draft = try model(on: account, amount: 15_000)
    XCTAssertEqual(asked(draft, money), [])
    XCTAssertEqual(noted(draft, money), [.overLimit, .minBalance])
    XCTAssertEqual(SpendNotes.of(draft, money: money).lines(environment).count, 2)
  }

  /// The words of both notes exist in both languages and carry the numbers.
  func testTheNotesSayTheNumbersInBothLanguages() async throws {
    let (account, money) = try await card(opening: 55_000, minimum: 50_000, available: 5_000)
    let notes = SpendNotes.of(try model(on: account, amount: 15_000), money: money)
    for choice in [AppLanguage.Choice.russian, .english] {
      let words = AppEnvironment()
      words.language.choice = choice
      let lines = notes.lines(words)
      XCTAssertEqual(lines.count, 2, "\(choice)")
      XCTAssertTrue(lines[0].contains("10"), lines[0])
      XCTAssertTrue(lines[1].contains("40") && lines[1].contains("50"), lines[1])
      for key in ["entry.overLimit.note", "entry.minBalance.note"] {
        XCTAssertNotEqual(words.language(key, table: "Entry"), key, "\(choice) \(key)")
      }
    }
    XCTAssertTrue(EntryLineMessage.spendNotes(notes).isNotice)
    XCTAssertFalse(EntryLineMessage.spendNotes(notes).isError)
  }

  func testNothingToAskWithinTheLimitAndTheBalance() async throws {
    let (account, money) = try await card(opening: 400_000, minimum: 50_000, available: 100_000)
    XCTAssertEqual(asked(try model(on: account, amount: 1_000), money), [])
  }

  func testASavedOperationTheEditorWasNotToldAboutAsksNothing() async throws {
    let (account, money) = try await card(opening: 55_000, minimum: 50_000, available: 5_000)
    let edited = try model(on: account, amount: 15_000, editing: true)
    edited.draft.occurredAt = noon.addingTimeInterval(30 * 86_400)
    XCTAssertEqual(asked(edited, money), [])
  }

  func testSpendingInAnotherCurrencyThanTheCardsAsksNothing() async throws {
    let (account, money) = try await card(opening: 55_000, minimum: 50_000, available: 5_000)
    XCTAssertEqual(asked(try model(on: account, amount: 15_000, currency: .usd), money), [])
  }

  func testAFarDateIsTheOnlyQuestionOverACardPastItsLimit() async throws {
    let (account, money) = try await card(opening: 55_000, minimum: 50_000, available: 5_000)
    let ahead = try model(on: account, amount: 15_000)
    ahead.draft.occurredAt = noon.addingTimeInterval(61 * 86_400)
    XCTAssertEqual(asked(ahead, money), [.ahead])
    let near = try model(on: account, amount: 15_000)
    near.draft.occurredAt = noon.addingTimeInterval(3 * 86_400)
    XCTAssertEqual(asked(near, money), [.ahead], "the card is only noted")
  }

  func testARepeatOfTheLastMinutesIsTheOnlyQuestionOverACardPastItsLimit() async throws {
    let (account, money) = try await card(opening: 400_000, minimum: nil, available: 5_000)
    try spend(7_500, on: account.id, at: noon)
    let again = try model(on: account, amount: 7_500)
    XCTAssertEqual(asked(again, money), [.repeated])
  }

  /// A date after today asks whether it is a record or a plan (0290), from tomorrow to the
  /// edge of what reads as a plan; a refund and an edit have no plan to offer, so they are not
  /// asked until the date is far.
  func testNearbyFutureDatesAskRecordOrPlanForAnExpense() throws {
    let account = PaymentMethod(name: "Synthetic card")
    for days in [1, 60] {
      let draft = try model(on: account, amount: 250)
      draft.draft.occurredAt = environment.calendar.noon(of: today.adding(days: days))
      let question = EntrySaveQuestions.next(
        for: draft, environment: environment, money: .init(), now: noon)
      XCTAssertEqual(question?.kind, .ahead, "\(days) days")
      if case .ahead(let ahead) = question {
        XCTAssertTrue(ahead.canPlan)
        XCTAssertFalse(ahead.isFar(environment))
      }
    }
    let edited = try model(on: account, amount: 250, editing: true)
    edited.draft.occurredAt = environment.calendar.noon(of: today.adding(days: 3))
    XCTAssertNil(
      EntrySaveQuestions.next(
        for: edited, environment: environment, money: .init(), now: noon),
      "a saved operation is not asked about a plan")
  }

  func testAFarDateOfAnExpenseMayStillBecomeAPlan() throws {
    let draft = try model(on: PaymentMethod(name: "Synthetic card"), amount: 250)
    draft.draft.occurredAt = environment.calendar.noon(of: today.adding(days: 61))
    guard
      case .ahead(let ahead) = EntrySaveQuestions.next(
        for: draft, environment: environment, money: .init(), now: noon)
    else { return XCTFail("a far date was not asked about") }
    XCTAssertTrue(ahead.isFar(environment))
    XCTAssertTrue(ahead.canPlan)
  }

  func testEveryKindAndAnEditedDateAskWhenFurtherThanSixtyDaysAway() throws {
    let account = PaymentMethod(name: "Synthetic card")
    for editing in [false, true] {
      for kind in TransactionKind.allCases {
        let draft = try model(on: account, amount: 250, editing: editing)
        draft.draft.kind = kind
        draft.draft.occurredAt = environment.calendar.noon(of: today.adding(days: 61))
        XCTAssertEqual(
          EntrySaveQuestions.next(
            for: draft, environment: environment, money: .init(), now: noon)?.kind, .ahead)
        draft.aheadAnswered = true
        XCTAssertNil(
          EntrySaveQuestions.next(
            for: draft, environment: environment, money: .init(), now: noon))
      }
    }
  }

  func testTodayCorrectsTheFutureDateBeforeSaving() throws {
    let draft = try model(on: PaymentMethod(name: "Synthetic card"), amount: 250)
    draft.draft.occurredAt = environment.calendar.noon(of: today.adding(days: 365))
    draft.useToday(now: noon, today: today)
    XCTAssertEqual(draft.draft.occurredAt, noon)
    XCTAssertNil(
      EntrySaveQuestions.next(
        for: draft, environment: environment, money: .init(), now: noon))
  }

  // MARK: The line and the form, in windows

  /// The same repeat is asked in the line at the bottom and in the form at the side: the repeat
  /// is written first and a sheet comes up over the window after it (0560: the question tells,
  /// it does not hold the record back).
  func testTheLineAndTheFormAskAboutARepeatAlike() async throws {
    for style in [EntryStyle.line, .form] {
      let cafe = CoreKit.Category(kind: .expense, name: "Cafe", quality: .neutral)
      let host = try await EntryHost(opensDetails: false, style: style) { environment in
        try environment.references!.save(cafe)
        var draft = TransactionDraft(
          kind: .expense, occurredAt: Date(), amount: AmountE4(whole: 300), note: "кофе")
        draft.normalizeSinglePart()
        draft.parts[0].categoryId = cafe.id
        _ = try environment.transactions!.save(try draft.materialize())
      }
      defer { host.close() }
      if style == .line {
        try host.type("кофе 300", into: try host.line())
        host.pressReturn()
      } else {
        let prompt = host.environment.language("entry.quick.prompt", table: "Entry")
        let quick = try host.field(prompt: prompt)
        try host.type("кофе 300", into: quick)
        host.pressReturn()
        host.pressReturn()
      }
      XCTAssertTrue(
        host.settle(until: { host.window.attachedSheet != nil }), "\(style): no question")
      XCTAssertEqual(try host.transactions.count(), 2, "\(style): written before the question")
    }
  }

  func testUnnamedReturnSkipsPurchaseAndCategoryQuestionsAndSavesFirst() async throws {
    let account = try await make(PaymentMethod(name: "Synthetic cash", kind: .cash))
    let parser = InputLineParser(vocabulary: .init(), calendar: .utc)
    for line in ["вернули 432 за кофе", "refunded 432 for coffee"] {
      let draft = try model(on: account, amount: 432)
      let reading = parser.read(line, today: today)
      draft.apply(reading, amount: rub(432), today: today, text: line)
      XCTAssertTrue(draft.lineHasUnclearReturn)
      XCTAssertFalse(draft.needsRefundPurchase)
      XCTAssertNil(draft.gapToAsk())
      XCTAssertNil(draft.saveRefusalKey)
      let written = try XCTUnwrap(
        EntrySave.write(draft, environment: environment, store: store))
      let saved = try XCTUnwrap(try environment.transactions?.entry(id: written.entry.id))
      XCTAssertEqual(saved.transaction.kind, .refund)
      XCTAssertEqual(saved.transaction.amountE4, rub(432))
      XCTAssertEqual(saved.transaction.note, reading.parsed.note)
      let question = ReturnQuestion.afterSaving(saved, unclearReturn: draft.lineHasUnclearReturn)
      XCTAssertEqual(question?.id, saved.id, "the question refers to the row already saved")
      XCTAssertNil(ReturnQuestion.afterSaving(saved, unclearReturn: false))
      draft.reset()
      XCTAssertFalse(draft.lineHasUnclearReturn)
    }
  }

  func testRemovingTheReturnWordsTakesBackTheUnclearFlag() throws {
    let draft = try model(on: PaymentMethod(name: "Synthetic cash"), amount: 432)
    let parser = InputLineParser(vocabulary: .init(), calendar: .utc)
    draft.apply(parser.read("вернули 432 за кофе", today: today), amount: rub(432), today: today)
    XCTAssertTrue(draft.lineHasUnclearReturn)
    draft.apply(parser.read("coffee 432", today: today), amount: rub(432), today: today)
    XCTAssertFalse(draft.lineHasUnclearReturn)
  }

  func testUnnamedReturnIsAlreadySavedWhenItsQuestionAppears() async throws {
    for line in ["вернули 432 за кофе", "refunded 432 for coffee"] {
      let host = try await EntryHost(opensDetails: false)
      defer { host.close() }
      try host.type(line, into: try host.line())
      host.pressReturn()
      XCTAssertTrue(host.settle(until: { host.window.attachedSheet != nil }))
      let saved = try host.transactions.recentEntries(limit: 5)
      XCTAssertEqual(saved.count, 1, "the question never holds the save")
      XCTAssertEqual(saved.first?.transaction.kind, .refund)
      XCTAssertEqual(saved.first?.transaction.amountE4, rub(432))
      XCTAssertEqual(saved.first?.transaction.note, line.hasPrefix("вернули") ? "кофе" : "coffee")
    }
  }

  func testFutureDateReviewDoesNotBlockTheWriteAndPlanReplacementIsAtomic() async throws {
    let account = try await make(PaymentMethod(name: "Synthetic cash"), openings: [.rub: rub(1000)])
    let draft = try model(on: account, amount: 250)
    draft.draft.occurredAt = environment.calendar.noon(of: today.adding(days: 365))
    XCTAssertNil(
      EntrySaveQuestions.next(
        for: draft, environment: environment, money: .init(), now: Date(),
        includeRecordReviews: false))
    let question = try XCTUnwrap(
      EntrySaveQuestions.next(
        for: draft, environment: environment, money: .init(), now: Date()))
    guard case .ahead(let ahead) = question else { return XCTFail("missing year review") }
    let written = try XCTUnwrap(EntrySave.write(draft, environment: environment, store: store))
    XCTAssertNotNil(try environment.transactions?.entry(id: written.entry.id))
    let review = RecordedInputReview(
      entry: written.entry, draft: TransactionDraft(entry: written.entry), tree: draft.categoryTree)
    XCTAssertTrue(store.apply(review.planChange(ahead, environment: environment)))
    XCTAssertEqual(try environment.planning?.book().scheduled.count, 1)
    XCTAssertTrue(
      try environment.transactions?.entry(id: written.entry.id)?.transaction.isDeleted == true)
    store.undo()
    XCTAssertEqual(try environment.planning?.book().scheduled.count, 0)
    XCTAssertFalse(
      try XCTUnwrap(environment.transactions?.entry(id: written.entry.id)).transaction.isDeleted)
  }

  func testTodayAfterRecordingKeepsTheSameOperationAndAmount() async throws {
    let account = try await make(PaymentMethod(name: "Synthetic cash"), openings: [.rub: rub(1000)])
    let draft = try model(on: account, amount: 250)
    draft.draft.occurredAt = environment.calendar.noon(of: today.adding(days: 365))
    let written = try XCTUnwrap(EntrySave.write(draft, environment: environment, store: store))
    let review = RecordedInputReview(
      entry: written.entry, draft: TransactionDraft(entry: written.entry), tree: draft.categoryTree)
    let changed = try review.entryToday(environment: environment)
    XCTAssertEqual(changed.id, written.entry.id)
    XCTAssertEqual(changed.transaction.amountE4, rub(250))
    XCTAssertEqual(changed.transaction.createdAt, written.entry.transaction.createdAt)
    XCTAssertEqual(environment.calendar.day(of: changed.transaction), today)
  }

  func testBackdatedBatchDoesNotAskAboutOtherDays() async throws {
    let account = try await make(PaymentMethod(name: "Synthetic cash"), openings: [.rub: rub(1000)])
    let first = try model(on: account, amount: 120)
    first.draft.occurredAt = environment.calendar.noon(of: today.adding(days: -1))
    _ = try XCTUnwrap(EntrySave.write(first, environment: environment, store: store))
    let next = try model(on: account, amount: 120)
    next.draft.occurredAt = environment.calendar.noon(of: today.adding(days: -2))
    XCTAssertNil(next.repeatedOperation())
    next.draft.occurredAt = first.draft.occurredAt
    XCTAssertNotNil(next.repeatedOperation())
    XCTAssertNil(
      EntrySaveQuestions.next(
        for: next, environment: environment, money: .init(), now: Date(),
        includeRecordReviews: false))
  }

}
