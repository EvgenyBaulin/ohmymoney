import AppCore
import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

/// Every screen of the phone (`PhoneScreen.all`) at the widths of the phones iOS 26 runs on —
/// 375, 402 and 440 pt — and at the largest size of the text, on a synthetic book and an empty
/// one: nothing wider than the screen or cut at its sides, every control at least 44 pt, the
/// round «+» and the bar of the sections not on top of each other; and no Mac element anywhere.
/// The screens are walked through the accessibility tree, the only place the frames of SwiftUI
/// text and buttons can be read from.
@MainActor
final class PhoneScreenLayoutTests: XCTestCase {
  private var harness: PhoneHarness!

  override func setUp() async throws {
    harness = try await PhoneHarness.make()
  }

  override func tearDown() async throws {
    await harness.tearDown()
    harness = nil
  }

  private var audit: PhoneLayoutAudit { PhoneLayoutAudit(harness: harness) }

  private func walk(
    size: CGSize, fontSize: AppFontSize = .regular, dark: Bool = false, idiom: LayoutIdiom = .phone,
    accessibility5: Bool = false, file: StaticString = #filePath, line: UInt = #line
  ) {
    harness.environment.theme.fontSize = accessibility5 ? .system : fontSize
    harness.contentSize = accessibility5 ? .accessibilityExtraExtraExtraLarge : nil
    for screen in PhoneScreen.all {
      let shown = PhoneScreenRegistry.open(
        screen, in: harness, size: size, dark: dark, idiom: idiom)
      let layout = audit.problems(
        shown, size: size, reachesRightMargin: idiom == .phone && screen == .tab(.overview))
      let mac = audit.macElements(shown)
      harness.close(shown.window)
      let where_ = "\(screen) at \(Int(size.width)) pt, \(accessibility5 ? "AX5" : "\(fontSize)")"
      if PhoneLayoutKnownIssues.contains(
        screen, width: size.width, idiom: idiom, largestText: fontSize == .xlarge,
        accessibility5: accessibility5)
      {
        XCTAssertFalse(
          layout.isEmpty, "\(where_) fits now: take it out of PhoneLayoutKnownIssues",
          file: file, line: line)
      } else {
        XCTAssertTrue(
          layout.isEmpty, "\(where_): \(layout.joined(separator: "; "))", file: file, line: line)
      }
      XCTAssertTrue(
        mac.isEmpty, "\(screen) shows Mac elements: \(mac.joined(separator: "; "))",
        file: file, line: line)
    }
  }

  func testOverviewHeaderHasOneActionWithAFingerTargetAt375AndAX5() throws {
    harness.environment.theme.fontSize = .system
    harness.contentSize = .accessibilityExtraExtraExtraLarge
    let title = harness.environment.language("overview.edit", table: "Overview")
    let screen = OverviewScreen()
    let shown = harness.host(
      PhoneScreenHeader(title: harness.environment.language("section.overview")) {
        OverviewTitleActions(deps: harness.deps, screen: screen, router: PhoneRouter())
      }, size: PhoneSize.narrow)
    defer { harness.close(shown.window) }
    let controls = harness.leaves(of: shown.window).filter(\.isControl)
    XCTAssertEqual(controls.count, 1)
    let edit = try XCTUnwrap(controls.first { $0.label == title })
    XCTAssertGreaterThanOrEqual(edit.frame.width, 44 - 0.5)
    XCTAssertGreaterThanOrEqual(edit.frame.height, 44 - 0.5)
    XCTAssertGreaterThanOrEqual(edit.frame.minX, 0)
    XCTAssertLessThanOrEqual(edit.frame.maxX, 375)
  }

  func testEveryScreenFitsAPhone375WideAtTheUsualTextSize() {
    executionTimeAllowance = 300
    walk(size: PhoneSize.narrow)
  }

  func testEveryScreenFitsAPhone402WideAtTheUsualTextSize() {
    executionTimeAllowance = 300
    walk(size: PhoneSize.regular)
  }

