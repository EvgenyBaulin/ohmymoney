import AppCore
import AppDatabase
import AppKit
import SwiftUI
import XCTest

@testable import OhMyMoney

/// «Плохая» chosen while an expense is being created: in the ↓ panel the quality is three
/// segments, a mark and a name for every value (Figma 6:86504), chosen by a click or from the
/// keyboard — and what is chosen there is what the operation is saved with. The «Изменить»
/// sheet keeps it a menu on its plate (Figma 6:141413).
@MainActor
final class EntryQualityTests: XCTestCase {
  private var windows: [NSWindow] = []
  private var directory: URL?

  override func tearDown() async throws {
    for window in windows {
      window.contentView = nil
      window.close()
    }
    windows = []
    unsetenv("OHMYMONEY_DATA_DIR")
    if let directory { try? FileManager.default.removeItem(at: directory) }
  }

  private func settle(_ seconds: TimeInterval = 0.3) {
    RunLoop.main.run(until: Date().addingTimeInterval(seconds))
  }

  private func attribute(_ object: NSObject, _ name: String) -> Any? {
    guard object.responds(to: NSSelectorFromString(name)) else { return nil }
    return object.value(forKey: name)
  }

  /// The menus of the window: a menu on the plate of the design is a menu button, a system
  /// pop-up a pop-up button — VoiceOver presses either.
  private func menus(in window: NSWindow) -> [NSObject] {
    elements(in: window, role: "AXPopUpButton") + elements(in: window, role: "AXMenuButton")
  }

  /// What VoiceOver says for a control: its label, or the attributed title SwiftUI gives a menu
  /// on a plate of its own (`menuStyle(.button)`).
  private func name(of object: NSObject) -> String? {
    for key in ["accessibilityLabel", "accessibilityTitle"] {
      let value = attribute(object, key)
      if let text = value as? String ?? (value as? NSAttributedString)?.string, !text.isEmpty {
        return text
      }
    }
    return nil
  }

  /// Every element of `role` in the window, in the order VoiceOver reads them.
  private func elements(in window: NSWindow, role: String) -> [NSObject] {
    var found: [NSObject] = []
    func walk(_ element: Any) {
      guard let object = element as? NSObject else { return }
      if attribute(object, "accessibilityRole") as? String == role { found.append(object) }
      for child in attribute(object, "accessibilityChildren") as? [Any] ?? [] { walk(child) }
    }
    if let root = window.contentView { walk(root) }
    return found
  }

  private final class Tracked: @unchecked Sendable {
    var items: [NSMenuItem] = []
    var menu: NSMenu?
  }

  /// Opens a menu the way VoiceOver presses it and reads its items; given a title, chooses that
  /// item as a click would. The menu is closed either way.
  @discardableResult
  private func open(_ menu: NSObject, choosing title: String? = nil) -> [NSMenuItem] {
    let tracked = Tracked()
    let token = NotificationCenter.default.addObserver(
      forName: NSMenu.didBeginTrackingNotification, object: nil, queue: nil
    ) { note in
      guard let open = note.object as? NSMenu else { return }
      tracked.menu = open
      // Not the separators SwiftUI puts around a picker's section at the menu's edges: AppKit
      // draws none there.
      tracked.items = Array(menuItemsDrawn(open.items))
      let index = title.flatMap { title in open.items.firstIndex { $0.title == title } }
      RunLoop.main.perform(inModes: [.common]) {
        MainActor.assumeIsolated {
          if let index { tracked.menu?.performActionForItem(at: index) }
          tracked.menu?.cancelTracking()
        }
      }
    }
    defer { NotificationCenter.default.removeObserver(token) }
    _ = menu.perform(NSSelectorFromString("accessibilityPerformPress"))
    settle(0.3)
    return tracked.items
  }

