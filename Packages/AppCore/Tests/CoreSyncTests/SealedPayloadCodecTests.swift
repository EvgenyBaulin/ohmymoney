import CoreKit
import Foundation
import Testing

@testable import CoreSync

// Synthetic data only.

/// A stand-in for AES-256-GCM that checks the format, not the cryptography: a keystream from
/// FNV-1a over key, nonce and counter, and a 16-byte tag over key, nonce and ciphertext. The
/// real cipher (CryptoKit) is checked against published vectors in the app's tests.
private struct FakeCipher: ArchiveCipher {
  struct Refused: Error {}

  private func mix(_ bytes: [UInt8]) -> UInt64 {
    var h: UInt64 = 0xcbf2_9ce4_8422_2325
    for b in bytes {
      h ^= UInt64(b)
      h = h &* 0x0000_0100_0000_01b3
    }
    return h
  }

  private func stream(_ count: Int, key: Data, nonce: Data) -> [UInt8] {
    var out: [UInt8] = []
    var counter: UInt64 = 0
    while out.count < count {
      var word = mix(Array(key) + Array(nonce) + withUnsafeBytes(of: counter) { Array($0) })
      for _ in 0..<8 {
        out.append(UInt8(truncatingIfNeeded: word))
        word >>= 8
      }
      counter += 1
    }
    return Array(out.prefix(count))
  }

  /// The associated data goes into the tag only: without any, the tag is the one of before.
  private func tag(key: Data, nonce: Data, aad: Data, cipher: [UInt8]) -> [UInt8] {
    let a = mix(Array(key) + Array(nonce) + Array(aad) + cipher)
    let b = mix(cipher + Array(nonce) + Array(key) + Array(aad))
    return withUnsafeBytes(of: a) { Array($0) } + withUnsafeBytes(of: b) { Array($0) }
  }

  func seal(plaintext: Data, key: Data, nonce: Data) throws -> Data {
    try seal(plaintext: plaintext, key: key, nonce: nonce, authenticating: Data())
  }

  func open(sealed: Data, key: Data, nonce: Data) throws -> Data {
    try open(sealed: sealed, key: key, nonce: nonce, authenticating: Data())
  }

  func seal(plaintext: Data, key: Data, nonce: Data, authenticating aad: Data) throws -> Data {
    let s = stream(plaintext.count, key: key, nonce: nonce)
    let c = zip(Array(plaintext), s).map { $0 ^ $1 }
    return Data(c + tag(key: key, nonce: nonce, aad: aad, cipher: c))
  }

  func open(sealed: Data, key: Data, nonce: Data, authenticating aad: Data) throws -> Data {
    let all = Array(sealed)
    guard all.count >= 16 else { throw Refused() }
    let c = Array(all.dropLast(16))
    guard Array(all.suffix(16)) == tag(key: key, nonce: nonce, aad: aad, cipher: c) else {
      throw Refused()
    }
    let s = stream(c.count, key: key, nonce: nonce)
    return Data(zip(c, s).map { $0 ^ $1 })
  }
}

/// A cipher of before associated data: only the two calls without it.
private struct OldCipher: ArchiveCipher {
  func seal(plaintext: Data, key: Data, nonce: Data) throws -> Data {
    try FakeCipher().seal(plaintext: plaintext, key: key, nonce: nonce)
  }
  func open(sealed: Data, key: Data, nonce: Data) throws -> Data {
    try FakeCipher().open(sealed: sealed, key: key, nonce: nonce)
  }
}

private let key = Data((0..<32).map { UInt8($0) })
private let otherKey = Data((0..<32).map { UInt8(255 - $0) })

private func codec(
  _ key: Data = key, nonce: UInt8 = 7, acceptsPlain: Bool = true
)
  -> SealedPayloadCodec
{
  SealedPayloadCodec(
    cipher: FakeCipher(), key: key, acceptsPlain: acceptsPlain,
    makeNonce: { [UInt8](repeating: nonce, count: 12) })
}

private func journal() -> JournalFile {
  JournalFile(
    deviceId: "mac", deviceName: "Mac", sequence: 3,
    entries: [
      SyncEntry(
        table: "transactions", uuid: "u1", op: .created,
        fields: ["description": .string("coffee"), "amount_e4": .int(2_500_000)],
        updatedAt: SyncInstant("2026-11-01T10:00:00Z")!)
    ])
}

