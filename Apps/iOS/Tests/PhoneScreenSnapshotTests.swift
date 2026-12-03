import AppCore
import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

/// The main screens of the iPhone (402 pt wide) and the iPad (1366 × 1024) — Overview,
/// Operations, Planning, Debts, Capital and the editor of an operation with parts — over a
/// synthetic book drawn up to a fixed day, in three themes and in light and dark, compared with
/// the pictures kept in `Snapshots/` (`ScreenSnapshots`). To record the references again, run
/// these tests with `TEST_RUNNER_OHMYMONEY_RECORD_SNAPSHOTS=1` and look at the pictures before
/// committing them.
@MainActor
final class PhoneScreenSnapshotTests: XCTestCase {
  private struct Device {
    let name: String
    let size: CGSize
    let idiom: LayoutIdiom
    let referenceWidth: Int
  }

  private static let phone = Device(
    name: "phone", size: PhoneSize.regular, idiom: .phone,
    referenceWidth: ScreenSnapshots.ReferenceWidth.phone)
  private static let pad = Device(
    name: "pad", size: PadSize.landscape, idiom: .pad,
    referenceWidth: ScreenSnapshots.ReferenceWidth.tablet)

  private static let screens: [(String, PhoneScreen)] = [
    ("overview", .tab(.overview)), ("operations", .tab(.operations)),
    ("planning", .tab(.planning)), ("accounts", .tab(.accounts)), ("more", .tab(.more)),
    ("debts", .more(.debts)), ("capital", .more(.capital)),
  ]

  /// `language` marks the pictures of another language than Russian (`pad-01-en-light-debts`);
  /// `only` limits the walk to some screens, and then the editor is left out.
  private func run(
    _ device: Device, theme number: String, language: AppLanguage.Choice = .russian,
    only: Set<String>? = nil
  ) async throws {
    executionTimeAllowance = 300
    let id = try XCTUnwrap(ThemeID(rawValue: number))
    let harness = try await PhoneHarness.make(language: language, now: ScreenSnapshots.fixedNow)
    let tag = language == .russian ? "" : "-\(language == .english ? "en" : language.rawValue)"
    let before = harness.environment.theme.themeID
    harness.environment.theme.themeID = id
    for dark in [false, true] {
      let stem = "\(device.name)-\(number)\(tag)-\(dark ? "dark" : "light")"
      for (name, screen) in Self.screens where only?.contains(name) ?? true {
        let shown = PhoneScreenRegistry.open(
          screen, in: harness, size: device.size, dark: dark, idiom: device.idiom)
        await check(
          shown.window, "\(stem)-\(name)", device: device, harness: harness,
          requiresOperationRows: screen == .tab(.operations))
        harness.close(shown.window)
      }
      if only != nil { continue }
      if let entry = harness.sampleEntries.first(where: { $0.parts.count >= 3 })
        ?? harness.sampleEntries.first(where: { $0.parts.count == 2 })
      {
        let (window, _) = harness.host(
          EditTransactionSheet(entry: entry), size: device.size, dark: dark,
          idiom: device.idiom == .pad ? .pad : nil)
        await check(window, "\(stem)-editor", device: device, harness: harness)
        harness.close(window)
      } else {
        XCTFail("the synthetic book has no operation with parts")
      }
    }
    harness.environment.theme.themeID = before
    await harness.tearDown()
  }

  /// Takes the picture again until two in a row agree: a screen under load lays out late.
  private func check(
    _ window: UIWindow, _ name: String, device: Device, harness: PhoneHarness,
    requiresOperationRows: Bool = false
  ) async {
    var last: ScreenSnapshots.Pixels?
    var latest = Data()
    for _ in 0..<8 {
      harness.settle(window, passes: 12)
      let ready = await harness.waitForLoadingToFinish(window) {
        !requiresOperationRows || hasOperationDays(in: window, harness: harness)
      }
      guard ready else {
        XCTFail(
          "Snapshot \(name): not ready within 10 seconds "
            + "(visible progress indicator or missing Operations day rows)")
        return
      }
      guard let data = harness.picture(of: window).pngData() else { break }
      latest = data
      let pixels = ScreenSnapshots.pixels(fromPNG: data, width: device.referenceWidth)
      if let pixels, let last, last.height == pixels.height,
        ScreenSnapshots.compare(pixels, with: last, threshold: 4).differing == 0
      {
        break
      }
      last = pixels
    }
    ScreenSnapshots.verify(png: latest, name: name, width: device.referenceWidth, test: self)
  }

  /// Whether the list of «Операции» shows day rows on the screen. Asked of UIKit, not of the
  /// accessibility tree: a List's section header does not pass the day head's identifier on, so
  /// the day heads are found as the list's own cells within the picture.
  private func hasOperationDays(in window: UIWindow, harness: PhoneHarness) -> Bool {
    let picture = harness.pictureBounds(of: window)
    return collectionViews(in: window).contains { list in
      list.numberOfSections > 0
        && list.visibleCells.contains {
          !$0.isHidden && $0.convert($0.bounds, to: window).intersects(picture)
        }
    }
  }

  private func collectionViews(in view: UIView) -> [UICollectionView] {
    guard !view.isHidden, view.alpha > 0.01 else { return [] }
    let own = (view as? UICollectionView).map { [$0] } ?? []
    return own + view.subviews.flatMap { collectionViews(in: $0) }
  }


