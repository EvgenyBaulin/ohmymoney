import Foundation

/// One SQL migration read from `Schema/`. The file name is the migration identifier,
/// so the same files drive the macOS app, the tests and the future Windows port.
public struct SchemaMigration: Hashable, Sendable {
  public let name: String
  public let sql: String

  public init(name: String, sql: String) {
    self.name = name
    self.sql = sql
  }
}

/// Where migrations come from: the application bundle in the app, the checked-out
/// `Schema/` directory in tests.
public protocol SchemaSource: Sendable {
  func migrations() throws -> [SchemaMigration]
}

/// AES-256-GCM for the optional archive password. The core owns the format, the platform
/// owns the primitive, so `AppCore` stays free of Apple frameworks.
public protocol ArchiveCipher: Sendable {
  /// Returns ciphertext followed by the 16-byte authentication tag.
  func seal(plaintext: Data, key: Data, nonce: Data) throws -> Data
  /// Takes ciphertext followed by the tag and returns the plaintext.
  func open(sealed: Data, key: Data, nonce: Data) throws -> Data
  /// The same with associated data: bytes the tag covers without being in the ciphertext (the
  /// name of a journal file). Opening with other associated data fails like a wrong key.
  func seal(plaintext: Data, key: Data, nonce: Data, authenticating: Data) throws -> Data
  func open(sealed: Data, key: Data, nonce: Data, authenticating: Data) throws -> Data
}

/// A cipher written before associated data existed refuses any: it can not check it.
public enum ArchiveCipherError: Error, Hashable, Sendable {
  case associatedDataUnsupported
}

extension ArchiveCipher {
  public func seal(plaintext: Data, key: Data, nonce: Data, authenticating: Data) throws -> Data {
    guard authenticating.isEmpty else { throw ArchiveCipherError.associatedDataUnsupported }
    return try seal(plaintext: plaintext, key: key, nonce: nonce)
  }

  public func open(sealed: Data, key: Data, nonce: Data, authenticating: Data) throws -> Data {
    guard authenticating.isEmpty else { throw ArchiveCipherError.associatedDataUnsupported }
    return try open(sealed: sealed, key: key, nonce: nonce)
  }
}

/// Rates for one day, as published by the Bank of Russia.
public struct RateSnapshot: Hashable, Sendable {
  public let date: DateOnly
  public let rates: [CurrencyCode: Rate]
  public let source: RateSource

  public init(date: DateOnly, rates: [CurrencyCode: Rate], source: RateSource) {
    self.date = date
    self.rates = rates
    self.source = source
  }
}

/// Network access for rates lives in the app layer; the core only parses and applies.
public protocol RatesFetching: Sendable {
  func dailyRates(on day: DateOnly) async throws -> RateSnapshot
}

/// Deterministic randomness for the synthetic data generator and for tests.
public protocol RandomSource {
  mutating func nextUInt64() -> UInt64
}

/// Network access for the rates of coins that no bank publishes. The request carries nothing but
/// the ids of the coins and the currency asked for (rubles); the app layer owns the network, the
/// core only parses and applies.
public protocol CryptoRatesFetching: Sendable {
  /// The price of one unit of each coin in rubles, by coin id; a coin the source does not know
  /// is left out of the answer.
  func rubPrices(coinIds: [String]) async throws -> [String: Decimal]
}