@Suite("Sealed journal and snapshot")
struct SealedPayloadCodecTests {
  @Test func sealedThenOpenedIsTheSameFile() throws {
    let file = journal()
    let sealed = try JournalCoder.encode(file, codec: codec())
    #expect(SealedPayloadCodec.isSealed(sealed))
    #expect(Array(sealed.prefix(8)) == Array("OMMSEAL1".utf8))
    #expect(Array(sealed.dropFirst(8).prefix(12)) == [UInt8](repeating: 7, count: 12))
    #expect(try JournalCoder.decode(sealed, codec: codec()) == file)
    // Nothing of the content shows through.
    #expect(!String(decoding: sealed, as: UTF8.self).contains("coffee"))
  }

  @Test func aSnapshotOfAnySizeComesBackByteForByte() throws {
    for size in [0, 1, 15, 16, 17, 4096, 100_003] {
      let bytes = Data((0..<size).map { UInt8(truncatingIfNeeded: $0 &* 31 &+ 5) })
      let sealed = try codec().encode(bytes)
      #expect(sealed.count == size + 8 + 12 + 16)
      #expect(try codec().decode(sealed) == bytes)
    }
  }

  @Test func aWrongKeyAndAChangedByteAreRefusedAlike() throws {
    let sealed = try JournalCoder.encode(journal(), codec: codec())
    #expect(throws: SyncError.codec) { try JournalCoder.decode(sealed, codec: codec(otherKey)) }
    for index in [0, 8, 20, sealed.count - 1] {
      var changed = sealed
      changed[index] ^= 0x01
      #expect(throws: SyncError.self) { try JournalCoder.decode(changed, codec: codec()) }
    }
    for length in [0, 7, 8, 19, 20, 35] {
      #expect(throws: SyncError.self) {
        try JournalCoder.decode(sealed.prefix(length), codec: codec())
      }
    }
  }

  @Test func aJournalOfBeforeSealingStillReads() throws {
    let plain = try JournalCoder.encode(journal())
    #expect(!SealedPayloadCodec.isSealed(plain))
    #expect(try JournalCoder.decode(plain, codec: codec()) == journal())
    #expect(throws: SyncError.codec) {
      try JournalCoder.decode(plain, codec: codec(acceptsPlain: false))
    }
    #expect(throws: SyncError.codec) { try codec().decode(Data("garbage".utf8)) }
  }

  @Test func everyFileTakesItsOwnNonce() throws {
    let real = SealedPayloadCodec(cipher: FakeCipher(), key: key)
    let a = try real.encode(Data("same".utf8))
    let b = try real.encode(Data("same".utf8))
    #expect(a != b)
    #expect(try real.decode(a) == Data("same".utf8))
    #expect(SealedPayloadCodec.randomNonce().count == 12)
  }

  @Test func aKeyOfTheWrongLengthSealsNothing() {
    #expect(throws: SyncError.codec) {
      try codec(Data(repeating: 1, count: 16)).encode(Data("x".utf8))
    }
  }

  @Test func theExchangeRunsOnSealedFiles() throws {
    let folder = InMemoryFolder()
    let mac = JournalWriter(deviceId: "mac", deviceName: "Mac", codec: codec(nonce: 1))
    try mac.write(journal().entries, to: folder)
    let applier = InMemoryApplier()
    let report = try SyncRun(ownDeviceId: "phone", codec: codec())
      .run(folder: folder, applier: applier, store: InMemoryStateStore())
    #expect(report.filesApplied == 1)
    #expect(applier.records.count == 1)
    // A device with another key refuses the file and applies nothing.
    let stranger = InMemoryApplier()
    let refused = try SyncRun(ownDeviceId: "tablet", codec: codec(otherKey))
      .run(folder: folder, applier: stranger, store: InMemoryStateStore())
    #expect(refused.filesRefused.count == 1)
    #expect(stranger.records.isEmpty)
  }
}

/// The second envelope, `OMMSEAL2`: the name of the file is part of what the tag checks, so a
/// sealed file put under another name opens nowhere. `OMMSEAL1` files open for ever, without a
/// name.
@Suite("Sealed files bound to their names")
struct NamedSealTests {
  private let name = "journal-mac-0000000003.json"

