import AppCore
import AppDatabase
import XCTest

@testable import OhMyMoney

private actor FakeInputHinter: InputHinter {
  nonisolated let availability: QuestionModelAvailability
  nonisolated let supportsLanguage: Bool
  private let answer: InputHints?
  private let waits: Bool
  private var continuation: CheckedContinuation<InputHints?, Never>?
  private(set) var calls = 0

  init(
    answer: InputHints? = nil, availability: QuestionModelAvailability = .available,
    supportsLanguage: Bool = true, waits: Bool = false
  ) {
    self.answer = answer
    self.availability = availability
    self.supportsLanguage = supportsLanguage
    self.waits = waits
  }

  nonisolated func supportsLocale(_ locale: Locale) -> Bool { supportsLanguage }

  func hints(for line: String, vocabulary: InputHintVocabulary) async -> InputHints? {
    calls += 1
    if waits { return await withCheckedContinuation { continuation = $0 } }
    return answer
  }

  func finish() {
    continuation?.resume(returning: answer)
    continuation = nil
  }
}

@MainActor
final class AppleInputHintsTests: XCTestCase {
  private let account = UUID()
  private let card = UUID()
  private let category = UUID()
  private let place = UUID()
  private let person = UUID()
  private let today = DateOnly(year: 2026, month: 11, day: 29)

  private var book: InputHintVocabulary {
    .init(
      parser: .init(
        people: [.init(id: person, name: "Alex")], places: [.init(id: place, name: "Moonbun")],
        paymentMethods: [.init(id: account, name: "Everyday")],
        cards: [.init(entry: .init(id: card, name: "Blue"), accountId: account)]),
      categories: [.init(id: category, name: "Food")])
  }

  private func model() -> EntryDraftModel {
    let model = EntryDraftModel(references: nil, transactions: nil, calendar: .utc)
    model.assisted = false
    model.draft.amount = AmountE4(whole: 25)
    model.draft.normalizeSinglePart()
    model.categories = [.init(id: category, kind: .expense, name: "Food", quality: .neutral)]
    return model
  }

  private var parsed: ParsedInput { ParsedInput(amount: 25, currency: .rub, note: "coffee") }

  private func waitUntil(_ condition: () async -> Bool) async throws {
    let clock = ContinuousClock()
    let deadline = clock.now.advanced(by: .seconds(2))
    while !(await condition()) {
      guard clock.now < deadline else { XCTFail("Condition did not become true"); return }
      try await Task.sleep(for: .milliseconds(5))
    }
  }

  func testHintShowsMarkerAndManualEditRemovesIt() async throws {
    let hinter = FakeInputHinter(answer: .init(categoryId: category))
    let run = InputHintRun(hinter: hinter)
    let model = model()
    let before = model.draft
    run.schedule(
      line: "coffee 25", parsed: parsed, vocabulary: book, enabled: true, debounce: .zero
    ) {
      model.applyAppleHints($0, requestedDraft: before)
    }
    try await waitUntil { model.appleHintedFields.contains(.category) }
    XCTAssertEqual(model.draft.parts[0].categoryId, category)
    XCTAssertEqual(model.draftForSaving.parts[0].categoryId, category)
    model.setCategory(nil, forPartAt: 0)
    XCTAssertFalse(model.appleHintedFields.contains(.category))
    run.cancel()
  }

  func testAllHintedFieldsSurviveTheSecondReadingAndSaveAsShown() async throws {
    let hinter = FakeInputHinter(
      answer: .init(
        accountId: account, paymentMethodId: card, categoryId: category, merchant: "Moonbun",
        forWhomPersonId: person))
    let run = InputHintRun(hinter: hinter)
    let model = model()
    model.people = [.init(id: person, name: "Alex")]
    model.places = [.init(id: place, name: "Moonbun")]
    model.paymentMethods = [.init(id: account, name: "Everyday")]
    model.readsCards = { ([PaymentCard(id: self.card, accountId: self.account, name: "Blue")], []) }
    model.reload()
    model.apply(parsed, amount: AmountE4(whole: 25), today: today)
    let before = model.draft
    run.schedule(
      line: "coffee 25 Everyday Blue Moonbun Alex", parsed: parsed, vocabulary: book, enabled: true,
      debounce: .zero
    ) {
      model.applyAppleHints($0, requestedDraft: before)
    }
    try await waitUntil { model.appleHintedFields == Set(InputHintField.allCases) }
    let preview = model.draftForSaving
    XCTAssertEqual(preview.amount, before.amount)
    XCTAssertEqual(preview.currency, before.currency)
    XCTAssertEqual(preview.kind, before.kind)
    XCTAssertEqual(preview.note, before.note)
    model.prepareForPanel(today: today)
    model.apply(parsed, amount: AmountE4(whole: 25), today: today)
    XCTAssertEqual(model.appleHintedFields, Set(InputHintField.allCases))
    let saved = try model.draftForSaving.materialize(timeZone: CalendarContext.utc.timeZone)
    XCTAssertEqual(saved.transaction.paymentMethodId, preview.paymentMethodId)
    XCTAssertEqual(saved.transaction.cardId, preview.cardId)
    XCTAssertEqual(saved.transaction.placeId, preview.placeId)
    XCTAssertEqual(saved.parts.first?.categoryId, preview.parts.first?.categoryId)
    XCTAssertEqual(saved.parts.first?.forPersonId, preview.parts.first?.forPersonId)
    run.cancel()
  }

