import AppKit
import SwiftUI
import XCTest

@testable import OhMyMoney

@MainActor
final class NeutralControlStyleTests: XCTestCase {
  func testCheckboxesKeepNeutralPlateAndCheckboxSemantics() throws {
    try assertNeutralControls(
      HStack(spacing: 20) {
        Toggle("Synthetic one-off", isOn: .constant(true))
          .neutralCheckbox()
        Toggle("Synthetic archive", isOn: .constant(false))
          .neutralCheckbox()
      },
      expected: [("Synthetic one-off", "AXCheckBox"), ("Synthetic archive", "AXCheckBox")])
  }

  func testAccountActionsBypassNativeBorderedStyles() throws {
    try assertNeutralControls(
      AccountActionRow(actions: [
        .init(
          id: "synthetic.transfer", title: "Synthetic transfer", symbol: "arrow.left.arrow.right",
          run: {}),
        .init(
          id: "synthetic.reconcile", title: "Synthetic reconcile", symbol: "checkmark", run: {}),
      ]),
      expected: [("Synthetic transfer", "AXButton"), ("Synthetic reconcile", "AXButton")],
      // The transfer action is the accent one on purpose; only the quiet one wears the plate.
      plateHalves: [1])
  }

  func testFieldMenuUsesNeutralPlateWithoutPlatedFlag() throws {
    try assertNeutralControls(
      HStack(spacing: 20) {
        FieldMenu(selection: .constant(1), title: "First", label: "Synthetic first", plated: false)
        {
          Text("First").tag(1)
        }
        FieldMenu(selection: .constant(2), title: "Second", label: "Synthetic second", plated: true)
        {
          Text("Second").tag(2)
        }
      },  // A SwiftUI menu publishes no accessibility children to this walk, so only the plates
      // are measured.
      expected: [])
  }

  private func assertNeutralControls<Content: View>(
    _ content: Content, expected: [(String, String?)], plateHalves: [Int] = [0, 1]
  ) throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let theme = AppThemeColors.fallback
    // dependencies: none needed, plain controls styled by the theme alone.
    let host = NSHostingView(rootView: content.padding(20).themed(theme, accent: .theme))
    let window = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 520, height: 120),
      styleMask: [.titled], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.appearance = NSAppearance(named: .aqua)
    window.contentView = host
    defer { window.contentView = nil; window.close() }
    window.orderFront(nil)
    host.layoutSubtreeIfNeeded()
    RunLoop.main.run(until: Date().addingTimeInterval(0.1))

    var elements: [(String, String)] = []
    func walk(_ value: Any) {
      guard let object = value as? NSObject else { return }
      if object.responds(to: NSSelectorFromString("accessibilityLabel")),
        object.responds(to: NSSelectorFromString("accessibilityRole")),
        let label = object.value(forKey: "accessibilityLabel") as? String,
        let role = object.value(forKey: "accessibilityRole") as? String
      {
        elements.append((label, role))
      }
      if object.responds(to: NSSelectorFromString("accessibilityChildren")) {
        for child in object.value(forKey: "accessibilityChildren") as? [Any] ?? [] { walk(child) }
      }
    }
    walk(host)
    for (label, role) in expected {
      XCTAssertTrue(elements.contains { $0.0 == label && (role == nil || $0.1 == role) }, label)
    }
    let bitmap = try XCTUnwrap(host.bitmapImageRepForCachingDisplay(in: host.bounds))
    host.cacheDisplay(in: host.bounds, to: bitmap)
    let color = try XCTUnwrap(NSColor(theme.fillNeutral).usingColorSpace(.sRGB))
    var matches = [0, 0]
    for y in 0..<bitmap.pixelsHigh {
      for x in 0..<bitmap.pixelsWide {
        // The pixel is read in the bitmap's own space: converting it again shifts the grey.
        guard let pixel = bitmap.colorAt(x: x, y: y) else { continue }
        if abs(pixel.redComponent - color.redComponent) < 0.02,
          abs(pixel.greenComponent - color.greenComponent) < 0.02,
          abs(pixel.blueComponent - color.blueComponent) < 0.02
        {
          matches[x < bitmap.pixelsWide / 2 ? 0 : 1] += 1
        }
      }
    }
    // A plate covers thousands of pixels; text and edges alone never reach this.
    for half in plateHalves { XCTAssertGreaterThan(matches[half], 1000, "half \(half)") }
  }

  func testAutomaticAndExplicitButtonsUseNeutralPlateInInactiveWindow() throws {
    try TestEnvironment.requireSwiftUIAccessibility()
    let theme = AppThemeColors.fallback
    // dependencies: none needed, plain controls styled by the theme alone.
    let host = NSHostingView(
      rootView:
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
        let label = object.value(forKey: "accessibilityLabel") as? String
      {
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
    let expected = try XCTUnwrap(NSColor(theme.fillNeutral).usingColorSpace(.sRGB))
    var matches = [0, 0]
    for y in 0..<bitmap.pixelsHigh {
      for x in 0..<bitmap.pixelsWide {
        guard let color = bitmap.colorAt(x: x, y: y) else { continue }
        if abs(color.redComponent - expected.redComponent) < 0.02,
          abs(color.greenComponent - expected.greenComponent) < 0.02,
          abs(color.blueComponent - expected.blueComponent) < 0.02
        {
          matches[x < bitmap.pixelsWide / 2 ? 0 : 1] += 1
        }
      }
    }
    XCTAssertGreaterThan(matches[0], 1000)
    XCTAssertGreaterThan(matches[1], 1000)
  }
}