  @Test func aNamedSealOpensUnderItsOwnNameOnly() throws {
    let file = journal()
    let sealed = try JournalCoder.encode(file, codec: codec(), bindingName: true)
    #expect(Array(sealed.prefix(8)) == Array("OMMSEAL2".utf8))
    #expect(SealedPayloadCodec.isSealed(sealed))
    #expect(SealedPayloadCodec.envelope(of: sealed) == 2)
    #expect(sealed.count == (try JournalCoder.encode(file, codec: codec())).count)
    #expect(try JournalCoder.decode(sealed, codec: codec(), name: file.name) == file)
    #expect(!String(decoding: sealed, as: UTF8.self).contains("coffee"))
    // Without a name to check, or under another one, nothing of it is used.
    #expect(throws: SyncError.codec) { try JournalCoder.decode(sealed, codec: codec()) }
    for other in [
      "journal-mac-0000000004.json", "journal-phone-0000000003.json",
      "snapshot-mac-0000000003.sqlite", "",
    ] {
      #expect(throws: SyncError.codec) {
        try JournalCoder.decode(sealed, codec: codec(), name: other)
      }
    }
  }

  @Test func aFileOfTheFirstEnvelopeStillOpensWithOrWithoutAName() throws {
    let file = journal()
    let old = try JournalCoder.encode(file, codec: codec())
    #expect(Array(old.prefix(8)) == Array("OMMSEAL1".utf8))
    #expect(SealedPayloadCodec.envelope(of: old) == 1)
    #expect(try JournalCoder.decode(old, codec: codec()) == file)
    #expect(try JournalCoder.decode(old, codec: codec(), name: file.name) == file)
    // A cipher without associated data still writes and reads the first envelope.
    let older = SealedPayloadCodec(
      cipher: OldCipher(), key: key, makeNonce: { [UInt8](repeating: 7, count: 12) })
    #expect(try older.encode(Data("x".utf8)) == (try codec().encode(Data("x".utf8))))
    #expect(try JournalCoder.decode(old, codec: older, name: file.name) == file)
    #expect(throws: SyncError.codec) { try older.encode(Data("x".utf8), boundTo: name) }
  }

  /// An `OMMSEAL1` file put under another name is caught by the name inside it: the exchange
  /// refuses it as it always did.
  @Test func aRenamedFileIsRefusedInEitherEnvelope() throws {
    for binding in [false, true] {
      let folder = InMemoryFolder()
      let writer = JournalWriter(
        deviceId: "mac", deviceName: "Mac", codec: codec(nonce: 1), bindsName: binding)
      let written = try #require(try writer.write(journal().entries, to: folder))
      let bytes = try folder.read(name: written)
      let renamed = "journal-mac-0000000009.json"
      let moved = InMemoryFolder()
      moved.plant(name: renamed, data: bytes)
      let applier = InMemoryApplier()
      let report = try SyncRun(ownDeviceId: "phone", codec: codec())
        .run(folder: moved, applier: applier, store: InMemoryStateStore())
      #expect(report.filesApplied == 0)
      #expect(report.filesRefused[renamed] == (binding ? .codec : .nameMismatch))
      #expect(applier.records.isEmpty)
      // Under its own name the same bytes apply.
      let applied = try SyncRun(ownDeviceId: "phone", codec: codec())
        .run(folder: folder, applier: InMemoryApplier(), store: InMemoryStateStore())
      #expect(applied.filesApplied == 1)
    }
  }

  /// The second envelope is written only once every other device said it opens it: a build
  /// before it would stop exchanging at the first such file.
  @Test func theSecondEnvelopeWaitsForEveryOtherDevice() throws {
    func announcing(_ device: String, _ sequence: Int, _ opens: Int?) throws -> JournalFile {
      JournalFile(
        deviceId: device, deviceName: device, sequence: sequence,
        entries: [
          SyncEntry(
            table: "transactions", uuid: "\(device)\(sequence)", op: .created, fields: [:],
            updatedAt: SyncInstant("2026-11-01T10:00:00Z")!)
        ], opensEnvelope: opens)
    }
    var state = SyncState()
    // As `SyncRun` takes a file that opened with the key: the announcement is heard only from
    // such a file (`onlyASealedFileAnnouncesTheSecondEnvelope`).
    func takeSealed(_ file: JournalFile) throws {
      try state.ingest(file, name: file.name, bytes: try JournalCoder.encode(file))
      state.noteSealed(
        deviceId: file.deviceId, sequence: file.sequence, opensEnvelope: file.opensEnvelope)
    }
    #expect(!state.everyPeerOpens(envelope: 2, ownDeviceId: "mac"))
    let own = try announcing("mac", 0, 2)
    try takeSealed(own)
    #expect(!state.everyPeerOpens(envelope: 2, ownDeviceId: "mac"))
    let oldPhone = try announcing("phone", 0, nil)
    try takeSealed(oldPhone)
    #expect(!state.everyPeerOpens(envelope: 2, ownDeviceId: "mac"))
    #expect(state.everyPeerOpens(envelope: 1, ownDeviceId: "mac"))
    let newPhone = try announcing("phone", 1, 2)
    try takeSealed(newPhone)
    #expect(state.everyPeerOpens(envelope: 2, ownDeviceId: "mac"))
    let oldPad = try announcing("ipad", 0, 1)
    try takeSealed(oldPad)
    #expect(!state.everyPeerOpens(envelope: 2, ownDeviceId: "mac"))
    #expect(!state.everyPeerOpens(envelope: 2, ownDeviceId: "phone"))
    // The announcement travels inside the file; a file without it reads as it always did.
    let bytes = try JournalCoder.encode(newPhone)
    #expect(String(decoding: bytes, as: UTF8.self).contains("\"opensEnvelope\":2"))
    #expect(!String(decoding: try JournalCoder.encode(oldPhone), as: UTF8.self).contains("opens"))
    #expect(try JournalCoder.decode(bytes) == newPhone)
    // A remembered state of before the rule still loads.
    let saved = try JSONEncoder().encode(SyncState())
    #expect(try JSONDecoder().decode(SyncState.self, from: saved) == SyncState())
  }

  @Test func theExchangeRunsOnNamedSealsOfManyFilesInAnyOrder() throws {
    var rng = SeededGenerator(seed: 0x3135_5345_414C)
    for round in 0..<12 {
      let folder = InMemoryFolder()
      var expected: [RecordKey: Int64] = [:]
      for device in ["mac", "phone", "ipad"] {
        let writer = JournalWriter(
          deviceId: device, deviceName: device, codec: codec(nonce: UInt8(round)),
          bindsName: Bool.random(using: &rng))
        for batch in 0..<Int.random(in: 1...4, using: &rng) {
          let entries = (0..<Int.random(in: 1...5, using: &rng)).map { index in
            let amount = Int64.random(in: 1...9_999_999_999, using: &rng)
            let entry = SyncEntry(
              table: "transactions", uuid: "\(device)-\(batch)-\(index)", op: .created,
              fields: ["amount_e4": .int(amount)],
              updatedAt: SyncInstant("2026-11-01T10:00:0\(batch)Z")!)
            expected[entry.key] = amount
            return entry
          }
          try writer.write(entries, to: folder)
        }
      }
      let shuffled = InMemoryFolder()
      for name in try folder.listNames().shuffled(using: &rng) {
        shuffled.plant(name: name, data: try folder.read(name: name))
      }
      let applier = InMemoryApplier()
      let report = try SyncRun(ownDeviceId: "watch", codec: codec())
        .run(folder: shuffled, applier: applier, store: InMemoryStateStore())
      #expect(report.filesRefused.isEmpty)
      #expect(
        applier.records.mapValues { $0.fields["amount_e4"] } == expected.mapValues { .int($0) })
    }
  }
}

