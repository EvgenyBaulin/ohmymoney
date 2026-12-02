import AppCore
import Foundation
import XCTest

@testable import OhMyMoney

/// Temporary report cleanup is independent of exchange storage.
final class CloudInfraReviewTests: XCTestCase {
  func testReportFolderIsRemovedAfterTheMoveIsDone() throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent(
      SharedReportModel.folderPrefix + UUID().uuidString, isDirectory: true)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let file = folder.appendingPathComponent("report.pdf")
    try Data([1]).write(to: file)
    SharedReportModel.discard(file)
    XCTAssertFalse(FileManager.default.fileExists(atPath: folder.path))
  }

  func testDiscardTouchesOnlyAFolderTheReportMade() throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent(
      "other-" + UUID().uuidString, isDirectory: true)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    SharedReportModel.discard(folder.appendingPathComponent("x"))
    SharedReportModel.discard(nil)
    XCTAssertTrue(FileManager.default.fileExists(atPath: folder.path))
  }
}