  private func show(
    _ view: some View, with deps: AppDependencies, width: CGFloat = 760
  ) -> NSWindow {
    let window = NSWindow(
      contentRect: CGRect(x: 0, y: 0, width: width, height: 900), styleMask: [.titled],
      backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = NSHostingView(rootView: view.appDependencies(deps))
    window.makeKeyAndOrderFront(nil)
    windows.append(window)
    settle()
    return window
  }

  /// The quality of a new expense is three segments, each with its mark and its name, the one
  /// chosen told by the selected trait and not by colour alone; the kinds are tabs of their own.
  func testTheQualityIsThreeSegmentsWithANameForEveryValue() throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let environment = AppEnvironment()
    let deps = AppDependencies(
      environment: environment, store: TransactionsStore(),
      compute: ComputeStore(calendar: .system))
    let model = EntryDraftModel(references: nil, transactions: nil, calendar: .utc)
    model.draft.parts[0].quality = .neutral
    model.draft.parts[0].qualitySource = .category
    let window = show(DetailsPanel(model: model), with: deps)

    for quality in Quality.allCases {
      let segment = try XCTUnwrap(
        WindowAccessibility.element(identified: "entry.quality.\(quality.rawValue)", in: window),
        "no segment for \(quality.rawValue)")
      XCTAssertEqual(name(of: segment), environment.language(Palette.qualityKey(quality)))
      XCTAssertEqual(
        attribute(segment, "isAccessibilitySelected") as? Bool ?? false, quality == .neutral,
        "\(quality.rawValue): the chosen one is told by its trait")
    }
    XCTAssertFalse(
      menus(in: window).contains {
        attribute($0, "accessibilityValue") as? String
          == environment.language(Palette.qualityKey(.neutral))
      }, "the panel rates by segments, not by a menu")
    // No system segmented control and no «За кого» (74 Б): the kinds are tabs.
    let names = Quality.allCases.map { environment.language(Palette.qualityKey($0)) }
    let typeNames = TransactionKind.allCases.map { environment.language("kind.\($0.rawValue)") }
    XCTAssertEqual(elements(in: window, role: "AXRadioGroup").count, 0, "no segmented control")
    XCTAssertNil(WindowAccessibility.element(identified: "entry.payingFor", in: window))
    for kind in TransactionKind.allCases {
      XCTAssertNotNil(
        WindowAccessibility.element(identified: "entry.kind.\(kind.rawValue)", in: window),
        "a tab for \(kind.rawValue)")
    }
    for name in names {
      XCTAssertFalse(typeNames.contains(name))
    }
  }

  /// The «Изменить» sheet of a saved expense rates on its plate: a menu that shows the rating
  /// chosen and offers the three, each with its symbol and its name.
  func testTheEditSheetKeepsTheQualityAMenuWithASymbolForEveryValue() throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let environment = AppEnvironment()
    let deps = AppDependencies(
      environment: environment, store: TransactionsStore(),
      compute: ComputeStore(calendar: .system))
    let model = EntryDraftModel(
      references: nil, transactions: nil, calendar: .utc, editsSavedOperation: true)
    model.draft.parts[0].quality = .neutral
    model.draft.parts[0].qualitySource = .category
    let window = show(DetailsPanel(model: model, macSheet: true), with: deps)