  func testUnmentionedHintsKeepTheDefaultCardInPreview() async throws {
    let hinter = FakeInputHinter(
      answer: .init(
        accountId: account, paymentMethodId: card, merchant: "Moonbun", forWhomPersonId: person))
    let run = InputHintRun(hinter: hinter)
    let model = model()
    model.draft.paymentMethodId = UUID()
    model.draft.cardId = UUID()
    let before = model.draft
    run.schedule(
      line: "coffee 300", parsed: ParsedInput(amount: 300), vocabulary: book,
      enabled: true, debounce: .zero
    ) {
      model.applyAppleHints($0, requestedDraft: before)
    }
    try await waitUntil { !run.isPending }
    XCTAssertEqual(model.draft, before)
    XCTAssertTrue(model.appleHintedFields.isEmpty)
    run.cancel()
  }

  func testParsedFieldsAreNeverReplaced() async throws {
    let hinter = FakeInputHinter(answer: .init(accountId: account, merchant: "Moonbun"))
    let run = InputHintRun(hinter: hinter)
    let model = model()
    var parsed = parsed
    let ownAccount = UUID()
    let ownPlace = UUID()
    parsed.paymentMethodId = ownAccount
    parsed.placeId = ownPlace
    model.apply(parsed, amount: AmountE4(whole: 25), today: today)
    let before = model.draft
    var received = false
    run.schedule(
      line: "coffee 25", parsed: parsed, vocabulary: book, enabled: true, debounce: .zero
    ) {
      model.applyAppleHints($0, requestedDraft: before)
      received = true
    }
    try await waitUntil { received }
    XCTAssertEqual(model.draft.paymentMethodId, ownAccount)
    XCTAssertEqual(model.draft.placeId, ownPlace)
    XCTAssertTrue(model.appleHintedFields.isEmpty)
    run.cancel()
  }

  func testDisabledUnavailableAndUnsupportedLanguageNeverCallHinter() async {
    for (enabled, availability, supportsLanguage) in [
      (false, QuestionModelAvailability.available, true),
      (true, .notEnabled, true), (true, .deviceNotEligible, true),
      (true, .notReady, true), (true, .unsupported, true), (true, .available, false),
    ] {
      let hinter = FakeInputHinter(availability: availability, supportsLanguage: supportsLanguage)
      let run = InputHintRun(hinter: hinter)
      run.schedule(line: "coffee 25", parsed: parsed, vocabulary: book, enabled: enabled) { _ in
        XCTFail("A disabled or unavailable hinter must not deliver hints")
      }
      XCTAssertFalse(run.isPending)
      let calls = await hinter.calls
      XCTAssertEqual(calls, 0)
    }
    XCTAssertEqual(InputHintRun.locale(for: "кофе 25").language.languageCode?.identifier, "ru")
    XCTAssertEqual(InputHintRun.locale(for: "coffee 25").language.languageCode?.identifier, "en")
  }

  func testCompleteParseDoesNotCallHinter() async {
    let hinter = FakeInputHinter()
    let run = InputHintRun(hinter: hinter)
    var parsed = ParsedInput(
      amount: 25, categoryId: category, forWhom: .other, personId: person, placeId: place,
      paymentMethodId: account, cardId: card)
    parsed.note = "coffee"
    run.schedule(line: "coffee 25", parsed: parsed, vocabulary: book, enabled: true) { _ in
      XCTFail("There are no gaps")
    }
    XCTAssertFalse(run.isPending)
    let calls = await hinter.calls
    XCTAssertEqual(calls, 0)
  }

