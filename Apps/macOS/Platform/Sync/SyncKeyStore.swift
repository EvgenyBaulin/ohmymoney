import AppCore
import Foundation
import Security

/// Where the sync key lives: the owner's iCloud Keychain, never the database, the archive, the
/// journal or the settings. Every device of the same Apple ID gets the key from Apple's
/// end-to-end encrypted keychain by itself: the owner never sees, prints or types a key (0715).
protocol SyncKeyStoring: Sendable {
  func load() -> SyncKey?
  /// Distinguishes a missing key from a keychain that is locked or unavailable.
  func read() throws -> SyncKey?
  func save(_ key: SyncKey) throws
  /// Takes the key away; a store without a key does nothing.
  func delete() throws
  /// The key kept, or a new one made, kept and returned with `created == true`.
  func keyCreatingIfNeeded() throws -> (key: SyncKey, created: Bool)
  /// Keeps `key` only if the store has none; returns the key the store holds afterwards.
  func adding(_ key: SyncKey) throws -> SyncKey
}

extension SyncKeyStoring {
  func read() throws -> SyncKey? { load() }
  func delete() throws {}

  func adding(_ key: SyncKey) throws -> SyncKey {
    if let kept = try read() { return kept }
    try save(key)
    return key
  }

  /// Invalid words never replace the key already on this device. Kept for the files of the
  /// versions that printed a recovery sheet; the interface no longer asks for words.
  func recover(from words: String) throws {
    let key = try SyncKey.recover(from: words).get()
    try save(key)
  }

  func keyCreatingIfNeeded() throws -> (key: SyncKey, created: Bool) {
    if let key = try read() { return (key, false) }
    let key = SyncKey.generate()
    try save(key)
    return (key, true)
  }
}

/// The key in iCloud Keychain, with the device's own keychain behind it: a key an older version
/// kept on this device only moves to iCloud Keychain the first time it is read (the local item
/// goes only once the synced one is written), and a build that may not use iCloud Keychain (a
/// test host, a Debug build signed on this Mac) keeps the key on the device as before.
struct MovingSyncKeyStore: SyncKeyStoring {
  let synced: any SyncKeyStoring
  let local: any SyncKeyStoring

  func load() -> SyncKey? { try? read() }

  func read() throws -> SyncKey? {
    if let key = try syncedKey() { return key }
    guard let key = try local.read() else { return nil }
    do {
      try synced.save(key)
      try? local.delete()
    } catch {
      // Not in iCloud Keychain yet: the key stays here and the next read tries again.
    }
    return key
  }

  func save(_ key: SyncKey) throws {
    do {
      try synced.save(key)
      try? local.delete()
    } catch KeychainSyncKeyStore.Failure.unsupported {
      try local.save(key)
    }
  }

  /// A new key goes to iCloud Keychain only if none is there: a key another device put there
  /// in the meantime wins and is returned, so two devices never overwrite each other's key.
  func keyCreatingIfNeeded() throws -> (key: SyncKey, created: Bool) {
    if let key = try read() { return (key, false) }
    let made = SyncKey.generate()
    do {
      let kept = try synced.adding(made)
      return (kept, kept == made)
    } catch KeychainSyncKeyStore.Failure.unsupported {
      try local.save(made)
      return (made, true)
    }
  }

  /// A build that may not use iCloud Keychain reads as «no synced key».
  private func syncedKey() throws -> SyncKey? {
    do {
      return try synced.read()
    } catch KeychainSyncKeyStore.Failure.unsupported {
      return nil
    }
  }
}

/// One keychain item of the sync key: a generic password of this app. `synced` puts it in
/// iCloud Keychain (on the Mac that is the data protection keychain, which a store build may
/// use); otherwise it stays on this device, the way versions before 3.2.1 kept it. Debug and
/// Release have their own items.
struct KeychainSyncKeyStore: SyncKeyStoring {
  let service: String
  let account: String
  let synced: Bool

  init(
    service: String = (Bundle.main.bundleIdentifier ?? "io.github.EvgenyBaulin.ohmymoney")
      + ".sync",
    account: String = "sync-key",
    synced: Bool = false
  ) {
    self.service = service
    self.account = account
    self.synced = synced
  }

  /// The key of this app: in iCloud Keychain, with the device's own item moved there.
  static func standard() -> MovingSyncKeyStore {
    MovingSyncKeyStore(
      synced: KeychainSyncKeyStore(synced: true), local: KeychainSyncKeyStore(synced: false))
  }

  enum Failure: Error, Equatable {
    case status(Int32)
    /// This build may not use iCloud Keychain (no entitlement for it).
    case unsupported
  }

  private var query: [String: Any] {
    var query: [String: Any] = [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: service,
      kSecAttrAccount as String: account,
      kSecAttrSynchronizable as String: synced,
    ]
    if synced { query[kSecUseDataProtectionKeychain as String] = true }
    return query
  }

  private func checked(_ status: OSStatus) throws {
    if status == errSecMissingEntitlement { throw Failure.unsupported }
    guard status == errSecSuccess else { throw Failure.status(status) }
  }

  func load() -> SyncKey? {
    try? read()
  }

  func read() throws -> SyncKey? {
    var request = query
    request[kSecReturnData as String] = true
    request[kSecMatchLimit as String] = kSecMatchLimitOne
    var item: CFTypeRef?
    let status = SecItemCopyMatching(request as CFDictionary, &item)
    if status == errSecItemNotFound { return nil }
    try checked(status)
    guard let data = item as? Data, let key = SyncKey(data: data) else {
      throw Failure.status(errSecDecode)
    }
    return key
  }

  func save(_ key: SyncKey) throws {
    var attributes: [String: Any] = [
      kSecValueData as String: key.data,
      kSecAttrLabel as String: "OhMyMoney sync key",
    ]
    // A synced key is read by a background exchange too, after the first unlock.
    if synced { attributes[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock }
    let updated = SecItemUpdate(query as CFDictionary, attributes as CFDictionary)
    if updated == errSecSuccess { return }
    guard updated == errSecItemNotFound else { return try checked(updated) }
    var item = query
    item.merge(attributes) { _, new in new }
    try checked(SecItemAdd(item as CFDictionary, nil))
  }

  /// `SecItemAdd` alone: an item already there — another device's key that has just come
  /// through iCloud Keychain — is never overwritten; it is read and returned instead.
  func adding(_ key: SyncKey) throws -> SyncKey {
    var item = query
    item[kSecValueData as String] = key.data
    item[kSecAttrLabel as String] = "OhMyMoney sync key"
    if synced { item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock }
    let status = SecItemAdd(item as CFDictionary, nil)
    if status == errSecDuplicateItem, let kept = try read() { return kept }
    try checked(status)
    return key
  }

  func delete() throws {
    let status = SecItemDelete(query as CFDictionary)
    if status == errSecItemNotFound { return }
    try checked(status)
  }
}

/// For tests and previews: a key kept in memory.
final class InMemorySyncKeyStore: SyncKeyStoring, @unchecked Sendable {
  private let lock = NSLock()
  private var key: SyncKey?

  init(_ key: SyncKey? = nil) {
    self.key = key
  }

  func load() -> SyncKey? { lock.withLock { key } }
  func save(_ key: SyncKey) throws { lock.withLock { self.key = key } }
  func delete() throws { lock.withLock { key = nil } }
}
