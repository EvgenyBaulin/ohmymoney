import AppKit
import SwiftUI
import XCTest

@testable import OhMyMoney

@MainActor
final class NeutralControlStyleTests: XCTestCase {
  func testAutomaticAndExplicitButtonsUseNeutralPlateInInactiveWindow() throws {
    let theme = AppThemeColors.fallback
    let host = NSHostingView(rootView:
      HStack(spacing: 20) {
        Button("Automatic action") {}.accessibilityLabel("Automatic action")
        Button("Row action") {}.buttonStyle(.rowAction).accessibilityLabel("Row action")
      }
      .padding(20)
      .themed(theme, accent: .theme)
    )
    let window = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 400, height: 100),
      styleMask: [.titled], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.appearance = NSAppearance(named: .aqua)
    window.contentView = host
    defer { window.contentView = nil; window.close() }
    window.orderFront(nil)
    host.layoutSubtreeIfNeeded()
    RunLoop.main.run(until: Date().addingTimeInterval(0.1))

    var labels: [String] = []
    func walk(_ value: Any) {
      guard let object = value as? NSObject else { return }
      if object.responds(to: NSSelectorFromString("accessibilityLabel")),
        let label = object.value(forKey: "accessibilityLabel") as? String {
        labels.append(label)
      }
      if object.responds(to: NSSelectorFromString("accessibilityChildren")) {
        for child in object.value(forKey: "accessibilityChildren") as? [Any] ?? [] { walk(child) }
      }
    }
    walk(host)
    XCTAssertTrue(labels.contains("Automatic action"))
    XCTAssertTrue(labels.contains("Row action"))

    let bitmap = try XCTUnwrap(host.bitmapImageRepForCachingDisplay(in: host.bounds))
    host.cacheDisplay(in: host.bounds, to: bitmap)
    let expected = try XCTUnwrap(NSColor(theme.fillNeutral).usingColorSpace(.deviceRGB))
    var matches = [0, 0]
    for y in 0..<bitmap.pixelsHigh {
      for x in 0..<bitmap.pixelsWide {
        guard let color = bitmap.colorAt(x: x, y: y)?.usingColorSpace(.deviceRGB) else { continue }
        if abs(color.redComponent - expected.redComponent) < 0.02,
          abs(color.greenComponent - expected.greenComponent) < 0.02,
          abs(color.blueComponent - expected.blueComponent) < 0.02 {
          matches[x < bitmap.pixelsWide / 2 ? 0 : 1] += 1
        }
      }
    }
    XCTAssertGreaterThan(matches[0], 100)
    XCTAssertGreaterThan(matches[1], 100)
  }
}
