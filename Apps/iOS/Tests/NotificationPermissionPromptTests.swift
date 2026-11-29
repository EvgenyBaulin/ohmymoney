import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

/// The explanation before the system asks for notifications, shown for real over a window.
/// Build 3.0.0 (35) was refused by App Review: on a fresh install the evening reminders raised
/// this sheet on the first pass, and building it threw inside UIKit, so the app died on launch.
@MainActor
final class NotificationPermissionPromptTests: XCTestCase {
  private var window: UIWindow?

  override func tearDown() async throws {
    window?.rootViewController?.dismiss(animated: false)
    window?.isHidden = true
    window = nil
    try await super.tearDown()
  }

  func testTheSheetIsBuiltWithoutThrowing() {
    for reason in [NotificationPermissionReason.evening, .place, .sync, .mac] {
      for settings in [false, true] {
        let controller = NotificationPermissionPrompt.makeController(
          reason, settings: settings, answer: { _ in })
        controller.loadViewIfNeeded()
        XCTAssertNotNil(Self.sheet(in: controller), "\(reason) settings \(settings)")
        XCTAssertTrue(controller.isModalInPresentation)
      }
    }
  }

  func testThePromptPresentsAndReturnsTheFirstAnswerOnce() async throws {
    let root = try makeWindowRoot()
    let waiting = Task { @MainActor in
      await NotificationPermissionPrompt.present(.evening, settings: false, on: root)
    }
    let presented = try await waitFor { root.presentedViewController }
    let sheet = try XCTUnwrap(Self.sheet(in: presented))
    sheet.rootView.answer(true)
    // A second tap while the sheet slides away must not resume the caller again.
    sheet.rootView.answer(false)
    let allowed = await waiting.value
    XCTAssertEqual(allowed, true)
    _ = try await waitFor { root.presentedViewController == nil ? true : nil }
  }

  func testLaterIsAnsweredAsNo() async throws {
    let root = try makeWindowRoot()
    let waiting = Task { @MainActor in
      await NotificationPermissionPrompt.present(.place, settings: true, on: root)
    }
    let presented = try await waitFor { root.presentedViewController }
    try XCTUnwrap(Self.sheet(in: presented)).rootView.answer(false)
    let allowed = await waiting.value
    XCTAssertEqual(allowed, false)
  }

  func testASheetTakenAwayWithoutAnAnswerResumesTheCallerWithNothing() async throws {
    let root = try makeWindowRoot()
    let waiting = Task { @MainActor in
      await NotificationPermissionPrompt.present(.evening, settings: false, on: root)
    }
    _ = try await waitFor { root.presentedViewController }
    root.dismiss(animated: false)
    let answer = await waiting.value
    XCTAssertNil(answer)
  }

  func testAParentThatCannotPresentResumesTheCallerWithNothing() async throws {
    let root = try makeWindowRoot()
    root.present(UIViewController(), animated: false)
    _ = try await waitFor { root.presentedViewController }
    // `root` is already presenting: UIKit refuses a second presentation with a log line only.
    let answer = await NotificationPermissionPrompt.present(.sync, settings: false, on: root)
    XCTAssertNil(answer)
  }

  private func makeWindowRoot() throws -> UIViewController {
    let scene = try XCTUnwrap(
      UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
    let window = UIWindow(windowScene: scene)
    let root = UIViewController()
    window.rootViewController = root
    window.makeKeyAndVisible()
    self.window = window
    return root
  }

  private static func sheet(
    in controller: UIViewController
  ) -> UIHostingController<NotificationPermissionSheet>? {
    if let host = controller as? UIHostingController<NotificationPermissionSheet> { return host }
    return controller.children.lazy
      .compactMap { $0 as? UIHostingController<NotificationPermissionSheet> }.first
  }

  private func waitFor<T>(
    _ condition: () -> T?, file: StaticString = #filePath, line: UInt = #line
  ) async throws -> T {
    for _ in 0..<200 {
      if let value = condition() { return value }
      try await Task.sleep(for: .milliseconds(25))
    }
    XCTFail("the condition did not come true in 5 s", file: file, line: line)
    throw CancellationError()
  }
}