  func testManualChoiceDuringInferenceStaysAndHasNoMarker() async throws {
    let hinter = FakeInputHinter(answer: .init(categoryId: category), waits: true)
    let run = InputHintRun(hinter: hinter)
    let model = model()
    let before = model.draft
    run.schedule(
      line: "coffee 25", parsed: parsed, vocabulary: book, enabled: true, debounce: .zero
    ) {
      model.applyAppleHints($0, requestedDraft: before)
    }
    try await waitUntil { await hinter.calls == 1 }
    model.setCategory(category, forPartAt: 0)
    await hinter.finish()
    try await waitUntil { !run.isPending }
    XCTAssertEqual(model.draft.parts[0].categoryId, category)
    XCTAssertTrue(model.appleHintedFields.isEmpty)
    run.cancel()
  }

  func testSavingDoesNotWaitForSlowHinterAndLateAnswerIsDiscarded() async throws {
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    let repository = TransactionRepository(writer: stack.writer)
    let hinter = FakeInputHinter(answer: .init(categoryId: category), waits: true)
    let run = InputHintRun(hinter: hinter)
    let model = model()
    let before = model.draft
    var delivered = false
    run.schedule(
      line: "coffee 25", parsed: parsed, vocabulary: book, enabled: true, debounce: .zero
    ) {
      model.applyAppleHints($0, requestedDraft: before)
      delivered = true
    }
    try await waitUntil { await hinter.calls == 1 }
    // The production save cancels synchronously, then writes the draft already on screen.
    run.cancel()
    let entry = try repository.save(
      model.draftForSaving.materialize(timeZone: CalendarContext.utc.timeZone))
    XCTAssertEqual(try repository.entries(ids: [entry.transaction.id]).count, 1)
    XCTAssertFalse(delivered)
    XCTAssertNil(entry.parts.first?.categoryId)
    await hinter.finish()
    await Task.yield()
    XCTAssertFalse(delivered)
  }

  func testTimeoutAndNewLineDiscardLateReplies() async throws {
    let hinter = FakeInputHinter(answer: .init(categoryId: category), waits: true)
    let run = InputHintRun(hinter: hinter)
    var delivered = false
    run.schedule(
      line: "coffee 25", parsed: parsed, vocabulary: book, enabled: true,
      debounce: .zero, timeout: .milliseconds(5)
    ) { _ in delivered = true }
    try await waitUntil { await hinter.calls == 1 }
    try await waitUntil { !run.isPending }
    await hinter.finish()
    await Task.yield()
    XCTAssertFalse(delivered)
    run.cancel()
  }

  func testDebounceCancelsPreviousLineBeforeInference() async throws {
    let hinter = FakeInputHinter()
    let run = InputHintRun(hinter: hinter)
    run.schedule(
      line: "coffee 2", parsed: parsed, vocabulary: book, enabled: true, debounce: .seconds(30)
    ) { _ in XCTFail("An obsolete line must not deliver hints") }
    run.schedule(
      line: "coffee 25", parsed: parsed, vocabulary: book, enabled: true, debounce: .zero
    ) {
      _ in
    }
    try await waitUntil { await hinter.calls == 1 }
    run.cancel()
    let calls = await hinter.calls
    XCTAssertEqual(calls, 1)
  }

  func testAvailabilityMessagesAndEditedHintsRetraction() {
    XCTAssertEqual(
      EntrySettingsView.appleHintsAvailabilityKey(.notEnabled, supportsLanguage: true),
      "settings.entry.appleHints.enable")
    XCTAssertNil(EntrySettingsView.appleHintsAvailabilityKey(.available, supportsLanguage: true))
    let model = model()
    let before = model.draft
    let merged = InputHintMerge(
      parsed, line: "coffee 25", hints: .init(categoryId: category), vocabulary: book)
    model.applyAppleHints(merged, requestedDraft: before)
    model.clearAppleHints(retract: true)
    XCTAssertNil(model.draft.parts[0].categoryId)
    model.applyAppleHints(merged, requestedDraft: model.draft)
    let manual = UUID()
    model.setCategory(manual, forPartAt: 0)
    model.clearAppleHints(retract: true)
    XCTAssertEqual(model.draft.parts[0].categoryId, manual)
  }
}