  func testEveryScreenFitsAPhone440WideAtTheUsualTextSize() {
    executionTimeAllowance = 300
    walk(size: PhoneSize.wide)
  }

  func testEveryScreenFitsAPhone375WideAtTheLargestTextSize() {
    executionTimeAllowance = 300
    walk(size: PhoneSize.narrow, fontSize: .xlarge)
  }

  func testEveryScreenFitsAPhone402WideAtTheLargestTextSize() {
    executionTimeAllowance = 300
    walk(size: PhoneSize.regular, fontSize: .xlarge)
  }

  func testEveryScreenFitsAPhone440WideAtTheLargestTextSize() {
    executionTimeAllowance = 300
    walk(size: PhoneSize.wide, fontSize: .xlarge)
  }

  /// «Как в системе» at the largest accessibility size of the device (AX5): the same walk, with
  /// the text five steps beyond «Очень крупный».
  func testEveryScreenFitsAPhone375WideAtTheSystemsAX5TextSize() {
    executionTimeAllowance = 600
    walk(size: PhoneSize.narrow, accessibility5: true)
  }

  func testEveryScreenFitsAPhone402WideAtTheSystemsAX5TextSize() {
    executionTimeAllowance = 600
    walk(size: PhoneSize.regular, accessibility5: true)
  }

  func testEveryScreenFitsAnIPadPro12_9InEveryWindowSize() {
    executionTimeAllowance = 300
    for size in PadSize.all { walk(size: size, idiom: .pad) }
  }

  /// Regression: the accessible step «От 0 до 2» of the comparison chart's numeric axis began one
  /// unit before the plot and so left the screen's left edge on wide iPads.
  func testAnalyticsFitsWideIPadsOnFirstPresentation() {
    for width: CGFloat in [1024, 1366] {
      let size = CGSize(width: width, height: 1024)
      let shown = PhoneScreenRegistry.open(.more(.analytics), in: harness, size: size, idiom: .pad)
      let problems = audit.problems(shown, size: size)
      harness.close(shown.window)
      XCTAssertTrue(
        problems.isEmpty, "Analytics at \(width) pt: \(problems.joined(separator: "; "))")
    }
  }

  func testEveryScreenFitsAPhoneInTheDarkTheme() {
    executionTimeAllowance = 300
    walk(size: PhoneSize.regular, dark: true)
  }
}

/// The same walk over a book with nothing in it: the empty state of every screen.
@MainActor
final class PhoneScreenEmptyBookTests: XCTestCase {
  func testEveryScreenOfAnEmptyBookFitsAPhone375Wide() async throws {
    executionTimeAllowance = 300
    let harness = try await PhoneHarness.make(withData: false)
    let audit = PhoneLayoutAudit(harness: harness)
    for screen in PhoneScreen.all {
      let shown = PhoneScreenRegistry.open(screen, in: harness, size: PhoneSize.narrow)
      let layout = audit.problems(shown, size: PhoneSize.narrow)
      harness.close(shown.window)
      if PhoneLayoutKnownIssues.contains(screen, width: PhoneSize.narrow.width, idiom: .phone) {
        continue
      }
      XCTAssertTrue(layout.isEmpty, "\(screen), empty book: \(layout.joined(separator: "; "))")
    }
    await harness.tearDown()
  }
}

/// A picture of every screen, light and dark, kept with the result for the owner's eye (the
/// attachments of the test in the result bundle), and the Russian and English of the busiest.
@MainActor
final class PhoneScreenPictureTests: XCTestCase {
  private func pictures(
    dark: Bool, language: AppLanguage.Choice, screens: [PhoneScreen]
  ) async throws {
    executionTimeAllowance = 300
    let harness = try await PhoneHarness.make(language: language)
    for screen in screens {
      let shown = PhoneScreenRegistry.open(
        screen, in: harness, size: PhoneSize.regular, dark: dark)
      harness.attachPicture(
        of: shown.window,
        named: "\(screen) iPhone 402 \(dark ? "dark" : "light") \(language.rawValue)", to: self)
      harness.close(shown.window)
    }
    await harness.tearDown()
  }

