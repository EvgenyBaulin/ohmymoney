import AppCore
import Foundation

/// Reads the key for every operation: restoring the recovery words takes effect without a
/// restart. Keychain failures never cause a plaintext write. The database package only sees
/// PayloadCodec; CryptoKit remains in the platform layer behind ArchiveCipher.
struct RecoveryPayloadCodec: PayloadCodec {
  let store: any SyncKeyStoring
  let purpose: SyncKey.Purpose

  func encode(_ plain: Data) throws -> Data {
    try sealed().encode(plain)
  }

  /// The second envelope: the file's name is checked with the tag (journal files only).
  func encode(_ plain: Data, boundTo name: String) throws -> Data {
    try sealed().encode(plain, boundTo: name)
  }

  func decode(_ stored: Data) throws -> Data {
    if let plain = try plainFile(stored) { return plain }
    return try sealed().decode(stored)
  }

  func decode(_ stored: Data, boundTo name: String) throws -> Data {
    if let plain = try plainFile(stored) { return plain }
    return try sealed().decode(stored, boundTo: name)
  }

  /// A file of before sealing, as it is; `nil` for a sealed one. Whether the exchange takes a
  /// plain journal is its own rule (`SyncRun`: not after its device began sealing).
  private func plainFile(_ stored: Data) throws -> Data? {
    guard !SealedPayloadCodec.isSealed(stored) else { return nil }
    switch purpose {
    case .journal:
      if stored.first == UInt8(ascii: "{") { return stored }
    case .snapshot:
      if stored.starts(with: Data("SQLite format 3\0".utf8)) { return stored }
    }
    throw SyncError.codec
  }

  private func sealed() throws -> SealedPayloadCodec {
    // The first device makes the key explicitly; a joining device enters its recovery words.
    // Inventing a new key here would publish unreadable files into an existing shared folder.
    guard let key = try store.read() else { throw SyncError.codec }
    return SealedPayloadCodec(
      cipher: CryptoKitArchiveCipher(), key: key.key(for: purpose), acceptsPlain: false)
  }
}
