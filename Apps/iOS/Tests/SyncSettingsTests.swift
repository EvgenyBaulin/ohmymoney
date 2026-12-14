import Foundation
import XCTest

@testable import OhMyMoney

final class SyncSettingsTests: XCTestCase {
  func testMoreUsesICloudAndKeepsOnlyTheBackupFolderPicker() throws {
    let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent()
    let source = try String(
      contentsOf: root.appendingPathComponent("App/MoreTab.swift"), encoding: .utf8)
    XCTAssertTrue(source.contains("SyncSettingsView(coordinator: sync)"))
    XCTAssertTrue(source.contains("SyncSettingsView.isVisible(sync)"))
    XCTAssertTrue(source.contains("environment.backupFolder.isStored"))
    XCTAssertTrue(source.contains("BackupSettingsView.choose(url, in: environment)"))
    XCTAssertEqual(source.components(separatedBy: ".fileImporter(").count - 1, 1)
    for removed in [
      "sync.folder.", "SyncFolderSettingsView", "choose(folder:", "CloudDrivesSection",
    ] {
      XCTAssertFalse(source.contains(removed), removed)
    }
  }

  func testSharedSettingsPlaceKeyRecoveryImmediatelyAfterICloud() throws {
    let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let settings = try String(
      contentsOf: root.appendingPathComponent(
        "Apps/macOS/Features/Conflicts/SyncSettingsView.swift"), encoding: .utf8)
    let keySection = try String(
      contentsOf: root.appendingPathComponent(
        "Apps/macOS/Features/SyncHistory/SyncKeySection.swift"), encoding: .utf8)
    let toggle = try XCTUnwrap(settings.range(of: "sync.cloudKit.enabled"))
    let key = try XCTUnwrap(settings.range(of: "SyncKeySection(coordinator: coordinator)"))
    let bootstrap = try XCTUnwrap(
      settings.range(of: "SyncBootstrapSection(coordinator: coordinator)"))
    XCTAssertLessThan(toggle.lowerBound, key.lowerBound)
    XCTAssertLessThan(key.lowerBound, bootstrap.lowerBound)
    XCTAssertTrue(keySection.contains("sync.key.recoveryHint"))
    // 0715: no recovery words to show, print or type.
    for removed in ["recoveryWords", "SecureField", "NSPrintOperation", "recovery.key.restore"] {
      XCTAssertFalse(keySection.contains(removed), removed)
    }
  }

}