  func testPicturesOfEveryScreenInTheLightTheme() async throws {
    try await pictures(dark: false, language: .russian, screens: PhoneScreen.all)
  }

  func testPicturesOfEveryScreenInTheDarkTheme() async throws {
    try await pictures(dark: true, language: .russian, screens: PhoneScreen.all)
  }

  func testPicturesOfTheTabsAndMoreInEnglish() async throws {
    try await pictures(
      dark: false, language: .english,
      screens: PhoneTab.allCases.map(PhoneScreen.tab) + [.more(.settings), .more(.debts)])
  }
}

/// Controls a finger can hit: no screen may gain a control smaller than 44 × 44 pt. The ones it
/// has are the baseline (`PhoneTouchTargetBaseline`) and are listed in the attachment of the test
/// for whoever fixes them.
@MainActor
final class PhoneScreenTouchTargetTests: XCTestCase {
  /// The small orange pill and its neighbours must draw exactly as before target expansion.
  func testExpandedSummaryPillPreservesDrawingAndHasFortyFourPointAccessibilityFrame() async throws
  {
    let harness = try await PhoneHarness.make()
    func fixture(expanded: Bool) -> some View {
      HStack(spacing: 12) {
        Text("Итоги октября готовы")
        let button = Button("Открыть") {}.buttonStyle(.borderedProminent).controlSize(.small)
        if expanded {
          Button {
          } label: {
            PhoneSmallButtonLabel(title: "Открыть", prominent: true)
          }
          .buttonStyle(.plain)
          .phoneTouchLayout(height: 25)
          .accessibilityLabel("Открыть")
          .accessibilityIdentifier("pill")
        } else {
          button.accessibilityIdentifier("pill")
        }
        Text("Рядом")
      }
      // Match the inherited Overview font and card, not the system-default font in isolation.
      .appFont(.body)
      .contentCard()
      .frame(maxWidth: .infinity, maxHeight: .infinity)
      .background(Color.white)
    }
    let original = harness.host(fixture(expanded: false), size: PhoneSize.regular)
    let before = harness.picture(of: original.window).pngData()
    harness.close(original.window)
    let expanded = harness.host(fixture(expanded: true), size: PhoneSize.regular)
    let after = harness.picture(of: expanded.window).pngData()
    XCTAssertNotNil(before)
    XCTAssertEqual(before, after, "Expanding the target must not change any drawn pixels")
    let pill = harness.leaves(of: expanded.window).first { $0.label == "Открыть" && $0.isControl }
    XCTAssertNotNil(pill)
    if let pill {
      XCTAssertGreaterThanOrEqual(pill.frame.width, 44)
      XCTAssertGreaterThanOrEqual(pill.frame.height, 44)
    }
    harness.close(expanded.window)
    await harness.tearDown()
  }

  func testNoScreenGainsAControlUnderFortyFourPoints() async throws {
    executionTimeAllowance = 300
    // The book is laid out on the fixed day of the snapshots: on a real day «Планирование»
    // shows other payments due, and the count of its small buttons moved with the calendar.
    let harness = try await PhoneHarness.make(now: ScreenSnapshots.fixedNow)
    let audit = PhoneLayoutAudit(harness: harness)
    var report: [String] = []
    for screen in PhoneScreen.all {
      let shown = PhoneScreenRegistry.open(screen, in: harness, size: PhoneSize.regular)
      let small = audit.smallControls(shown)
      harness.close(shown.window)
      report.append("\(screen): \(small.count)")
      report += small.map { "    \($0)" }
      let allowed = PhoneTouchTargetBaseline.counts[screen.description] ?? 0
      XCTAssertLessThanOrEqual(
        small.count, allowed,
        "\(screen) has \(small.count) controls under 44 pt, the baseline allows \(allowed): \(small.joined(separator: "; "))"
      )
    }
    let attachment = XCTAttachment(string: report.joined(separator: "\n"))
    attachment.name = "small controls"
    attachment.lifetime = .keepAlways
    add(attachment)
    await harness.tearDown()
  }
}