  /// Bypasses filtering and paging: a populated page in the app's `PhoneContent`, its entry slot
  /// empty the way the app leaves it, gets a viewport between its header and footer and draws its
  /// day rows on both iOS layouts. A bare `EmptyView` in that slot left the List no height.
  func testAPopulatedOperationsListHasAScrollingViewport() async throws {
    let harness = try await PhoneHarness.make(now: ScreenSnapshots.fixedNow)
    guard let snapshot = harness.compute.snapshot else {
      XCTFail("the synthetic pipeline must publish its first snapshot")
      await harness.tearDown()
      return
    }
    let page = TransactionListing.build(matching: .none, in: snapshot.ledger)
      .latestMonths(TransactionListing.monthsPerPage)
    XCTAssertFalse(page.days.isEmpty, "the viewport test must start with populated day sections")
    let deps = harness.deps
    for device in [Self.phone, Self.pad] {
      let (window, _) = harness.host(
        PhoneContent(deps: deps, actions: OperationActions()) {
          VStack(spacing: 0) {
            Text(verbatim: "Operations header")
            OperationDayCards(
              deps: deps, listing: page, selection: .constant([]),
              menu: { _ in EmptyView() }, primaryAction: { _ in }, deleteAction: { _ in })
            Text(verbatim: "Earlier operations footer")
          }
        } entry: {
          NoEntryLine()
        },
        size: device.size, idiom: device.idiom)
      let ready = await harness.waitForLoadingToFinish(window) {
        hasOperationDays(in: window, harness: harness)
      }
      XCTAssertTrue(ready, "\(device.name): a populated list must draw its day sections")
      XCTAssertGreaterThan(
        listViewportHeight(in: window, window: window), device.size.height / 2,
        "\(device.name): the Operations list must fill the space between header and footer")
      harness.close(window)
    }
    await harness.tearDown()
  }

  /// The tallest part of the window a list's collection view shows: the chips above it scroll
  /// sideways in a scroll view of their own, which says nothing of the list.
  private func listViewportHeight(in view: UIView, window: UIWindow) -> CGFloat {
    guard !view.isHidden, view.alpha > 0.01 else { return 0 }
    let own =
      view is UICollectionView
      ? view.convert(view.bounds, to: window).intersection(window.bounds).height : 0
    return max(own, view.subviews.map { listViewportHeight(in: $0, window: window) }.max() ?? 0)
  }

  /// The pipeline has already ended when these pages mount. Their first filtering must still
  /// get executor time and land rows, without another pipeline generation or a real clock.
  func testOperationsLoadsTheSyntheticBookOnPhoneAndPad() async throws {
    let harness = try await PhoneHarness.make(now: ScreenSnapshots.fixedNow)
    XCTAssertNotNil(
      harness.compute.snapshot, "the synthetic pipeline must publish its first snapshot")
    if let entry = harness.sampleEntries.first {
      XCTAssertNotNil(
        harness.store.entry(id: entry.id), "the pipeline must hand its ledger to TransactionsStore")
    } else {
      XCTFail("the synthetic book must contain operations")
    }
    // Paging uses months present in the ledger, not the wall clock. Separate a missing data
    // page from a List that has not yet mounted its cells after the spinner went away.
    if let snapshot = harness.compute.snapshot {
      let firstPage = try? await harness.compute.compute {
        TransactionListing.build(matching: .none, in: snapshot.ledger)
          .latestMonths(TransactionListing.monthsPerPage)
      }
      XCTAssertFalse(firstPage?.isEmpty ?? true, "the synthetic first page must contain sections")
      XCTAssertFalse(firstPage?.days.isEmpty ?? true, "the synthetic first page must contain days")
      XCTAssertGreaterThan(
        firstPage?.operationCount ?? 0, 0, "the synthetic first page must contain operations")
    }
    for device in [Self.phone, Self.pad] {
      let shown = PhoneScreenRegistry.open(
        .tab(.operations), in: harness, size: device.size, idiom: device.idiom)
      let loaded = await harness.waitForLoadingToFinish(shown.window) {
        hasOperationDays(in: shown.window, harness: harness)
      }
      XCTAssertTrue(
        loaded, "\(device.name) Operations did not mount its first day rows within 10 seconds")
      XCTAssertGreaterThan(
        listViewportHeight(in: shown.window, window: shown.window), device.size.height / 2,
        "\(device.name) Operations must allocate a viewport below the filters")
      // The day heads read their day and figure: the first one of the fixed day is «Сегодня».
      XCTAssertTrue(
        harness.leaves(of: shown.window).contains {
          $0.label.hasPrefix(harness.environment.language("common.today") + ",")
        }, "\(device.name) Operations must show the day rows of the synthetic book")
      harness.close(shown.window)
    }
    await harness.tearDown()
  }

  func testPhoneTheme01() async throws { try await run(Self.phone, theme: "01") }
  func testPhoneTheme09() async throws { try await run(Self.phone, theme: "09") }
  func testPhoneTheme15() async throws { try await run(Self.phone, theme: "15") }
  func testPadTheme01() async throws { try await run(Self.pad, theme: "01") }
  func testPadTheme09() async throws { try await run(Self.pad, theme: "09") }
  func testPadTheme15() async throws { try await run(Self.pad, theme: "15") }

  /// «Долги» on the iPad in English: its long labels once hung the layout.
  func testPadDebtsEnglishTheme01() async throws {
    try await run(Self.pad, theme: "01", language: .english, only: ["debts"])
  }
}
