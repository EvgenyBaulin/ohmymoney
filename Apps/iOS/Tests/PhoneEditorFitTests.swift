import AppCore
import AppDatabase
import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

/// The editor a saved operation opens in on the phone: one column as wide as the sheet, the
/// kinds, every field and «Отмена» / «Сохранить» inside the screen — not the Mac's wide grid cut
/// off at both edges — and no list of keyboard shortcuts among the buttons of the toolbar.
@MainActor
final class PhoneEditorFitTests: XCTestCase {
  private var environment: AppEnvironment!
  private var store: TransactionsStore!
  private var directory: URL!
  private var dataDirectoryBefore: String?
  private var windows: [UIWindow] = []

  override func setUp() async throws {
    dataDirectoryBefore = ProcessInfo.processInfo.environment["OHMYMONEY_DATA_DIR"]
    directory = FileManager.default.temporaryDirectory
      .appendingPathComponent("ohmymoney-phone-editor-\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    setenv("OHMYMONEY_DATA_DIR", directory.path, 1)
    environment = AppEnvironment()
    await environment.start(preparing: {
      try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    })
    environment.language.choice = .russian
    store = TransactionsStore()
    store.attach(
      try XCTUnwrap(environment.transactions), references: environment.references,
      planning: environment.planning)
  }

  override func tearDown() async throws {
    for window in windows {
      window.rootViewController = nil
      window.isHidden = true
    }
    windows = []
    if let environment { await environment.close() }
    if let dataDirectoryBefore {
      setenv("OHMYMONEY_DATA_DIR", dataDirectoryBefore, 1)
    } else {
      unsetenv("OHMYMONEY_DATA_DIR")
    }
    if let directory { try? FileManager.default.removeItem(at: directory) }
  }

  private var deps: AppDependencies {
    AppDependencies(
      environment: environment, store: store, compute: ComputeStore(calendar: .system))
  }

  private func host<Content: View>(_ content: Content, size: CGSize) -> UIWindow {
    let controller = UIHostingController(rootView: content.appDependencies(deps))
    let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first
    let window = scene.map { UIWindow(windowScene: $0) } ?? UIWindow()
    window.frame = CGRect(origin: .zero, size: size)
    window.windowLevel = .alert + 1
    controller.safeAreaRegions = []
    window.rootViewController = controller
    window.isHidden = false
    controller.view.frame = window.bounds
    windows.append(window)
    settle(window)
    return window
  }

  private func settle(_ window: UIWindow, passes: Int = 40) {
    for _ in 0..<passes {
      window.layoutIfNeeded()
      RunLoop.main.run(until: Date().addingTimeInterval(0.02))
    }
  }

  private func savedOperation() throws -> TransactionEntry {
    var draft = TransactionDraft(amount: AmountE4(whole: 300), note: "Dinner")
    draft.normalizeSinglePart()
    let entry = try draft.materialize()
    try XCTUnwrap(environment.transactions).save(entry)
    return entry
  }

  /// Every accessibility element under `root`, with its frame on the screen.
  private func elements(in root: UIView) -> [(id: String, label: String, frame: CGRect)] {
    var found: [(String, String, CGRect)] = []
    func visit(_ object: NSObject) {
      let id = (object as? UIAccessibilityIdentification)?.accessibilityIdentifier ?? ""
      let label = object.accessibilityLabel ?? ""
      if !(id.isEmpty && label.isEmpty) {
        found.append((id, label, object.accessibilityFrame))
      }
      if let children = object.accessibilityElements as? [NSObject] {
        children.forEach(visit)
      } else if let view = object as? UIView {
        if view.accessibilityElementCount() > 0, view.accessibilityElementCount() != NSNotFound {
          for index in 0..<view.accessibilityElementCount() {
            if let child = view.accessibilityElement(at: index) as? NSObject { visit(child) }
          }
        }
        view.subviews.forEach(visit)
      }
    }
    visit(root)
    return found
  }

  private func assertEditorFits(
    width: CGFloat, file: StaticString = #filePath, line: UInt = #line
  )
    throws
  {
    let entry = try savedOperation()
    let size = CGSize(width: width, height: 900)
    let window = host(EditTransactionSheet(entry: entry), size: size)
    settle(window, passes: 60)
    let all = elements(in: window)
    for id in [environment.language("action.cancel"), environment.language("action.save")] {
      let button = all.first { $0.label == id }
      XCTAssertNotNil(button, "\(id) is not on the screen", file: file, line: line)
      if let frame = button?.frame {
        XCTAssertGreaterThanOrEqual(frame.minX, -0.5, "\(id) at \(width)", file: file, line: line)
        XCTAssertLessThanOrEqual(
          frame.maxX, width + 0.5, "\(id) at \(width)", file: file, line: line)
      }
    }
    // Nothing the editor draws stands left of the screen or right of it.
    for element in all where element.frame.width > 0 && element.frame.height > 0 {
      XCTAssertGreaterThanOrEqual(
        element.frame.minX, -0.5, "\(element.id) \(element.label) at \(width)", file: file,
        line: line)
      XCTAssertLessThanOrEqual(
        element.frame.maxX, width + 0.5, "\(element.id) \(element.label) at \(width)",
        file: file, line: line)
    }
    let asked = try XCTUnwrap(window.rootViewController as? any HostingSizing)
      .fitting(CGSize(width: width, height: .greatestFiniteMagnitude))
    XCTAssertLessThanOrEqual(
      asked.width, width + 0.5, "asked width at \(width)", file: file, line: line)
  }

  func testPhoneSheetFigmaMetrics() {
    XCTAssertEqual(PhoneEditorMetrics.horizontal, 16)
    XCTAssertEqual(PhoneEditorMetrics.vertical, 8)
    XCTAssertEqual(PhoneEditorMetrics.rowGap, 14)
    XCTAssertEqual(PhoneEditorMetrics.columnGap, 12)
    XCTAssertEqual(PhoneEditorMetrics.messageRadius, 10)
    XCTAssertEqual(PhoneEditorMetrics.messagePadding, 12)
    XCTAssertEqual(PhoneEditorMetrics.dot, 8)
    XCTAssertEqual(PhoneEditorMetrics.messageGap, 10)
    XCTAssertEqual(PhoneEditorMetrics.messageText, 12)
    XCTAssertEqual(FieldPlateMetrics.height, 46)
    XCTAssertEqual(FieldPlateMetrics.labelGap, 6)
  }

  func testPhoneSheetKeepsTheFourFigmaRows() throws {
    let editor = TransactionEditorModel(entry: try savedOperation(), environment: environment)
    let window = host(
      DetailsPanel(model: editor.draft, phoneSheet: true, arrangement: .column),
      size: CGSize(width: 402, height: 1800))
    let all = elements(in: window)
    // SwiftUI hands the walk no identifiers here, so the rows are told by the names over their
    // plates: the narrowest element with that name is the name itself.
    func frame(_ name: String) throws -> CGRect {
      try XCTUnwrap(
        all.filter { $0.label == name && $0.frame.width > 0 }.min {
          $0.frame.width < $1.frame.width
        }?
        .frame,
        "«\(name)» among \(all.map(\.label))")
    }
    let rows = [
      ["Сумма", "Дата"],
      ["Категория", "Оценка"],
      ["Счёт или карта", "Место"],
      ["Комментарий"],
    ]
    var previousBottom: CGFloat = 0
    for row in rows {
      let frames = try row.map { try frame($0) }
      let first = try XCTUnwrap(frames.first)
      XCTAssertGreaterThan(first.minY, previousBottom, "\(row)")
      if frames.count == 2 {
        XCTAssertEqual(first.midY, frames[1].midY, accuracy: 1, "\(row)")
        XCTAssertLessThan(first.maxX, frames[1].minX, "\(row)")
      }
      previousBottom = frames.map(\.maxY).max() ?? previousBottom
    }
    // The second column starts at the middle of the sheet: two equal columns 12 apart.
    let left = try frame("Сумма"), right = try frame("Дата")
    XCTAssertEqual(right.minX - left.minX, (402 - 12) / 2 + 12, accuracy: 1)
  }

  func testPhoneEditorOfSavedOperationKeepsItsOwnFields() throws {
    let editor = TransactionEditorModel(entry: try savedOperation(), environment: environment)
    let window = host(
      DetailsPanel(model: editor.draft, phoneSheet: true, arrangement: .column),
      size: CGSize(width: 402, height: 2200))
    let labels = elements(in: window).map(\.label)
    XCTAssertTrue(labels.contains("Сумма"), "the amount keeps its field: \(labels)")
    XCTAssertTrue(labels.contains("Разовое"), "«Разовое» stays: \(labels)")
    XCTAssertFalse(
      labels.contains(environment.language("entry.phone.title", table: "Entry")),
      "the new-record title does not belong to the editor")
  }

  func testNewPhonePanelFigmaBlocksAreInOrder() throws {
    let model = EntryDraftModel(environment: environment)
    let window = host(
      DetailsPanel(
        model: model, phoneSheet: true, newRecordSheet: true, offersTransfer: true,
        showsSave: true),
      size: CGSize(width: 402, height: 1800))
    let all = elements(in: window)
    func frame(label: String) throws -> CGRect {
      try XCTUnwrap(
        all.filter { $0.label == label && $0.frame.width > 0 }.min {
          $0.frame.width < $1.frame.width
        }?.frame,
        "«\(label)» among \(all.map(\.label))")
    }

    // SwiftUI hands identifiers of plain views to accessibility only as labels here, so the
    // blocks are found by their visible titles.
    var orderedFrames: [CGRect] = []
    orderedFrames.append(
      try frame(label: environment.language("entry.phone.title", table: "Entry")))
    orderedFrames.append(try frame(label: "Категория"))
    orderedFrames.append(
      try frame(label: environment.language("entry.phone.qualityTitle", table: "Entry")))
    for label in [
      environment.language("entry.phone.paymentMethod", table: "Entry"), "Дата", "Курс",
      "Комментарий",
    ] {
      orderedFrames.append(try frame(label: label))
    }
    let saveTitle: String = environment.language("entry.save", table: "Entry")
    let saves = all.filter { $0.label == saveTitle && $0.frame.width > 0 }
    let save = try XCTUnwrap(saves.max { $0.frame.width < $1.frame.width }?.frame, "«\(saveTitle)»")
    orderedFrames.append(save)
    for pair in zip(orderedFrames, orderedFrames.dropFirst()) {
      // Fields stand in pairs, so two neighbours may share a row.
      XCTAssertLessThanOrEqual(pair.0.minY, pair.1.minY)
    }

    let historyTitle: String = environment.language("entry.phone.historyTitle", table: "Entry")
    let historyElement = all.first { element in
      element.label == historyTitle && element.frame.height > 0
    }
    if let history: CGRect = historyElement?.frame {
      let category = try frame(label: "Категория")
      let quality = try frame(
        label: environment.language("entry.phone.qualityTitle", table: "Entry"))
      XCTAssertGreaterThan(history.minY, category.minY)
      XCTAssertLessThan(history.minY, quality.minY)
    }
  }

  func testTheEditorFitsAnIPhoneProMaxScreen() throws { try assertEditorFits(width: 440) }

  func testTheEditorFitsAnIPhoneProScreen() throws { try assertEditorFits(width: 402) }

  /// The toolbar of the phone has no «Палитра команд»: it is the list of keyboard shortcuts.
  func testThePhoneToolbarHasNoCommandPalette() throws {
    let size = CGSize(width: 402, height: 800)
    let window = host(
      NavigationStack {
        Color.clear.modifier(PhoneToolbar(deps: deps, router: PhoneRouter()))
      }, size: size)
    settle(window, passes: 60)
    let labels = elements(in: window).map(\.label)
    let recompute = environment.language("action.recompute")
    XCTAssertTrue(labels.contains(recompute), "the toolbar is on screen: \(labels)")
    XCTAssertFalse(labels.contains(QuestionsText.t("questions.menu.palette", environment)))
    XCTAssertFalse(elements(in: window).contains { $0.id == "toolbar.palette" })
  }
}

@MainActor
private protocol HostingSizing {
  func fitting(_ size: CGSize) -> CGSize
}

extension UIHostingController: HostingSizing {
  fileprivate func fitting(_ size: CGSize) -> CGSize { sizeThatFits(in: size) }
}