/// The phone summary exposes compact payment menus and both weeks without horizontal scrolling.
@MainActor
final class PhonePlanningButtonsTests: XCTestCase {
  func testPaymentsAreMenuRowsAndTheRibbonHasTwoWeeksAtEveryPhoneWidth() async throws {
    executionTimeAllowance = 300
    for language in [AppLanguage.Choice.russian, .english] {
      let harness = try await PhoneHarness.make(language: language, now: ScreenSnapshots.fixedNow)
      let environment = harness.environment
      let titles = [
        environment.language("scheduled.markAsPaid", table: "Planning"),
        environment.language("scheduled.skip", table: "Planning"),
      ]
      for size in PhoneSize.all {
        let shown = PhoneScreenRegistry.open(.tab(.planning), in: harness, size: size)
        let leaves = harness.leaves(of: shown.window, in: shown.content)
        // SwiftUI hands the walk no identifiers: a day is told by its spoken date («16 ноября»,
        // «November 16»), a payment by its one line «name · date, amount».
        let datePattern =
          language == .russian ? #"^\d{1,2} [а-яё]+(:|$)"# : #"^[A-Z][a-z]+ \d{1,2}(:|$)"#
        // A day with a plan is a button whose hit area reaches past its cell, so the days are
        // put in rows by their middles, then left to right.
        let heading = environment.language("layout.ribbon.phoneTitle", table: "Planning")
        let dated = leaves.filter {
          $0.label != heading && $0.label.range(of: datePattern, options: .regularExpression) != nil
        }
        let days = dated.sorted { $0.frame.midY < $1.frame.midY }.prefix(14)
          .sorted {
            (($0.frame.midY / 8).rounded(), $0.frame.minX) < (
              ($1.frame.midY / 8).rounded(), $1.frame.minX
            )
          }
        let ribbonBottom = days.map(\.frame.maxY).max() ?? 0
        let limitTop =
          leaves.filter { $0.label.contains(" / ") && $0.frame.minY > ribbonBottom }
          .map(\.frame.minY).min() ?? .greatestFiniteMagnitude
        let rows = leaves.filter {
          $0.isControl && $0.label.contains(" · ") && $0.frame.minY > ribbonBottom
            && $0.frame.maxY < limitTop
        }
        XCTAssertFalse(rows.isEmpty, "no payment menu at \(size.width) pt")
        XCTAssertLessThanOrEqual(rows.count, 3)
        for row in rows {
          XCTAssertGreaterThanOrEqual(row.frame.height, 44 - 0.5)
          XCTAssertGreaterThanOrEqual(row.frame.width, 44 - 0.5)
        }
        if let last = rows.map(\.frame.maxY).max() {
          let inline = leaves.filter {
            titles.contains($0.label) && $0.isControl && $0.frame.minY < last
          }
          XCTAssertTrue(inline.isEmpty, "payment actions belong in the row menu")
        }
        XCTAssertEqual(days.count, 14, "all days are visible at \(size.width) pt")
        if days.count == 14 {
          for week in [Array(days.prefix(7)), Array(days.suffix(7))] {
            let center = try XCTUnwrap(week.first).frame.midY
            for day in week {
              XCTAssertEqual(day.frame.midY, center, accuracy: 1.5, "seven days in each row")
              XCTAssertFalse(day.scrollsSideways)
              if day.isControl {
                XCTAssertGreaterThanOrEqual(day.frame.width, 44 - 0.5)
                XCTAssertGreaterThanOrEqual(day.frame.height, 44 - 0.5)
              }
            }
          }
          XCTAssertGreaterThan(days[7].frame.midY, days[0].frame.midY)
        }
        harness.close(shown.window)
      }
      await harness.tearDown()
    }
  }
}
