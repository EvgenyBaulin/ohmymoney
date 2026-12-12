import AppCore
import CoreKit
import Foundation
import Testing

@testable import AppDatabase

#if canImport(CryptoKit)
  import CryptoKit

  // Synthetic data only.

  /// AES-256-GCM through CryptoKit with associated data, as the app seals journal files.
  private struct NamedAESCipher: ArchiveCipher {
    func seal(plaintext: Data, key: Data, nonce: Data) throws -> Data {
      try seal(plaintext: plaintext, key: key, nonce: nonce, authenticating: Data())
    }

    func open(sealed: Data, key: Data, nonce: Data) throws -> Data {
      try open(sealed: sealed, key: key, nonce: nonce, authenticating: Data())
    }

    func seal(plaintext: Data, key: Data, nonce: Data, authenticating aad: Data) throws -> Data {
      let sealed = try AES.GCM.seal(
        plaintext, using: SymmetricKey(data: key), nonce: AES.GCM.Nonce(data: nonce),
        authenticating: aad)
      return sealed.ciphertext + sealed.tag
    }

    func open(sealed: Data, key: Data, nonce: Data, authenticating aad: Data) throws -> Data {
      let box = try AES.GCM.SealedBox(
        nonce: AES.GCM.Nonce(data: nonce), ciphertext: sealed.dropLast(16),
        tag: sealed.suffix(16))
      return try AES.GCM.open(box, using: SymmetricKey(data: key), authenticating: aad)
    }
  }

  private let syncKey = Data((0..<32).map { UInt8($0 &* 7 &+ 3) })

  private func sealing() -> SealedPayloadCodec {
    SealedPayloadCodec(cipher: NamedAESCipher(), key: syncKey, acceptsPlain: true)
  }

  private func envelopes(in folder: InMemoryFolder, of device: String) throws -> [Int?] {
    try folder.listNames()
      .filter { SyncFormat.parse(fileName: $0)?.deviceId == device }
      .map { SealedPayloadCodec.envelope(of: try folder.read(name: $0)) }
  }

  @Suite("Journal files bound to their names, and plain files after sealed ones")
  struct SyncSealedEnvelopeTests {
    /// Two devices of this build: the first files are of the first envelope (nobody is known
    /// yet), and once each has read the other's word that it opens the second, every file is
    /// bound to its name. All of it applies on both sides.
    @Test func devicesMoveToTheNamedEnvelopeOnceEachHasHeardTheOther() throws {
      let mac = try TestDevice("mac", journalCodec: sealing())
      let phone = try TestDevice("phone", journalCodec: sealing())
      let folder = InMemoryFolder()
      try mac.insertOperation("t1", note: "first")
      _ = try mac.exchange.exchange(with: folder)
      #expect(try envelopes(in: folder, of: "mac") == [1])
      try phone.insertOperation("t2", note: "second")
      _ = try phone.exchange.exchange(with: folder)
      // The phone has read the Mac's word by its next file, not by its first.
      #expect(try envelopes(in: folder, of: "phone") == [1])
      try mac.setNote("t1", "first, edited")
      _ = try mac.exchange.exchange(with: folder)
      try phone.setNote("t2", "second, edited")
      _ = try phone.exchange.exchange(with: folder)
      try mac.setNote("t1", "first, again")
      _ = try mac.exchange.exchange(with: folder)
      _ = try phone.exchange.exchange(with: folder)
      #expect(try envelopes(in: folder, of: "mac").last == 2)
      #expect(try envelopes(in: folder, of: "phone").last == 2)
      for device in [mac, phone] {
        #expect(try device.note("t1") == "first, again")
        #expect(try device.note("t2") == "second, edited")
      }
      #expect(try mac.books() == phone.books())
      // A third device that joins reads every file of both envelopes.
      let pad = try TestDevice("ipad", journalCodec: sealing())
      let outcome = try pad.exchange.exchange(with: folder)
      #expect(outcome.filesDamaged == 0)
      #expect(try pad.note("t1") == "first, again")
      #expect(try pad.note("t2") == "second, edited")
    }

    /// A device of a build before the second envelope never says it opens it: the others go
    /// on writing the first, and it keeps reading everything.
    @Test func aDeviceOfAnOlderBuildKeepsEveryoneOnTheFirstEnvelope() throws {
      let mac = try TestDevice("mac", journalCodec: sealing())
      let folder = InMemoryFolder()
      let old = JournalWriter(deviceId: "phone", deviceName: "Old phone", codec: sealing())
      for round in 0..<3 {
        try old.write(
          [
            SyncEntry(
              table: "people", uuid: "person-\(round)", op: .created,
              fields: ["name": .string("Synthetic \(round)")],
              updatedAt: SyncInstant("2026-11-0\(round + 1)T10:00:00Z")!)
          ], to: folder)
        try mac.insertOperation("t\(round)", note: "round \(round)")
        _ = try mac.exchange.exchange(with: folder)
      }
      #expect(try envelopes(in: folder, of: "mac").allSatisfy { $0 == 1 })
      // What the old build does with the folder: it opens every file without a name.
      let codec = SealedPayloadCodec(cipher: NamedAESCipher(), key: syncKey, acceptsPlain: true)
      for name in try folder.listNames() {
        #expect(throws: Never.self) {
          try JournalCoder.decode(try folder.read(name: name), codec: codec)
        }
      }
      #expect(try mac.count("people") == 3)
    }

    /// A file bound to its name, put under another, is refused and nothing of it is applied.
    @Test func aNamedFileUnderAnotherNameIsRefused() throws {
      let mac = try TestDevice("mac", journalCodec: sealing())
      let phone = try TestDevice("phone", journalCodec: sealing())
      let folder = InMemoryFolder()
      try mac.insertOperation("t1", note: "first")
      _ = try mac.exchange.exchange(with: folder)
      try phone.insertOperation("t2", note: "second")
      _ = try phone.exchange.exchange(with: folder)
      // The Mac reads the phone's word first, then writes.
      _ = try mac.exchange.exchange(with: folder)
      try mac.insertOperation("t3", note: "named")
      _ = try mac.exchange.exchange(with: folder)
      var namedFiles: [String] = []
      for name in try folder.listNames() where SyncFormat.parse(fileName: name)?.deviceId == "mac" {
        if SealedPayloadCodec.envelope(of: try folder.read(name: name)) == 2 {
          namedFiles.append(name)
        }
      }
      let named = try #require(namedFiles.first)
      let moved = InMemoryFolder()
      moved.plant(name: "journal-mac-0000000042.json", data: try folder.read(name: named))
      let pad = try TestDevice("ipad", journalCodec: sealing())
      let outcome = try pad.exchange.exchange(with: moved)
      #expect(outcome.filesDamaged == 1)
      #expect(outcome.filesApplied == 0)
      #expect(try pad.note("t3") == nil)
    }

    /// A plain file of a device that already seals: refused, counted apart from damaged files,
    /// and never applied, however often the exchange runs.
    @Test func aPlantedPlainFileIsRefusedAndCounted() throws {
      let mac = try TestDevice("mac", journalCodec: sealing())
      let phone = try TestDevice("phone", journalCodec: sealing())
      let folder = InMemoryFolder()
      try mac.insertOperation("t1", note: "sealed")
      _ = try mac.exchange.exchange(with: folder)
      let planted = JournalFile(
        deviceId: "mac", deviceName: "Mac", sequence: 7,
        entries: [
          SyncEntry(
            table: "people", uuid: "stranger", op: .created, fields: ["name": .string("Planted")],
            updatedAt: SyncInstant("2026-11-03T10:00:00Z")!)
        ])
      folder.plant(name: planted.name, data: try JournalCoder.encode(planted))
      for _ in 0..<2 {
        let outcome = try phone.exchange.exchange(with: folder)
        #expect(outcome.filesPlainRefused == 1)
        #expect(outcome.filesDamaged == 0)
        #expect(outcome.logPairs.contains { $0.0 == "plain" && $0.1 == 1 })
        #expect(try phone.count("people") == 0)
        #expect(try phone.note("t1") == "sealed")
      }
    }
  }
#endif
