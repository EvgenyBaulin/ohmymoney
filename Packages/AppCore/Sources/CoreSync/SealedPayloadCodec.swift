import CoreKit
import Foundation

/// A journal file or a snapshot sealed with AES-256-GCM under a key of the sync key.
///
///     "OMMSEAL1" (8 bytes) · nonce (12 bytes) · ciphertext · tag (16 bytes)
///     "OMMSEAL2" (8 bytes) · nonce (12 bytes) · ciphertext · tag (16 bytes)
///
/// The second envelope is the first with the file's name (UTF-8) as associated data: the tag
/// covers the name, so the file opens under its own name and nowhere else. Both are a contract
/// and both are read for ever: a file of the first envelope opens without a name, as it always
/// did; one of the second only when the reader gives the name it was found under. A writer
/// uses the second only once every device it exchanges with reads it (`SyncState`), since a
/// build before it can not open it.
///
/// The cipher is the platform's (`ArchiveCipher`: CryptoKit on Apple systems), the format is
/// the core's, so another platform reads the same bytes with its own AES-GCM. Every file takes
/// a fresh random nonce. Opening checks the tag first: a wrong key, a changed byte and another
/// name are the same failure, and nothing of such a file is used.
///
/// A file that does not start with a magic is read as it is when it is plain JSON
/// (`acceptsPlain`): the journal files written before sealing existed stay readable for ever.
/// Whether the exchange takes such a file is its own rule (`SyncRun`).
public struct SealedPayloadCodec: PayloadCodec {
  /// The first envelope, without the name.
  public static let magic = Array("OMMSEAL1".utf8)
  /// The second envelope, the name in the tag. The same length as the first.
  public static let namedMagic = Array("OMMSEAL2".utf8)
  /// The newest envelope this build opens, as a journal file announces it.
  public static let newestEnvelope = 2
  public static let nonceByteCount = 12
  public static let tagByteCount = 16

  private let cipher: any ArchiveCipher
  private let key: Data
  private let acceptsPlain: Bool
  private let makeNonce: @Sendable () -> [UInt8]

  /// `key` is 32 bytes (`SyncKey.key(for:)`). `makeNonce` is for tests; the app leaves the
  /// system's generator.
  public init(
    cipher: any ArchiveCipher, key: Data, acceptsPlain: Bool = true,
    makeNonce: @escaping @Sendable () -> [UInt8] = SealedPayloadCodec.randomNonce
  ) {
    self.cipher = cipher
    self.key = key
    self.acceptsPlain = acceptsPlain
    self.makeNonce = makeNonce
  }

  public static func randomNonce() -> [UInt8] {
    var generator = SystemRandomNumberGenerator()
    return (0..<nonceByteCount).map { _ in UInt8.random(in: .min ... .max, using: &generator) }
  }

  /// Which envelope `data` is sealed in: 1, 2, or `nil` for a file that is not sealed.
  public static func envelope(of data: Data) -> Int? {
    guard data.count >= magic.count else { return nil }
    let head = Array(data.prefix(magic.count))
    if head == magic { return 1 }
    if head == namedMagic { return 2 }
    return nil
  }

  /// Whether `data` is sealed by this format, in either envelope (whatever the key).
  public static func isSealed(_ data: Data) -> Bool { envelope(of: data) != nil }

  /// The first envelope: for snapshots, and for journals while some device can not read the
  /// second.
  public func encode(_ plain: Data) throws -> Data {
    try seal(plain, magic: Self.magic, aad: Data())
  }

  /// The second envelope, bound to `name`.
  public func encode(_ plain: Data, boundTo name: String) throws -> Data {
    try seal(plain, magic: Self.namedMagic, aad: Data(name.utf8))
  }

  /// Opens the first envelope; the second needs its name (`decode(_:boundTo:)`).
  public func decode(_ stored: Data) throws -> Data {
    try open(stored, name: nil)
  }

  /// Opens either envelope of a file found under `name`.
  public func decode(_ stored: Data, boundTo name: String) throws -> Data {
    try open(stored, name: name)
  }

  private func seal(_ plain: Data, magic: [UInt8], aad: Data) throws -> Data {
    let nonce = makeNonce()
    guard nonce.count == Self.nonceByteCount, key.count == 32 else { throw SyncError.codec }
    let sealed: Data
    do {
      sealed =
        aad.isEmpty
        ? try cipher.seal(plaintext: plain, key: key, nonce: Data(nonce))
        : try cipher.seal(plaintext: plain, key: key, nonce: Data(nonce), authenticating: aad)
    } catch {
      throw SyncError.codec
    }
    return Data(magic) + Data(nonce) + sealed
  }

  private func open(_ stored: Data, name: String?) throws -> Data {
    guard let envelope = Self.envelope(of: stored) else {
      // A file of before sealing: JSON, which always opens with a brace.
      if acceptsPlain, stored.first == UInt8(ascii: "{") { return stored }
      throw SyncError.codec
    }
    let body = stored.dropFirst(Self.magic.count)
    guard body.count >= Self.nonceByteCount + Self.tagByteCount, key.count == 32 else {
      throw SyncError.codec
    }
    let nonce = Data(body.prefix(Self.nonceByteCount))
    let sealed = Data(body.dropFirst(Self.nonceByteCount))
    do {
      switch envelope {
      case 1:
        return try cipher.open(sealed: sealed, key: key, nonce: nonce)
      default:
        // Without the name there is nothing to check the tag against.
        guard let name else { throw SyncError.codec }
        return try cipher.open(
          sealed: sealed, key: key, nonce: nonce, authenticating: Data(name.utf8))
      }
    } catch {
      throw SyncError.codec
    }
  }
}