/// Plain (unsealed) journal files: taken from a device until it is seen writing sealed ones,
/// refused after that — a plain file then can only be planted.
@Suite("Plain files after sealed ones")
struct PlainAfterSealedTests {
  private func entry(_ uuid: String, _ second: Int) -> SyncEntry {
    SyncEntry(
      table: "transactions", uuid: uuid, op: .created, fields: ["amount_e4": .int(10_000)],
      updatedAt: SyncInstant(String(format: "2026-11-01T10:00:%02dZ", second))!)
  }

  private func plain(_ device: String, _ sequence: Int, _ uuid: String) throws -> (String, Data) {
    let file = JournalFile(
      deviceId: device, deviceName: device, sequence: sequence, entries: [entry(uuid, sequence)])
    return (file.name, try JournalCoder.encode(file))
  }

  private func sealed(
    _ device: String, _ sequence: Int, _ uuid: String, named: Bool = false
  ) throws -> (String, Data) {
    let file = JournalFile(
      deviceId: device, deviceName: device, sequence: sequence, entries: [entry(uuid, sequence)])
    return (file.name, try JournalCoder.encode(file, codec: codec(), bindingName: named))
  }

  @Test func plainFilesOfADeviceThatNeverSealedAreTaken() throws {
    let folder = InMemoryFolder()
    for (name, data) in [try plain("mac", 0, "a"), try plain("mac", 1, "b")] {
      folder.plant(name: name, data: data)
    }
    let applier = InMemoryApplier()
    let report = try SyncRun(ownDeviceId: "phone", codec: codec())
      .run(folder: folder, applier: applier, store: InMemoryStateStore())
    #expect(report.filesApplied == 2)
    #expect(report.filesRefused.isEmpty)
    #expect(report.plainRefused == 0)
  }

