import AppCore
import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

/// The real root of the phone, `PhoneRoot`, hosted full screen on the iPhone simulator: its
/// `TabView`, the floating bar of the sections, the round «+» and the entry line, together. The
/// shell of `PhoneScreenRegistry` lays the bar straight under a page, so it cannot see what the
/// `TabView` between them does to the room at the bottom of each tab. The tests are in the
/// subclasses: `PhoneRootLayoutTests` (the end of each page) and `PhoneEntryFlowTests`.
@MainActor
class PhoneRootTestCase: XCTestCase {
  var harness: PhoneHarness!
  var window: UIWindow!
  var controller: UIViewController!
  var size: CGSize = .zero

  /// The day the book is drawn up to: the fixed day of the pictures, unless a class says not.
  class var fixedNow: Date? { ScreenSnapshots.fixedNow }

  override func setUp() async throws {
    self.executionTimeAllowance = 300
    harness = try await PhoneHarness.make(now: Self.fixedNow)
    size = UIScreen.main.bounds.size
    XCTAssertEqual(UIDevice.current.userInterfaceIdiom, .phone, "an iPhone simulator is needed")
    openTheRoot()
  }

  /// A fresh root in a window of the whole screen, on «Обзор».
  func openTheRoot() {
    if let window { harness.close(window) }
    let root = PhoneRoot(deps: harness.deps, session: harness.session, lock: harness.lock)
    (window, controller) = harness.host(root, size: size)
    window.makeKey()
    harness.settleStable(window)
  }

  override func tearDown() async throws {
    UIApplication.shared.sendAction(
      #selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
    await harness?.tearDown()
    harness = nil
    window = nil
    controller = nil
  }

  var environment: AppEnvironment { harness.environment }

  var barTitles: [String] {
    [
      environment.language("section.overview"),
      environment.language("section.operations"),
      environment.language("section.planning"),
      environment.language("accounts.section.accounts", table: "Accounts"),
      environment.language("phone.tab.more", table: "Phone"),
    ]
  }

  var plusTitle: String { environment.language("phone.entry.new", table: "Phone") }

  /// The five items of the bar, the narrowest of each name near the bottom of the screen.
  func barItems(_ leaves: [AXLeaf]) -> [AXLeaf] {
    let near = leaves.filter {
      barTitles.contains($0.label) && $0.isControl && $0.frame.maxY > size.height - 120
    }
    return Dictionary(grouping: near, by: \.label).values.compactMap { same in
      same.min { $0.frame.width < $1.frame.width }
    }
  }

  /// The top edge of the bar's pill: its tabs stand inside it, 5 from its top.
  func barTop(_ leaves: [AXLeaf]) -> CGFloat? {
    barItems(leaves).map(\.frame.minY).min().map { $0 - PhoneMetrics.barPaddingVertical }
  }

  func openTab(_ title: String) async throws {
    let item = try XCTUnwrap(
      barItems(harness.leaves(of: window)).first { $0.label == title }, "«\(title)» in the bar")
    XCTAssertTrue(item.element.accessibilityActivate(), "«\(title)» answers a tap")
    harness.settleStable(window)
    _ = await harness.waitForLoadingToFinish(window)
    harness.settleStable(window)
  }

  /// Every scroll view that scrolls up and down, scrolled to its very end.
  func scrollEverythingToTheEnd() {
    var scrolls: [UIScrollView] = []
    func collect(_ view: UIView) {
      guard !view.isHidden, view.alpha > 0.01 else { return }
      if let scroll = view as? UIScrollView, scroll.bounds.height > 200,
        scroll.contentSize.width <= scroll.bounds.width + 1
      {
        scrolls.append(scroll)
      }
      view.subviews.forEach(collect)
    }
    collect(window)
    for scroll in scrolls {
      // A lazy list grows as its rows are made: scrolled again until its end stands still.
      var last = CGFloat.nan
      for _ in 0..<40 {
        let end = max(
          -scroll.adjustedContentInset.top,
          scroll.contentSize.height + scroll.adjustedContentInset.bottom - scroll.bounds.height)
        scroll.setContentOffset(CGPoint(x: scroll.contentOffset.x, y: end), animated: false)
        harness.settle(window, passes: 2)
        if end == last { break }
        last = end
      }
    }
    harness.settleStable(window)
  }

  /// What the page shows at the end of its scroll: neither under the bar nor under the «+».
  func assertTheEndClearsTheChrome(_ page: String) {
    let leaves = harness.leaves(of: window)
    guard let top = barTop(leaves) else {
      XCTFail("\(page): the bar is not on screen")
      return
    }
    let bar = barItems(leaves)
    let plus = leaves.first { $0.label == plusTitle }
    let content = leaves.filter { leaf in
      leaf.frame.height >= 1 && leaf.frame.maxY > 0 && leaf.label != plusTitle
        && !bar.contains { $0.element === leaf.element }
        && !leaf.identifier.hasPrefix("history.")
    }
    for leaf in content where leaf.frame.maxY > top + 0.5 {
      XCTFail(
        "\(page): «\(leaf.label.prefix(40))» ends at \(Int(leaf.frame.maxY)), under the bar"
          + " from \(Int(top))")
    }
    if let plus {
      for leaf in content
      where leaf.frame.maxY > plus.frame.minY + 0.5 && leaf.frame.maxX > plus.frame.minX
        && leaf.frame.minX < plus.frame.maxX
      {
        XCTFail(
          "\(page): «\(leaf.label.prefix(40))» ends at \(Int(leaf.frame.maxY)), under the «+»"
            + " from \(Int(plus.frame.minY))")
      }
    }
    harness.attachPicture(of: window, named: "end-\(page)", to: self)
  }
}

/// The end of every page of the phone clears the floating bar and the round «+».
@MainActor
final class PhoneRootLayoutTests: PhoneRootTestCase {
  /// «при скролле, например в «Ещё», почему-то съедается нижняя часть»: the end of every tab
  /// scrolls out from under the floating bar and the «+».
  func testTheEndOfEveryTabScrollsClearOfTheBarAndThePlus() async throws {
    for title in barTitles {
      try await openTab(title)
      scrollEverythingToTheEnd()
      assertTheEndClearsTheChrome(title)
    }
  }

  /// A page pushed in «Ещё» (the settings) keeps the same room under its end.
  func testAPagePushedInMoreScrollsClearOfTheBar() async throws {
    try await openTab(environment.language("phone.tab.more", table: "Phone"))
    let settings = environment.language("settings.title", table: "Settings")
    let row = try XCTUnwrap(
      harness.leaves(of: window).first { $0.label.hasPrefix(settings) && $0.isControl },
      "the row of the settings")
    XCTAssertTrue(row.element.accessibilityActivate())
    harness.settleStable(window)
    scrollEverythingToTheEnd()
    assertTheEndClearsTheChrome("settings")
  }
}