    let names = Quality.allCases.map { environment.language(Palette.qualityKey($0)) }
    let neutral = environment.language(Palette.qualityKey(.neutral))
    let menu = try XCTUnwrap(
      menus(in: window).first {
        attribute($0, "accessibilityValue") as? String == neutral
      }, "no menu shows the quality")
    let items = open(menu)
    XCTAssertEqual(items.map(\.title), names)
    XCTAssertTrue(items.allSatisfy { $0.image != nil }, "a symbol for every value")
    XCTAssertNil(WindowAccessibility.element(identified: "entry.quality.bad", in: window))
  }

  /// No segment «За кого» (74 Б, 75 А, 147 Б): «На кого» stays where it is when somebody else is
  /// paid for, and «Вернёт ли человек деньги?» is the block under it.
  func testTheRecipientMenuStaysWhenSomebodyElseIsPaidFor() throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let environment = AppEnvironment()
    let deps = AppDependencies(
      environment: environment, store: TransactionsStore(),
      compute: ComputeStore(calendar: .system))
    let model = EntryDraftModel(references: nil, transactions: nil, calendar: .utc)
    model.draft.amount = AmountE4(whole: 1_000)
    model.choosePayingFor(.somebody(UUID(), paysBack: true))
    let window = show(DetailsPanel(model: model), with: deps)
    XCTAssertNil(WindowAccessibility.element(identified: "entry.payingFor", in: window))
    XCTAssertNotNil(WindowAccessibility.element(identified: "entry.forWhom", in: window))
    XCTAssertNotNil(
      WindowAccessibility.element(identified: "entry.payingFor.paysBackBlock", in: window))
  }

  func testTwoPartsHaveRowsWithoutASliderOrAWholeOperationCategory() throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let environment = AppEnvironment()
    let deps = AppDependencies(
      environment: environment, store: TransactionsStore(),
      compute: ComputeStore(calendar: .system))
    let model = EntryDraftModel(references: nil, transactions: nil, calendar: .utc)
    model.draft.amount = AmountE4(whole: 1_000)
    model.addPart()
    let window = show(DetailsPanel(model: model), with: deps)
    XCTAssertNotNil(WindowAccessibility.element(identified: "entry.split.block", in: window))
    XCTAssertNil(WindowAccessibility.element(identified: "quick.split.bar", in: window))
    XCTAssertEqual(
      // The block of the parts names itself for everything inside it, so the menus are told by
      // their label.
      menus(in: window).filter {
        name(of: $0) == environment.language("entry.category", table: "Entry")
      }.count, 2, "Only the two parts offer a category")
  }

  func testTheSavedEditorGroupsBothRefundKindsUnderOneTab() throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let environment = AppEnvironment()
    let deps = AppDependencies(
      environment: environment, store: TransactionsStore(),
      compute: ComputeStore(calendar: .system))
    let model = EntryDraftModel(
      references: nil, transactions: nil, calendar: .utc, editsSavedOperation: true)
    let window = show(DetailsPanel(model: model), with: deps)
    for kind in [TransactionKind.expense, .income, .refund] {
      XCTAssertNotNil(
        WindowAccessibility.element(identified: "entry.kind.\(kind.rawValue)", in: window))
    }
    XCTAssertNil(WindowAccessibility.element(identified: "entry.kind.reimbursement", in: window))
  }

  func testEmptyOptionalFieldsAreFoldedButFilledFieldsStayVisible() throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let environment = AppEnvironment()
    let deps = AppDependencies(
      environment: environment, store: TransactionsStore(),
      compute: ComputeStore(calendar: .system))
    let model = EntryDraftModel(
      references: nil, transactions: nil, calendar: .utc, editsSavedOperation: true)
    let empty = show(DetailsPanel(model: model), with: deps)
    XCTAssertNotNil(WindowAccessibility.element(identified: "entry.additional", in: empty))
    XCTAssertNil(WindowAccessibility.element(identified: "entry.discount", in: empty))
    XCTAssertNil(WindowAccessibility.element(identified: "entry.regret", in: empty))
    model.draft.discountE4 = AmountE4(whole: 50)
    model.draft.regret = .no
    let filled = show(DetailsPanel(model: model), with: deps)
    XCTAssertNotNil(WindowAccessibility.element(identified: "entry.discount", in: filled))
    XCTAssertNotNil(WindowAccessibility.element(identified: "entry.regret", in: filled))
  }

  func testSplitOpensTheSharingSheetBeforeChangingTheParts() throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let environment = AppEnvironment()
    let deps = AppDependencies(
      environment: environment, store: TransactionsStore(),
      compute: ComputeStore(calendar: .system))
    let model = EntryDraftModel(references: nil, transactions: nil, calendar: .utc)
    model.draft.amount = AmountE4(whole: 1_000)
    let window = show(DetailsPanel(model: model), with: deps)
    let button = try XCTUnwrap(WindowAccessibility.element(identified: "entry.split", in: window))
    WindowAccessibility.press(button)
    XCTAssertFalse(model.isSplit, "Opening the choices leaves the draft unchanged")
  }

  /// «Bad» picked in the segments of the open panel, a line typed and Return: the operation is
  /// saved bad, the rating the owner's.
  func testAQualityChosenInThePanelIsSavedWithTheOperation() async throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let directory = FileManager.default.temporaryDirectory
      .appendingPathComponent("entry-quality-\(UUID().uuidString)", isDirectory: true)
    self.directory = directory
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    setenv("OHMYMONEY_DATA_DIR", directory.path, 1)
    let environment = AppEnvironment()
    await environment.start(preparing: {
      try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    })
    let transactions = try XCTUnwrap(environment.transactions)
    let references = try XCTUnwrap(environment.references)
    // History files «coffee» already: the line is determined, and saves at the first Return.
    let cafe = CoreKit.Category(kind: .expense, name: "Cafe", quality: .neutral)
    try references.save(cafe)
    var earlier = TransactionDraft(amount: AmountE4(whole: 200), note: "coffee")
    earlier.normalizeSinglePart()
    earlier.parts[0].categoryId = cafe.id
    try transactions.save(try earlier.materialize())
    let store = TransactionsStore()
    store.attach(
      transactions, references: references, planning: try XCTUnwrap(environment.planning))
    let deps = AppDependencies(
      environment: environment, store: store, compute: ComputeStore(calendar: .system))
    let window = show(
      EntryBar(windowWidth: 900, detailWidth: 900, opensDetails: true) { EmptyView() },
      with: deps, width: 900)

    let bad = try XCTUnwrap(
      WindowAccessibility.element(identified: "entry.quality.bad", in: window),
      "no segment «Плохая»")
    WindowAccessibility.press(bad)
    settle(0.1)

    let prompt = environment.language("entry.placeholder", table: "Entry")
    let line = try XCTUnwrap(
      textFields(in: try XCTUnwrap(window.contentView)).first { $0.placeholderString == prompt })
    XCTAssertTrue(window.makeFirstResponder(line))
    let editor = try XCTUnwrap(window.firstResponder as? NSTextView)
    editor.insertText("coffee 250", replacementRange: editor.selectedRange())
    settle(0.1)
    editor.insertNewline(nil)
    settle()

    let saved = try transactions.recentEntries(limit: 5).first {
      $0.transaction.amountE4 == AmountE4(whole: 250)
    }
    let part = try XCTUnwrap(saved?.parts.first, "the operation was saved")
    XCTAssertEqual(part.quality, .bad)
    XCTAssertEqual(part.qualitySource, .manual)
  }

  private func textFields(in view: NSView) -> [NSTextField] {
    view.subviews.flatMap { subview -> [NSTextField] in
      ((subview as? NSTextField).map { [$0] } ?? []) + textFields(in: subview)
    }
  }
}