  @Test func aPlainFileAfterTheDeviceBeganSealingIsRefusedInAnyOrder() throws {
    var rng = SeededGenerator(seed: 128)
    let files = [
      try plain("mac", 0, "old"), try sealed("mac", 1, "first-sealed"),
      try plain("mac", 2, "planted"), try sealed("mac", 3, "named", named: true),
      try plain("phone", 0, "phone-plain"),
    ]
    for _ in 0..<20 {
      let folder = InMemoryFolder()
      for (name, data) in files.shuffled(using: &rng) { folder.plant(name: name, data: data) }
      let applier = InMemoryApplier()
      let store = InMemoryStateStore()
      let report = try SyncRun(ownDeviceId: "ipad", codec: codec())
        .run(folder: folder, applier: applier, store: store)
      // The plain file written before the first sealed one is history and stays readable.
      #expect(
        Set(applier.records.keys.map(\.uuid)) == ["old", "first-sealed", "named", "phone-plain"])
      #expect(report.filesRefused == ["journal-mac-0000000002.json": .plainAfterSealed])
      #expect(report.plainRefused == 1)
      // Remembered: the next run refuses it again even when the sealed files are gone.
      let later = InMemoryFolder()
      let (name, data) = try plain("mac", 5, "later")
      later.plant(name: name, data: data)
      let again = try SyncRun(ownDeviceId: "ipad", codec: codec())
        .run(folder: later, applier: InMemoryApplier(), store: store)
      #expect(again.filesRefused[name] == .plainAfterSealed)
    }
  }

  /// A file that only looks sealed (the magic and garbage) proves nothing: the device's plain
  /// files are still taken.
  @Test func aForgedSealedFileDoesNotShutOutPlainOnes() throws {
    let folder = InMemoryFolder()
    var forged = Data("OMMSEAL1".utf8)
    forged.append(Data(repeating: 9, count: 40))
    folder.plant(name: "journal-mac-0000000000.json", data: forged)
    let (name, data) = try plain("mac", 1, "real")
    folder.plant(name: name, data: data)
    let report = try SyncRun(ownDeviceId: "phone", codec: codec())
      .run(folder: folder, applier: InMemoryApplier(), store: InMemoryStateStore())
    #expect(report.filesApplied == 1)
    #expect(report.filesRefused["journal-mac-0000000000.json"] == .codec)
  }

  /// What a device says it opens counts only from a file that opened with the key: a plain file
  /// (anyone can plant one before the device's first sealed file) saying `opensEnvelope: 2`
  /// must not switch this device to the second envelope, which an older build can not open.
  @Test func onlyASealedFileAnnouncesTheSecondEnvelope() throws {
    func announcing(_ sequence: Int, _ uuid: String, sealed: Bool) throws -> (String, Data) {
      let file = JournalFile(
        deviceId: "phone", deviceName: "phone", sequence: sequence,
        entries: [entry(uuid, sequence)], opensEnvelope: 2)
      let data =
        sealed ? try JournalCoder.encode(file, codec: codec()) : try JournalCoder.encode(file)
      return (file.name, data)
    }
    let folder = InMemoryFolder()
    let store = InMemoryStateStore()
    let (plainName, plainData) = try announcing(0, "planted", sealed: false)
    folder.plant(name: plainName, data: plainData)
    let first = try SyncRun(ownDeviceId: "mac", codec: codec())
      .run(folder: folder, applier: InMemoryApplier(), store: store)
    // The plain file is history the device may have written before sealing: it is taken…
    #expect(first.filesApplied == 1)
    // …but says nothing about what the device opens.
    #expect(!(try store.load()).everyPeerOpens(envelope: 2, ownDeviceId: "mac"))
    #expect(try store.load().everyPeerOpens(envelope: 1, ownDeviceId: "mac"))
    let (sealedName, sealedData) = try announcing(1, "sealed", sealed: true)
    folder.plant(name: sealedName, data: sealedData)
    _ = try SyncRun(ownDeviceId: "mac", codec: codec())
      .run(folder: folder, applier: InMemoryApplier(), store: store)
    #expect(try store.load().everyPeerOpens(envelope: 2, ownDeviceId: "mac"))
  }
}

/// SplitMix64: the same pseudo-random batches on every run and platform.
struct SeededGenerator: RandomNumberGenerator {
  private var state: UInt64
  init(seed: UInt64) { state = seed }
  mutating func next() -> UInt64 {
    state &+= 0x9E37_79B9_7F4A_7C15
    var z = state
    z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
    z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
    return z ^ (z >> 31)
  }
}
