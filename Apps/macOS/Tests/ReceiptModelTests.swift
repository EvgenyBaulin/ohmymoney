import AppCore
import AppDatabase
import CoreImage
import CoreImage.CIFilterBuiltins
import XCTest

@testable import OhMyMoney

/// «Чек по QR» against a real database: the proposal for a receipt, the write, one ⌘Z back.
/// Synthetic operations only.
@MainActor
final class ReceiptModelTests: XCTestCase {
  private var environment: AppEnvironment!
  private var store: TransactionsStore!
  private var directory: URL!
  private var dataDirectoryBefore: String?
  private var dataset: Dataset?
  private var unknown: CoreKit.Category!

  override func setUp() async throws {
    dataDirectoryBefore = ProcessInfo.processInfo.environment["OHMYMONEY_DATA_DIR"]
    directory = FileManager.default.temporaryDirectory
      .appendingPathComponent("ohmymoney-receipt-\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    setenv("OHMYMONEY_DATA_DIR", directory.path, 1)
    environment = AppEnvironment()
    await environment.start(preparing: {
      try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    })
    store = TransactionsStore()
    store.attach(
      try XCTUnwrap(environment.transactions), references: environment.references,
      planning: environment.planning, spending: environment.spendingRules,
      year: environment.yearPlan, subscriptions: environment.subscriptionBooks,
      savedViews: environment.savedViews, imports: environment.statementImports)
    // The starter categories already carry the system «Не помню» (one per role and kind).
    unknown = try XCTUnwrap(
      try environment.references?.category(systemRole: .unknown, kind: .expense))
  }

  override func tearDown() async throws {
    if let environment { await environment.close() }
    if let dataDirectoryBefore {
      setenv("OHMYMONEY_DATA_DIR", dataDirectoryBefore, 1)
    } else {
      unsetenv("OHMYMONEY_DATA_DIR")
    }
    if let directory { try? FileManager.default.removeItem(at: directory) }
  }

  // MARK: Helpers

  private func reload() async throws {
    dataset = try await DatasetRepository(writer: try XCTUnwrap(environment.stack).writer)
      .load(version: 1)
  }

  private func model() async throws -> ReceiptModel {
    try await reload()
    return ReceiptModel(
      environment: environment, store: store, dataset: { [unowned self] in self.dataset })
  }

  /// A purchase of `rubles` on `day` of October 2026 at `hour`:00 Moscow time, noted `note`.
  @discardableResult
  private func purchase(
    _ note: String, rubles: Decimal, day: Int, hour: Int = 12
  ) throws
    -> TransactionEntry
  {
    let amount = try AmountE4(decimal: rubles)
    let id = UUID()
    let moment = CalendarContext.moscow.moment(
      DateOnly(year: 2026, month: 10, day: day), hour: hour, minute: 0)
    let entry = TransactionEntry(
      transaction: CoreKit.Transaction(
        id: id, kind: .expense, occurredAt: moment, amountE4: amount, note: note,
        timeZoneId: nil),
      parts: [
        TransactionPart(
          transactionId: id, categoryId: unknown.id, categorySource: .manual, amountE4: amount)
      ])
    XCTAssertTrue(store.save(entry))
    return entry
  }

  private func live() throws -> [TransactionEntry] {
    let repository = try XCTUnwrap(environment.transactions)
    return try repository.entries(
      from: Date(timeIntervalSince1970: 0), to: Date(timeIntervalSinceNow: 86_400 * 3_650)
    ).filter { !$0.transaction.isDeleted }
  }

  // MARK: Tests

  func testASameSumOperationGetsTheTimeOfTheReceiptAndOneUndoTakesItBack() async throws {
    let coffee = try purchase("Кофе", rubles: 250, day: 29)
    try purchase("Хлеб", rubles: 40, day: 29)
    let model = try await model()
    model.read(payload: "t=20261029T183245&s=250.00&n=1")
    XCTAssertEqual(model.stage, .found)
    XCTAssertTrue(model.isSupplementing)
    XCTAssertEqual(model.chosenId, coffee.id)
    XCTAssertEqual(model.title(of: coffee.id), "Кофе")
    XCTAssertTrue(model.question(for: coffee.id).contains("Кофе"))
    XCTAssertTrue(model.question(for: coffee.id).contains("18:32"))

    XCTAssertTrue(model.confirm())
    XCTAssertEqual(model.stage, .done(.timeAdded("18:32")))
    let written = try XCTUnwrap(live().first { $0.id == coffee.id })
    let zone = CalendarContext.moscow
    XCTAssertEqual(zone.timeOfDay(written.transaction.occurredAt), TimeOfDay(hour: 18, minute: 32))
    XCTAssertEqual(
      zone.day(of: written.transaction.occurredAt), DateOnly(year: 2026, month: 10, day: 29))
    XCTAssertEqual(try live().count, 2, "nothing was added")

    store.undo()
    let back = try XCTUnwrap(live().first { $0.id == coffee.id })
    XCTAssertEqual(back.transaction.occurredAt, coffee.transaction.occurredAt)
  }

  func testTheNeighbouringDayCountsAndSeveralOperationsCanBeChosenFrom() async throws {
    let near = try purchase("Вчера", rubles: 99.5, day: 28)
    let other = try purchase("Сегодня", rubles: 99.5, day: 29)
    let model = try await model()
    model.read(payload: "t=20261029T1000&s=99,50&n=1")
    XCTAssertEqual(model.choices.map(\.id), [other.id, near.id])
    model.chosenId = near.id
    XCTAssertTrue(model.confirm())
    let written = try XCTUnwrap(live().first { $0.id == near.id })
    // The receipt's 10:00 on the 29th goes to the operation of the 28th: its day moves with it.
    XCTAssertEqual(
      CalendarContext.moscow.day(of: written.transaction.occurredAt),
      DateOnly(year: 2026, month: 10, day: 29))
  }

  /// A tip makes the owner's sum differ from the receipt's: the operation is offered, never
  /// chosen for the owner, and once picked it gets the time like an exact match.
  func testANearSumIsOfferedAndTakenOnlyWhenPicked() async throws {
    let dinner = try purchase("Ужин", rubles: 1_300, day: 29, hour: 19)
    let model = try await model()
    model.read(payload: "t=20261029T183245&s=1250.00&n=1")
    XCTAssertFalse(model.isSupplementing, "not taken for the receipt's own")
    XCTAssertEqual(model.similar.map(\.id), [dinner.id])
    XCTAssertNil(model.chosenId)

    model.useSimilar(dinner.id)
    XCTAssertTrue(model.isSupplementing)
    XCTAssertEqual(model.chosenId, dinner.id)
    XCTAssertTrue(model.confirm())
    let written = try XCTUnwrap(live().first { $0.id == dinner.id })
    XCTAssertEqual(
      CalendarContext.moscow.timeOfDay(written.transaction.occurredAt),
      TimeOfDay(hour: 18, minute: 32))
    XCTAssertEqual(
      written.transaction.amountE4, dinner.transaction.amountE4, "the sum is the owner's")
  }

  func testNothingFittingGivesANewOperationWithTheReceiptsFacts() async throws {
    try purchase("Другая сумма", rubles: 251, day: 29)
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=250.00&n=1")
    XCTAssertFalse(model.isSupplementing)
    XCTAssertTrue(model.canCreate)
    XCTAssertTrue(model.newOperationText.contains("18:32"))
    XCTAssertTrue(model.confirm())
    XCTAssertEqual(model.stage, .done(.created))
    let all = try live()
    XCTAssertEqual(all.count, 2)
    let made = try XCTUnwrap(all.first { $0.transaction.note == nil })
    XCTAssertEqual(made.transaction.amountE4.raw, 2_500_000)
    XCTAssertEqual(made.transaction.kind, .expense)
    XCTAssertEqual(made.parts.first?.categoryId, unknown.id)
    XCTAssertEqual(
      environment.calendar.timeOfDay(made.transaction.occurredAt),
      TimeOfDay(hour: 18, minute: 32))
    store.undo()
    XCTAssertEqual(try live().count, 1)
  }

  // MARK: Splitting a receipt by categories

  /// Two live expense categories of the starter set, for the lines of a split.
  private func twoCategories(_ model: ReceiptModel) throws -> (UUID, UUID) {
    let ids = model.splitCategories.map(\.id)
    XCTAssertGreaterThanOrEqual(ids.count, 2)
    return (ids[0], ids[1])
  }

  /// A receipt of 6,000 split by hand — 4,000 and 2,000 — is one operation of two parts, written
  /// in one step of ⌘Z; what the lines leave goes to «Не помню» (nothing left here).
  func testAReceiptSplitByHandIsOneOperationOfSeveralPartsAndOneUndo() async throws {
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=6000.00&n=1")
    let (food, gift) = try twoCategories(model)
    model.addSplitLine(category: food, amount: AmountE4(whole: 4_000))
    model.addSplitLine(category: gift, amount: AmountE4(whole: 2_000))
    XCTAssertEqual(model.splitRemainder, .zero)
    XCTAssertTrue(model.canCreate)

    XCTAssertTrue(model.confirm())
    let made = try XCTUnwrap(live().first)
    XCTAssertEqual(made.transaction.amountE4, AmountE4(whole: 6_000))
    XCTAssertEqual(
      Dictionary(uniqueKeysWithValues: made.parts.map { ($0.categoryId, $0.amountE4) }),
      [food: AmountE4(whole: 4_000), gift: AmountE4(whole: 2_000)])
    XCTAssertTrue(made.parts.allSatisfy { $0.categorySource == .manual })
    store.undo()
    XCTAssertTrue(try live().isEmpty, "one ⌘Z takes the whole operation back")
  }

  /// Lines that leave something of the receipt put the rest on «Не помню»; a category named
  /// twice is one part.
  func testWhatTheLinesLeaveGoesToDontRememberAndACategoryNamedTwiceIsOnePart() async throws {
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=1000.00&n=1")
    let (food, _) = try twoCategories(model)
    model.addSplitLine(category: food, amount: AmountE4(whole: 300))
    model.addSplitLine(category: food, amount: AmountE4(whole: 200))
    XCTAssertEqual(model.splitRemainder, AmountE4(whole: 500))
    XCTAssertTrue(model.confirm())
    let parts = try XCTUnwrap(live().first).parts
    XCTAssertEqual(parts.count, 2)
    XCTAssertEqual(parts.first { $0.categoryId == food }?.amountE4, AmountE4(whole: 500))
    XCTAssertEqual(parts.first { $0.categoryId == unknown.id }?.amountE4, AmountE4(whole: 500))
  }

  /// Lines above the receipt are said, not written: nothing can be created until they fit.
  func testLinesAboveTheReceiptBlockTheWrite() async throws {
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=100.00&n=1")
    let (food, gift) = try twoCategories(model)
    model.addSplitLine(category: food, amount: AmountE4(whole: 80))
    model.addSplitLine(category: gift, amount: AmountE4(whole: 40))
    XCTAssertTrue(model.splitRemainder.isNegative)
    XCTAssertFalse(model.canCreate)
    XCTAssertFalse(model.confirm())
    XCTAssertTrue(try live().isEmpty)
    model.removeSplitLine(at: 1)
    XCTAssertTrue(model.canCreate)
    XCTAssertTrue(model.confirm())
  }

  func testTheSplitIsClearedAndNotKeptForTheNextReceipt() async throws {
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=100.01&n=1")
    let (food, gift) = try twoCategories(model)
    model.addSplitLine(category: gift, amount: AmountE4(whole: 50))
    model.clearSplit()
    XCTAssertTrue(model.splitLines.isEmpty)
    model.addSplitLine(category: food, amount: AmountE4(whole: 1))
    model.reset()
    XCTAssertTrue(model.splitLines.isEmpty, "another receipt starts without lines")
  }

  /// A zero or negative line is no line.
  func testAnEmptyLineIsNotAdded() async throws {
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=100.00&n=1")
    let (food, _) = try twoCategories(model)
    model.addSplitLine(category: food, amount: .zero)
    XCTAssertTrue(model.splitLines.isEmpty)
  }

  func testTheOwnerCanSayItIsAnotherPurchaseAndGoBack() async throws {
    let coffee = try purchase("Кофе", rubles: 250, day: 29)
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=250.00&n=1")
    model.makeNew()
    XCTAssertFalse(model.isSupplementing)
    XCTAssertTrue(model.canCreate)
    model.backToFound()
    XCTAssertTrue(model.isSupplementing)
    XCTAssertEqual(model.chosenId, coffee.id)
  }

  func testARefundReceiptIsNeverMadeUpOutOfThinAir() async throws {
    try purchase("Кофе", rubles: 250, day: 29)
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=250.00&n=2")
    XCTAssertEqual(model.stage, .found)
    XCTAssertTrue(model.receipt?.isRefund == true)
    XCTAssertFalse(model.isSupplementing, "a purchase is not a refund")
    XCTAssertFalse(model.canCreate)
    XCTAssertFalse(model.confirm())
    XCTAssertEqual(try live().count, 1)
  }

  func testWithoutTheDontRememberCategoryNothingIsWrittenAndTheScreenSaysWhy() async throws {
    var archived = try XCTUnwrap(unknown)
    archived.archived = true
    XCTAssertTrue(store.apply(PlanningChange(upsert: PlanningRows(categories: [archived]))))
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=250.00&n=1")
    XCTAssertFalse(model.confirm())
    XCTAssertEqual(model.stage, .failed(.noCategory))
    XCTAssertEqual(try live().count, 0)
  }

  func testRubbishAndOtherCodesChangeNothing() async throws {
    let model = try await model()
    model.read(payload: "https://example.com")
    XCTAssertEqual(model.stage, .notReceipt)
    model.pictureUnreadable()
    XCTAssertEqual(model.stage, .noCode)
    XCTAssertFalse(model.confirm())
    model.reset()
    XCTAssertEqual(model.stage, .waiting)
    XCTAssertEqual(try live().count, 0)
  }

  func testAnImageWithoutQRKeepsItsBytesForScreenshotSearch() async throws {
    let image = CIImage(color: .white).cropped(to: CGRect(x: 0, y: 0, width: 300, height: 300))
    let data = try XCTUnwrap(
      CIContext().pngRepresentation(
        of: image, format: .RGBA8,
        colorSpace: CGColorSpaceCreateDeviceRGB()))
    let model = try await model()
    await model.read(data: data, filename: "screenshot.png")
    XCTAssertEqual(model.stage, .noCode)
    XCTAssertEqual(model.photo?.data, data)
    XCTAssertEqual(model.photo?.filename, "screenshot.png")
    XCTAssertTrue(try live().isEmpty)
  }

  func testAnOperationDeletedMeanwhileIsNotBroughtBack() async throws {
    let coffee = try purchase("Кофе", rubles: 250, day: 29)
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=250.00&n=1")
    XCTAssertTrue(store.delete(id: coffee.id))
    XCTAssertFalse(model.confirm())
    XCTAssertEqual(model.stage, .failed(.gone))
    XCTAssertEqual(try live().count, 0)
  }

  // MARK: One receipt, one operation

  private static let receiptText =
    "t=20261029T183200&s=250.00&fn=9999078900001111&i=42&fp=123456789&n=1"
  /// The same receipt as its paper prints it: the document number and the sign with zeros.
  private static let paperText =
    "t=20261029T183200&s=250.00&fn=9999078900001111&i=0000000042&fp=0123456789&n=1"

  func testTheSameReceiptReadTwiceIsRecordedOnceAndShowsTheOperation() async throws {
    let first = try await model()
    first.read(payload: Self.receiptText)
    XCTAssertTrue(first.confirm())
    XCTAssertEqual(first.stage, .done(.created))
    let made = try XCTUnwrap(live().first)
    XCTAssertEqual(made.transaction.receipt?.fiscalDrive, "9999078900001111")
    XCTAssertEqual(made.transaction.receipt?.documentNumber, "42")
    XCTAssertEqual(made.transaction.receipt?.fiscalSign, "123456789")
    XCTAssertEqual(made.transaction.receipt?.operation, 1)

    // A second scan right away: the lists have not caught up yet, the database has.
    let second = ReceiptModel(
      environment: environment, store: store, dataset: { [unowned self] in self.dataset })
    second.read(payload: Self.paperText)
    XCTAssertEqual(second.stage, .alreadyRecorded(made.id))
    XCTAssertFalse(second.confirm(), "nothing is written for a receipt already recorded")
    XCTAssertTrue(second.alreadyRecordedText(made.id).contains("29"))
    XCTAssertEqual(try live().count, 1)
  }

  func testTheTimeOfAReceiptAndItsNumbersGoTogetherAndOneUndoTakesBothBack() async throws {
    let coffee = try purchase("Кофе", rubles: 250, day: 29)
    let model = try await model()
    model.read(payload: Self.receiptText)
    XCTAssertTrue(model.isSupplementing)
    XCTAssertTrue(model.confirm())
    let written = try XCTUnwrap(live().first { $0.id == coffee.id })
    XCTAssertEqual(written.transaction.receipt?.documentNumber, "42")

    let again = try await self.model()
    again.read(payload: Self.receiptText)
    XCTAssertEqual(again.stage, .alreadyRecorded(coffee.id))
    XCTAssertEqual(again.title(of: coffee.id), "Кофе")

    store.undo()
    XCTAssertNil(try XCTUnwrap(live().first { $0.id == coffee.id }).transaction.receipt)
  }

  func testAnOperationOfAnotherReceiptIsNotGivenThisOnesTime() async throws {
    let coffee = try purchase("Кофе", rubles: 250, day: 29)
    let first = try await model()
    first.read(payload: Self.receiptText)
    XCTAssertTrue(first.confirm())
    // The next document of the same bar, the same sum: another purchase.
    let next = try await model()
    next.read(
      payload: "t=20261029T190000&s=250.00&fn=9999078900001111&i=43&fp=555555555&n=1")
    XCTAssertEqual(next.stage, .found)
    XCTAssertFalse(next.isSupplementing, "the coffee already holds another receipt")
    XCTAssertTrue(next.canCreate)
    XCTAssertNotEqual(next.chosenId, coffee.id)
  }

  func testAReceiptWhoseOperationWasDeletedMayBeRecordedAgain() async throws {
    let first = try await model()
    first.read(payload: Self.receiptText)
    XCTAssertTrue(first.confirm())
    let made = try XCTUnwrap(live().first)
    XCTAssertTrue(store.delete(id: made.id))
    let again = try await model()
    again.read(payload: Self.receiptText)
    XCTAssertEqual(again.stage, .found)
    XCTAssertTrue(again.confirm())
    XCTAssertEqual(try live().count, 1)
  }

  func testARefundOfASaleNeverBecomesAPurchase() async throws {
    try purchase("Покупка", rubles: 1_000, day: 29)
    let model = try await model()
    for sum in ["600.00", "100.00"] {
      model.reset()
      model.read(payload: "t=20261029T2200&s=\(sum)&fn=9999000000000002&i=7&fp=111&n=2")
      XCTAssertEqual(model.stage, .found)
      XCTAssertFalse(model.isSupplementing)
      XCTAssertEqual(model.newDraft?.kind, .refund)
      XCTAssertTrue(model.similar.isEmpty, "the purchase of 1000 is not offered for a refund")
      XCTAssertFalse(model.confirm())
    }
    XCTAssertEqual(try live().map(\.transaction.kind), [.expense])
  }

  func testAPDFReceiptIsReadThroughTheSheetsModel() async throws {
    let filter = CIFilter.qrCodeGenerator()
    filter.message = Data(Self.receiptText.utf8)
    let output = try XCTUnwrap(filter.outputImage)
      .transformed(by: CGAffineTransform(scaleX: 4, y: 4))
    let canvas = output.extent.insetBy(dx: -40, dy: -40)
    let code = try XCTUnwrap(
      CIContext().createCGImage(
        output.composited(over: CIImage(color: .white).cropped(to: canvas)), from: canvas))
    let data = NSMutableData()
    var box = CGRect(x: 0, y: 0, width: 595, height: 842)
    let context = try XCTUnwrap(
      CGContext(consumer: try XCTUnwrap(CGDataConsumer(data: data)), mediaBox: &box, nil))
    for page in 1...2 {
      context.beginPDFPage(nil)
      context.setFillColor(CGColor(gray: 1, alpha: 1))
      context.fill(box)
      if page == 2 { context.draw(code, in: CGRect(x: 40, y: 40, width: 200, height: 200)) }
      context.endPDFPage()
    }
    context.closePDF()
    let model = try await model()
    await model.read(data: data as Data, filename: "Чек.pdf")
    XCTAssertEqual(model.stage, .found)
    XCTAssertEqual(model.receipt?.numbers?.documentNumber, "42")
  }

  // MARK: Printed text

  private let printedFiscal = [
    "КАССОВЫЙ ЧЕК", "Приход", "ИТОГ 250.00", "29.10.2026 18:32:45", "ФН 9960440300000000",
    "ФД 12345", "ФП 2345678901",
  ]

  func testPrintedFiscalReceiptIsProposedForCheckingAndSupplementsTheOperation() async throws {
    let coffee = try purchase("Кофе", rubles: 250, day: 29)
    let model = try await model()
    model.read(printedLines: printedFiscal)
    XCTAssertEqual(model.stage, .found)
    XCTAssertEqual(model.printedKind, .fiscal)
    XCTAssertEqual(model.checkNoteKey, "receipt.check.printed")
    XCTAssertFalse(model.numbersText.isEmpty)
    XCTAssertEqual(model.chosenId, coffee.id)
    XCTAssertTrue(model.confirm())
    let written = try XCTUnwrap(live().first { $0.id == coffee.id })
    XCTAssertEqual(written.transaction.receipt?.documentNumber, "12345")
    // The same receipt read from its QR code afterwards is already recorded.
    model.reset()
    model.read(payload: "t=20261029T183245&s=250.00&fn=9960440300000000&i=12345&fp=2345678901&n=1")
    XCTAssertEqual(model.stage, .alreadyRecorded(coffee.id))
  }

  func testQRCodeNeedsNoCheckNote() async throws {
    let model = try await model()
    model.read(payload: "t=20261029T1832&s=250.00&n=1")
    XCTAssertNil(model.checkNoteKey)
    XCTAssertNil(model.printedKind)
  }

  func testSlipGivesSumAndTimeWithoutANumberAndForeignCurrencyIsKept() async throws {
    let model = try await model()
    model.read(printedLines: [
      "TERMINAL 1", "VISA", "SALE", "AMOUNT AZN 23.50", "RRN 1", "29/10/2026 14:05",
    ])
    XCTAssertEqual(model.stage, .found)
    XCTAssertEqual(model.printedKind, .slip)
    XCTAssertEqual(model.checkNoteKey, "receipt.check.slip")
    XCTAssertEqual(model.receipt?.currency, CurrencyCode("AZN"))
    XCTAssertNil(model.receipt?.numbers)
    XCTAssertTrue(model.confirm())
    let created = try XCTUnwrap(live().first)
    XCTAssertEqual(created.transaction.currency, CurrencyCode("AZN"))
    XCTAssertEqual(created.transaction.amountE4.raw, 235_000)
    XCTAssertNil(created.transaction.receipt)
  }

  func testAConfidentForeignReceiptProposesTheShopAndItIsWrittenAsTheNote() async throws {
    let model = try await model()
    let lines = ["Sample Market LLC", "Cəmi: 7.40 ₼", "Tarix 02.11.2026", "Vaxt 10:15"]
    model.read(recognized: lines.map { RecognizedLine(text: $0, confidence: 0.95) })
    XCTAssertEqual(model.stage, .found)
    XCTAssertEqual(model.printedMerchant, "Sample Market LLC")
    XCTAssertTrue(model.merchantText.contains("Sample Market LLC"))
    XCTAssertTrue(model.confirm())
    XCTAssertEqual(try XCTUnwrap(live().first).transaction.note, "Sample Market LLC")
  }

  func testADimForeignReceiptProposesOnlyTheTotalAndTheDate() async throws {
    let model = try await model()
    let lines = ["Sample Market LLC", "Cəmi: 7.40 ₼", "Tarix 02.11.2026", "Vaxt 10:15"]
    model.read(recognized: lines.map { RecognizedLine(text: $0, confidence: 0.5) })
    XCTAssertEqual(model.stage, .found)
    XCTAssertNil(model.printedMerchant)
    XCTAssertEqual(model.merchantText, "")
    XCTAssertTrue(model.confirm())
    XCTAssertNil(try XCTUnwrap(live().first).transaction.note)
  }

  func testBillIsToldToWaitAndWritesNothing() async throws {
    let model = try await model()
    model.read(printedLines: ["Guest bill", "Total 120.00 AZN", "29.10.2026 20:10"])
    XCTAssertEqual(model.stage, .bill)
    XCTAssertNil(model.receipt)
    XCTAssertFalse(model.confirm())
    XCTAssertEqual(try live().count, 0)
  }

  func testUnreadableTextKeepsTheQRMessage() async throws {
    let model = try await model()
    model.read(printedLines: ["hello"], otherwise: .notReceipt)
    XCTAssertEqual(model.stage, .notReceipt)
    model.read(printedLines: [])
    XCTAssertEqual(model.stage, .noCode)
  }

  func testPrintedFiscalWithBadNumbersHasNoKey() async throws {
    let model = try await model()
    model.read(printedLines: [
      "КАССОВЫЙ ЧЕК", "ИТОГ 250.00", "29.10.2026 18:32", "ФН 123", "ФД 1", "ФП 2",
    ])
    XCTAssertEqual(model.stage, .found)
    XCTAssertEqual(model.checkNoteKey, "receipt.check.numbers")
    XCTAssertNil(model.receipt?.numbers)
  }

  // MARK: Several receipts

  private func code(_ sum: String, drive: String = "9999078900001111", document: Int) -> String {
    "t=20261029T183200&s=\(sum)&fn=\(drive)&i=\(document)&fp=123456789&n=1"
  }

  /// Four things in one go: two receipts nothing fits, one text that is no receipt and the first
  /// receipt again (a re-shot). The queue writes what is plain and counts the rest.
  func testAQueueWritesPlainReceiptsAndCountsRepeatsAndUnreadOnes() async throws {
    let model = try await model()
    await model.start([
      .payload(code("100.00", document: 1)),
      .payload("hello"),
      .payload(code("200.00", document: 2)),
      .payload(code("100.00", document: 1)),
    ])
    XCTAssertEqual(
      model.stage,
      .queueDone(ReceiptQueueTally(recorded: 2, repeated: 1, unread: 1, left: 0, created: 2)))
    XCTAssertEqual(try live().count, 2, "the re-shot was not written twice")
  }

  func testAReceiptThatSeveralOperationsFitWaitsForTheOwner() async throws {
    let today = try purchase("Сегодня", rubles: 250, day: 29)
    try purchase("Вчера", rubles: 250, day: 28)
    let model = try await model()
    await model.start([
      .payload(code("250.00", document: 1)), .payload(code("40.00", document: 2)),
    ])
    XCTAssertEqual(model.stage, .found)
    XCTAssertTrue(model.awaitingOwner)
    XCTAssertEqual(model.chosenId, today.id)
    await model.confirmAndContinue()
    XCTAssertEqual(
      model.stage,
      .queueDone(ReceiptQueueTally(recorded: 2, repeated: 0, unread: 0, left: 0, created: 1)),
      "the owner chose the first; the queue made the second by itself")
  }

  func testSkippingTheReceiptThatWaitsLeavesItUnwritten() async throws {
    try purchase("Сегодня", rubles: 250, day: 29)
    try purchase("Вчера", rubles: 250, day: 28)
    let model = try await model()
    await model.start([.payload(code("250.00", document: 1)), .payload("hello")])
    XCTAssertTrue(model.awaitingOwner)
    await model.skipCurrent()
    XCTAssertEqual(
      model.stage, .queueDone(ReceiptQueueTally(recorded: 0, repeated: 0, unread: 1, left: 1)))
    XCTAssertEqual(try live().count, 2)
  }

  func testOneInputIsNoQueue() async throws {
    let model = try await model()
    await model.start([.payload(code("100.00", document: 1))])
    XCTAssertNil(model.queue)
    XCTAssertEqual(model.stage, .found)
  }

  // MARK: Links

  func testALinkWithOnlyTheNumbersIsToldAlreadyRecordedOnlyWhenItIs() async throws {
    let link = "https://lk.example/cheque?fn=9999078900001111&fp=123456789&i=5"
    let model = try await model()
    model.read(payload: link)
    XCTAssertEqual(model.stage, .linkOnly)

    model.read(payload: code("100.00", document: 5))
    XCTAssertTrue(model.confirm())
    let written = try XCTUnwrap(live().first)
    model.read(payload: link)
    XCTAssertEqual(model.stage, .alreadyRecorded(written.id))
  }

  func testAFullLinkInsideAMessageIsAReceipt() async throws {
    let model = try await model()
    model.read(
      payload:
        "Ваш чек: https://check.example/rec?t=20261029T1832&s=99.50&fn=1&i=2&fp=3&n=1 Спасибо")
    XCTAssertEqual(model.stage, .found)
    XCTAssertEqual(model.receipt?.amountE4, AmountE4(raw: 995_000))
  }

  // MARK: Near operations

  func testANearOperationComesWithItsReason() async throws {
    try purchase("Ужин", rubles: 1_250, day: 29)
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=1250.50&n=1")
    let near = try XCTUnwrap(model.nearby.first)
    XCTAssertTrue(near.isRounding)
    let text = model.reason(for: near)
    XCTAssertFalse(text.isEmpty)
    XCTAssertFalse(text.contains("receipt.near"), "the catalog has the words")
  }

  // MARK: «Это уже записано»

  /// Paid 600 in cash and 400 by card, written as two; the receipt of 1 000 is ticked to both:
  /// no third operation, both hold the receipt and its time, one ⌘Z takes both back.
  func testTheOperationsOfTheDayTickedAsTheReceiptGetItInOneUndo() async throws {
    let cash = try purchase("Наличные", rubles: 600, day: 29, hour: 18)
    let card = try purchase("Карта", rubles: 400, day: 29, hour: 17)
    let model = try await model()
    let text = "t=20261029T183200&s=1000.00&fn=9999078900001111&i=9&fp=123456789&n=1"
    model.read(payload: text)
    XCTAssertEqual(model.stage, .found)
    XCTAssertFalse(model.isSupplementing)
    XCTAssertEqual(Set(model.ofTheDay.map(\.id)), [cash.id, card.id])
    XCTAssertTrue(model.ticked.isEmpty, "nothing is ticked for the owner")
    XCTAssertFalse(model.canMarkRecorded)

    model.toggleTicked(cash.id)
    model.toggleTicked(card.id)
    XCTAssertEqual(model.tickedCover?.isExact, true)
    XCTAssertFalse(model.tickedText.isEmpty)
    XCTAssertFalse(model.tickedText.contains("receipt."), "the catalog has the words")
    XCTAssertTrue(model.canMarkRecorded)

    XCTAssertTrue(model.markRecorded())
    XCTAssertEqual(model.stage, .done(.attached(2, "18:32")))
    let written = try live()
    XCTAssertEqual(written.count, 2, "no third operation")
    for entry in written {
      XCTAssertEqual(entry.transaction.receipt?.documentNumber, "9")
      XCTAssertEqual(
        CalendarContext.moscow.timeOfDay(entry.transaction.occurredAt),
        TimeOfDay(hour: 18, minute: 32))
    }

    let again = try await self.model()
    again.read(payload: text)
    guard case .alreadyRecorded = again.stage else {
      return XCTFail("the same receipt read again is already recorded")
    }

    store.undo()
    let back = try live()
    XCTAssertEqual(back.count, 2)
    XCTAssertTrue(back.allSatisfy { $0.transaction.receipt == nil })
    XCTAssertEqual(
      back.first { $0.id == cash.id }?.transaction.occurredAt, cash.transaction.occurredAt)
    XCTAssertEqual(
      back.first { $0.id == card.id }?.transaction.occurredAt, card.transaction.occurredAt)
  }

  /// One ticked operation is a supplement: the time and the numbers of the receipt, nothing new.
  func testOneTickedOperationTakesTheReceiptLikeAMatch() async throws {
    let lunch = try purchase("Обед", rubles: 700, day: 29, hour: 13)
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=1000.00&fn=9999078900001111&i=10&fp=1&n=1")
    model.toggleTicked(lunch.id)
    XCTAssertEqual(model.tickedCover?.differenceE4, -3_000_000)
    XCTAssertTrue(model.markRecorded())
    XCTAssertEqual(model.stage, .done(.timeAdded("18:32")))
    XCTAssertEqual(try live().count, 1)
    XCTAssertEqual(try live().first?.transaction.receipt?.documentNumber, "10")
  }

  func testTickingTwiceUnticksAndAnOperationOfAnotherDayIsNotTicked() async throws {
    let today = try purchase("Сегодня", rubles: 600, day: 29)
    let yesterday = try purchase("Вчера", rubles: 600, day: 27)
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=1000.00&n=1")
    model.toggleTicked(today.id)
    model.toggleTicked(today.id)
    XCTAssertTrue(model.ticked.isEmpty)
    model.toggleTicked(yesterday.id)
    XCTAssertTrue(model.ticked.isEmpty, "only the operations of the receipt's day")
  }

  /// In a queue the ticked operations end the receipt that waits, and the queue goes on.
  func testInAQueueTheTickedOperationsEndTheReceiptThatWaits() async throws {
    let cash = try purchase("Наличные", rubles: 600, day: 29, hour: 18)
    let card = try purchase("Карта", rubles: 400, day: 29, hour: 17)
    let model = try await model()
    await model.start([.payload(code("1000.00", document: 1)), .payload("hello")])
    XCTAssertTrue(model.awaitingOwner, "600 + 400 make the receipt doubtful")
    model.toggleTicked(cash.id)
    model.toggleTicked(card.id)
    await model.markRecordedAndContinue()
    guard case .queueDone(let tally) = model.stage else { return XCTFail("the queue ended") }
    XCTAssertEqual(tally.recorded, 1)
    XCTAssertEqual(tally.unread, 1)
    XCTAssertEqual(try live().count, 2)
  }

  /// A delivery paid on the 25th and handed over on the 29th: the receipt has no pair within a
  /// day, so the order is offered with the days said, and nothing is tied by itself.
  func testAPrepaidOrderDaysBeforeTheReceiptIsOfferedNotChosen() async throws {
    let order = try purchase("Доставка", rubles: 1_250, day: 25)
    let model = try await model()
    model.read(payload: "t=20261029T183200&s=1250.00&n=1")
    XCTAssertFalse(model.isSupplementing)
    XCTAssertNil(model.chosenId)
    XCTAssertEqual(model.similar.map(\.id), [order.id])
    let near = try XCTUnwrap(model.nearby.first)
    XCTAssertEqual(near.dayOffset, -4)
    XCTAssertTrue(model.reason(for: near).contains("4"), "the days apart are said")
  }

  // MARK: «Отменить созданные»

  func testChoosingAPrepaidOperationKeepsItsDateAndBalanceAfterReconciliation() async throws {
    let account = PaymentMethod(name: "Card", currency: .rub, isDefault: true)
    try XCTUnwrap(environment.references).save(account)
    var paid = try purchase("Prepaid delivery", rubles: 1_250, day: 25)
    paid.transaction.paymentMethodId = account.id
    XCTAssertTrue(store.saveEdit(paid, calendar: .moscow) == .saved)
    let calendar = CalendarContext.moscow
    let countedAt = calendar.moment(DateOnly(year: 2026, month: 10, day: 27), hour: 12, minute: 0)
    let count = Reconciliation(
      date: calendar.day(of: countedAt), reconciledAt: countedAt,
      actualTotalRubE4: AmountE4(whole: 10_000), kind: .accounts)
    XCTAssertTrue(
      store.apply(
        PlanningChange(
          upsert: PlanningRows(
            reconciliations: [count],
            reconciledBalances: [
              ReconciledBalance(
                reconciliationId: count.id, accountId: account.id, currency: .rub,
                actualE4: AmountE4(whole: 10_000))
            ]))))
    let model = try await model()
    model.read(payload: "t=20261029T183245&s=1250.00&fn=9999000000000001&i=7&fp=1&n=1")
    model.useSimilar(paid.id)
    XCTAssertTrue(model.confirm())
    let written = try XCTUnwrap(environment.transactions?.entry(id: paid.id))
    XCTAssertEqual(written.transaction.occurredAt, paid.transaction.occurredAt)
    XCTAssertNotNil(written.transaction.receipt)
    try await reload()
    let books = try XCTUnwrap(dataset)
    let now = calendar.moment(DateOnly(year: 2026, month: 10, day: 30), hour: 12, minute: 0)
    let balances = AccountBalances.build(
      entries: books.entries, transfers: books.transfers, debtEntries: books.planning.debtEntries,
      debts: [:], reconciliations: books.planning.reconciliations,
      balances: books.planning.reconciledBalances, accounts: books.paymentMethods,
      tree: CategoryTree(books.categories), now: now, calendar: calendar)
    XCTAssertEqual(
      balances.balance(BalanceKey(accountId: account.id, currency: .rub), at: now),
      AmountE4(whole: 10_000))
  }

  /// Three receipts: two nothing is near, one with its operation. The end says two new ones were
  /// made; «Отменить созданные» deletes just those in one step, and ⌘Z brings them back.
  func testTheNewOperationsOfAQueueAreTakenBackTogether() async throws {
    let coffee = try purchase("Кофе", rubles: 250, day: 29)
    let model = try await model()
    await model.start([
      .payload(code("100.00", document: 1)),
      .payload(code("250.00", document: 2)),
      .payload(code("50.00", document: 3)),
    ])
    guard case .queueDone(let tally) = model.stage else { return XCTFail("the queue ended") }
    XCTAssertEqual(tally.recorded, 3)
    XCTAssertEqual(tally.created, 2)
    XCTAssertEqual(model.createdByQueue.count, 2)
    XCTAssertFalse(model.createdByQueue.contains(coffee.id))
    XCTAssertEqual(try live().count, 3)

    XCTAssertTrue(model.undoCreated())
    XCTAssertTrue(model.createdUndone)
    XCTAssertEqual(try live().map(\.id), [coffee.id], "only the supplemented one stays")
    XCTAssertNotNil(
      try live().first?.transaction.receipt, "the supplement is not taken back with them")
    XCTAssertFalse(model.undoCreated(), "once is enough")

    store.undo()
    XCTAssertEqual(try live().count, 3, "one ⌘Z brings both back")
    XCTAssertFalse(model.createdUndone, "the sheet shows the created count and its button again")
    guard case .queueDone(let restored) = model.stage else { return XCTFail("the queue ended") }
    XCTAssertEqual(restored.created, 2)
    XCTAssertTrue(model.undoCreated(), "the restored operations can be taken back again")
    XCTAssertEqual(try live().map(\.id), [coffee.id])
  }

  /// A new operation the owner confirmed himself is his: it is not offered to be taken back.
  func testANewOperationTheOwnerConfirmedIsNotTakenBack() async throws {
    try purchase("Обед", rubles: 600, day: 29, hour: 18)
    let model = try await model()
    await model.start([.payload(code("1000.00", document: 1)), .payload("hello")])
    XCTAssertTrue(model.awaitingOwner)
    await model.confirmAndContinue()
    guard case .queueDone(let tally) = model.stage else { return XCTFail("the queue ended") }
    XCTAssertEqual(tally.created, 0)
    XCTAssertFalse(model.undoCreated())
    XCTAssertEqual(try live().count, 2)
  }
}
