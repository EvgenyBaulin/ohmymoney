import AppCore
import AppDatabase
import SwiftUI
import UIKit
import XCTest

@testable import OhMyMoney

/// The App Store pictures of the iPhone and iPad: the five main screens over a synthetic book,
/// light theme 01, in Russian and in English, at the exact pixel size the store takes (iPhone
/// 440 × 956 pt at 3× = 1320 × 2868; iPad 1032 × 1376 pt at 2× = 2064 × 2752).
///
/// It is an export, not a check, and it is off in `make test-ios`: without
/// `OHMYMONEY_EXPORT_SCREENS=1` in the host's environment (`TEST_RUNNER_OHMYMONEY_EXPORT_SCREENS=1`
/// for `xcodebuild`) every method returns at once and passes. The files land in the host's
/// temporary directory, `…/tmp/store-screens/<iphone|ipad>/<ru|en>/0N-<screen>.png`; the folder
/// is printed in the log.
@MainActor
final class StoreScreenshotExport: XCTestCase {
  private static var enabled: Bool {
    ProcessInfo.processInfo.environment["OHMYMONEY_EXPORT_SCREENS"] == "1"
  }

  private struct Device {
    let folder: String
    let size: CGSize
    let scale: CGFloat
    let idiom: LayoutIdiom
  }

  private static let phone = Device(
    folder: "iphone", size: CGSize(width: 440, height: 956), scale: 3, idiom: .phone)
  private static let pad = Device(
    folder: "ipad", size: CGSize(width: 1_032, height: 1_376), scale: 2, idiom: .pad)

  private static let screens: [(String, PhoneScreen)] = [
    ("01-overview", .tab(.overview)), ("02-operations", .tab(.operations)),
    ("03-planning", .tab(.planning)), ("04-capital", .more(.capital)),
    ("05-debts", .more(.debts)),
  ]

  private func export(_ device: Device, _ language: AppLanguage.Choice, dark: Bool) async throws {
    guard Self.enabled else { return }
    executionTimeAllowance = 300
    let code = language == .english ? "en" : "ru"
    let folder = FileManager.default.temporaryDirectory
      .appendingPathComponent("store-screens", isDirectory: true)
      .appendingPathComponent(device.folder, isDirectory: true)
      .appendingPathComponent("\(code)-\(dark ? "dark" : "light")", isDirectory: true)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let harness = try await PhoneHarness.make(language: language, now: ScreenSnapshots.fixedNow)
    // «Операции» lists what the database holds, not the pipeline's book: the same book is
    // written into the test database too, or the list would stand empty.
    let set = SampleDataGenerator(seed: 20_261_112).generate(
      months: 6, endingOn: harness.environment.today, calendar: .system, language: code
    ).withEveryFeature(seed: 20_261_112, calendar: .system, language: code)
    try XCTUnwrap(harness.environment.transactions).insert(HistoryBatch(sample: set))
    let before = harness.environment.theme.themeID
    harness.environment.theme.themeID = try XCTUnwrap(ThemeID(rawValue: "01"))
    for (name, screen) in Self.screens {
      let shown = PhoneScreenRegistry.open(
        screen, in: harness, size: device.size, dark: dark, idiom: device.idiom)
      // Lists fill and headers fade in after the first layout: give the run loop real time.
      for _ in 0..<5 {
        try await Task.sleep(for: .milliseconds(600))
        harness.settle(shown.window, passes: 20)
      }
      harness.settleStable(shown.window)
      let image = picture(of: shown.window, harness: harness, scale: device.scale)
      let data = try XCTUnwrap(image.pngData())
      try data.write(to: folder.appendingPathComponent(name + ".png"))
      harness.close(shown.window)
    }
    harness.environment.theme.themeID = before
    await harness.tearDown()
    print("STORE-SCREENS: \(folder.path)")
  }

  /// The window drawn at the store's scale, not the simulator screen's.
  private func picture(of window: UIWindow, harness: PhoneHarness, scale: CGFloat) -> UIImage {
    let format = UIGraphicsImageRendererFormat()
    format.scale = scale
    format.opaque = true
    return UIGraphicsImageRenderer(bounds: harness.pictureBounds(of: window), format: format)
      .image { _ in window.drawHierarchy(in: window.bounds, afterScreenUpdates: true) }
  }

  func testPhoneRussianLight() async throws { try await export(Self.phone, .russian, dark: false) }
  func testPhoneRussianDark() async throws { try await export(Self.phone, .russian, dark: true) }
  func testPhoneEnglishLight() async throws { try await export(Self.phone, .english, dark: false) }
  func testPhoneEnglishDark() async throws { try await export(Self.phone, .english, dark: true) }
  func testPadRussianLight() async throws { try await export(Self.pad, .russian, dark: false) }
  func testPadRussianDark() async throws { try await export(Self.pad, .russian, dark: true) }
  func testPadEnglishLight() async throws { try await export(Self.pad, .english, dark: false) }
  func testPadEnglishDark() async throws { try await export(Self.pad, .english, dark: true) }
}
