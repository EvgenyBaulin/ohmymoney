// The vectors are recorded on macOS, and the bytes are checked against the Foundation and ICU
// of macOS; on Linux the Rust core checks the same files (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreKit
  import Foundation
  import Testing

  @testable import CoreArchive

  /// The archive vectors: every key is lower-case letters and underscores, so the keys sort the same
  /// in `JSONSerialization` and in a plain byte order; bytes travel as base64, maps whose keys come
  /// from the data travel as arrays of pairs. Moments are whole seconds since 1970.
  ///
  /// The sealed archives are sealed with the stand-in cipher of the archive tests (a SHA-256
  /// keystream and a truncated HMAC tag): this package never sees CryptoKit, and what the vectors
  /// prove is the format around the cipher — the header, the key from the password, the container —
  /// byte for byte. AES-256-GCM itself is checked by the Rust core against the published GCM vectors
  /// and CryptoKit's own output.
  @Suite("CoreArchive vectors")
  struct CoreArchiveVectors {
    // MARK: Helpers

    /// The stable name of an error of the archive code, with its fields.
    private static func error(_ error: Error) -> [String: Any] {
      switch error {
      case CoreError.invalidArchive(let reason):
        return ["name": "invalid_archive", "reason": reason.rawValue]
      case CoreError.unsupportedSchemaVersion(let found, let supported):
        return ["name": "unsupported_schema_version", "found": found, "supported": supported]
      case let unreadable as ArchiveManifest.Unreadable:
        return [
          "name": "manifest_unreadable", "field": unreadable.field,
          "problem": unreadable.problem.rawValue,
        ]
      case let writer as ZipWriterError:
        switch writer {
        case .entryTooLarge(let path): return ["name": "entry_too_large", "path": path]
        case .containerTooLarge: return ["name": "container_too_large"]
        case .tooManyEntries: return ["name": "too_many_entries"]
        case .duplicatePath(let path): return ["name": "duplicate_path", "path": path]
        case .invalidPath(let path): return ["name": "invalid_path", "path": path]
        }
      default:
        return ["name": "other"]
      }
    }

    private static func manifest(_ manifest: ArchiveManifest) -> [String: Any] {
      [
        "app_version": manifest.appVersion,
        "checksums": manifest.checksums.keys.sorted().map { [$0, manifest.checksums[$0] ?? ""] },
        "created_at": manifest.createdAt.iso, "format_version": manifest.formatVersion,
        "platform": manifest.platform,
        "row_counts": manifest.rowCounts.keys.sorted().map { [$0, manifest.rowCounts[$0] ?? 0] },
        "schema_version": manifest.schemaVersion,
      ]
    }

    private static func opened(_ archive: ArchiveOpener.OpenedArchive) -> [String: Any] {
      [
        "attachment_hashes": archive.attachmentHashes, "csv_tables": archive.csvTables,
        "files": archive.files.keys.sorted().map { [$0, base64(archive.files[$0] ?? Data())] },
        "manifest": manifest(archive.manifest),
      ]
    }

    /// A builder from the input of a case: metadata, then files in the order given.
    private static func builder(_ input: [String: Any]) throws -> ArchiveBuilder {
      let rows = (input["row_counts"] as? [[Any]]) ?? []
      var counts: [String: Int] = [:]
      for pair in rows { counts[pair[0] as! String] = pair[1] as? Int }
      var builder = ArchiveBuilder(
        metadata: ArchiveBuilder.Metadata(
          appVersion: input["app_version"] as! String,
          schemaVersion: input["schema_version"] as! Int,
          createdAt: DateOnly(iso: input["created_at"] as! String)!,
          platform: input["platform"] as! String, rowCounts: counts))
      for pair in (input["files"] as? [[String]]) ?? [] {
        try builder.add(path: pair[0], data: Data(base64Encoded: pair[1])!)
      }
      return builder
    }

    private static func archiveInput(
      files: [(String, Data)], rows: [(String, Int)] = [], schema: Int = 7,
      created: String = "2026-09-18", app: String = "1.0.0", platform: String = "macOS"
    ) -> [String: Any] {
      [
        "app_version": app, "created_at": created,
        "files": files.map { [$0.0, base64($0.1)] }, "platform": platform,
        "row_counts": rows.map { [$0.0, $0.1] as [Any] }, "schema_version": schema,
      ]
    }

    // MARK: Digests

    @Test func digests() throws {
      var cases: [[String: Any]] = []
      let messages: [[UInt8]] =
        [[], Array("abc".utf8), Array("итого🙂".utf8)]
        + [55, 56, 63, 64, 65, 119, 120, 1000, 4097].map { bytes($0, seed: UInt64($0)) }
      for message in messages {
        cases.append([
          "input": ["kind": "sha_crc", "message": base64(message)],
          "expected": [
            "crc": String(CRC32.checksum(message)), "sha": SHA256.hexDigest(message),
          ],
        ])
      }
      let keys: [[UInt8]] = [
        [], [UInt8](repeating: 0x0b, count: 20), bytes(64, seed: 3), bytes(65, seed: 4),
        bytes(131, seed: 5),
      ]
      for (index, key) in keys.enumerated() {
        let message = messages[index % messages.count]
        cases.append([
          "input": ["key": base64(key), "kind": "hmac", "message": base64(message)],
          "expected": ["code": hex(HMACSHA256.code(key: key, message: message))],
        ])
      }
      let derivations: [([UInt8], [UInt8], Int, Int)] = [
        (Array("password".utf8), Array("salt".utf8), 1, 32),
        (Array("password".utf8), Array("salt".utf8), 2, 64),
        (Array("password".utf8), Array("salt".utf8), 4096, 40),
        (Array("пароль🙂".utf8), bytes(16, seed: 9), 1000, 32),
        (Array("pass\u{0}word".utf8), [], 7, 33),
        ([], bytes(16, seed: 10), 3, 1),
      ]
      for (password, salt, iterations, length) in derivations {
        cases.append([
          "input": [
            "iterations": iterations, "kind": "pbkdf", "length": length,
            "password": base64(password), "salt": base64(salt),
          ],
          "expected": [
            "key": hex(
              PBKDF2.deriveKey(
                password: password, salt: salt, iterations: iterations, keyByteCount: length))
          ],
        ])
      }
      let expansions: [([UInt8], [UInt8], [UInt8], Int)] = [
        ([UInt8](repeating: 0x0b, count: 22), [], [], 42),
        (
          bytes(32, seed: 11), Array("OhMyMoney sync key".utf8),
          Array("ohmymoney sync journal v1".utf8), 32
        ),
        (bytes(32, seed: 12), bytes(80, seed: 13), bytes(80, seed: 14), 82),
        (bytes(10, seed: 15), [], [], 0),
        (bytes(10, seed: 16), [], [], 255 * 32),
        (bytes(10, seed: 17), [], [], 255 * 32 + 1),
        (bytes(10, seed: 18), [], [], -1),
      ]
      for (ikm, salt, info, length) in expansions {
        let key = HKDF.deriveKey(inputKeyMaterial: ikm, salt: salt, info: info, length: length)
        cases.append([
          "input": [
            "info": base64(info), "key_material": base64(ikm), "kind": "hkdf", "length": length,
            "salt": base64(salt),
          ],
          "expected": ["key": VectorFile.nullable(key.map { SHA256.hexString($0) })],
        ])
      }
      try VectorFile.check("CoreArchive/digests", cases: cases)
    }

    // MARK: Zip

    @Test func zip() throws {
      var cases: [[String: Any]] = []
      let sets: [(String, [(String, [UInt8])])] = [
        ("1980-01-01", []),
        ("2026-09-18", [("settings.json", Array("{}".utf8))]),
        (
          "2026-02-29",
          [
            ("data/csv/transactions.csv", Array("id\n1\n".utf8)),
            ("данные/люди.csv", bytes(300, seed: 1)),
            ("empty.bin", []), ("a b/émoji🎂.txt", bytes(65_537, seed: 2)),
          ]
        ),
        ("1970-06-15", [("old.txt", Array("before the DOS epoch".utf8))]),
        ("2107-12-31", [("late.txt", Array("x".utf8))]),
        ("2026-09-18", [("a.txt", Array("first".utf8)), ("a.txt", Array("second".utf8))]),
        ("2026-09-18", [("../escape.txt", [])]),
        ("2026-09-18", [("/etc/passwd", [])]),
        ("2026-09-18", [("data\\file.csv", [])]),
        ("2026-09-18", [("data/", [])]),
        ("2026-09-18", [("", [])]),
        ("2026-09-18", [("nul\u{0}name", [])]),
      ]
      for (day, files) in sets {
        var writer = ZipWriter(modified: DateOnly(iso: day)!)
        var expected: [String: Any]
        do {
          for (path, data) in files { try writer.add(path: path, data: Data(data)) }
          expected = ["container": base64(try writer.finish())]
        } catch {
          expected = ["error": Self.error(error)]
        }
        cases.append([
          "input": [
            "files": files.map { [$0.0, base64($0.1)] }, "kind": "write", "modified": day,
          ],
          "expected": expected,
        ])
      }

      // Containers to read: whole ones, foreign ones and every kind of damage.
      var writer = ZipWriter(modified: DateOnly(year: 2026, month: 9, day: 18))
      try writer.add(path: "a.txt", text: "payload that is long enough to be found")
      try writer.add(path: "b/c.bin", data: Data(bytes(500, seed: 3)))
      let good = [UInt8](try writer.finish())
      let end = good.count - 22
      let directory = Int(good[end + 16]) | Int(good[end + 17]) << 8
      func edited(_ changes: [(Int, UInt8)]) -> [UInt8] {
        var copy = good
        for (offset, value) in changes { copy[offset] = value }
        return copy
      }
      var duplicate = ZipWriter()
      try duplicate.add(path: "a.txt", text: "same")
      try duplicate.add(path: "b.txt", text: "same")
      var repeated = [UInt8](try duplicate.finish())
      for index in 0..<(repeated.count - 4)
      where repeated[index..<(index + 5)] == ArraySlice("b.txt".utf8) {
        repeated[index] = UInt8(ascii: "a")
      }
      let foreignHex =
        "504b03041400000000000000210000000000000000000000000002000000642f504b03041400000800000000"
        + "21000fe95bcd050000000500000010000800d0b4d0b0d0bdd0bdd18bd0b52e63737655540400030000006964"
        + "0a310a504b03041400000000007d0d325d00000000000000000000000009000000656d7074792e62696e504b"
        + "0102140314000000000000002100000000000000000000000000020000000000000000001000ed4100000000"
        + "642f504b01021403140000080000000021000fe95bcd05000000050000001000080000000000000000008001"
        + "20000000d0b4d0b0d0bdd0bdd18bd0b52e6373765554040003000000504b010214031400000000007d0d325d"
        + "00000000000000000000000009000000000000000000000080015b000000656d7074792e62696e504b050600"
        + "00000003000300ad00000082000000050044656d6f21"
      let foreign: [UInt8] = stride(from: 0, to: foreignHex.count, by: 2).map { offset in
        let start = foreignHex.index(foreignHex.startIndex, offsetBy: offset)
        return UInt8(foreignHex[start..<foreignHex.index(start, offsetBy: 2)], radix: 16)!
      }
      let containers: [(String, [UInt8])] = [
        ("good", good),
        ("empty_zip", [UInt8](try ZipWriter().finish())),
        ("foreign", foreign),
        ("nothing", []),
        ("noise", (0..<200).map { UInt8(($0 &* 37) % 251) }),
        ("cut_tail", Array(good.prefix(good.count - 30))),
        ("cut_half", Array(good.prefix(good.count / 2))),
        ("directory_past_end", edited([(end + 16, 0xFF), (end + 17, 0xFF)])),
        ("flipped_payload", edited([(45, good[45] ^ 0xFF)])),
        ("deflate", edited([(directory + 10, 8)])),
        ("encrypted_entry", edited([(directory + 8, good[directory + 8] | 1)])),
        ("zip64_size", edited((20..<28).map { (directory + $0, 0xFF) })),
        (
          "zip64_offset",
          edited([(end + 16, 0xFF), (end + 17, 0xFF), (end + 18, 0xFF), (end + 19, 0xFF)])
        ),
        ("bad_central_signature", edited([(directory + 3, 0)])),
        ("bad_local_signature", edited([(2, 0)])),
        ("more_entries_promised", edited([(end + 10, 4)])),
        ("garbage_before", Array("GARBAGE!".utf8) + good),
        ("garbage_after", good + Array("TRAILING".utf8)),
        ("repeated_path", repeated),
        ("comment_too_long", edited([(end + 20, 1)])),
      ]
      for (name, data) in containers {
        var expected: [String: Any]
        do {
          let entries = try ZipReader.entries(in: Data(data))
          expected = [
            "entries": entries.map {
              ["checksum": String($0.checksum), "data": base64($0.data), "path": $0.path]
                as [String: Any]
            }
          ]
          do {
            expected["file_count"] = try ZipReader.files(in: Data(data)).count
          } catch {
            expected["files_error"] = Self.error(error)
          }
        } catch {
          expected = ["error": Self.error(error)]
        }
        cases.append([
          "input": ["container": base64(data), "kind": "read", "name": name], "expected": expected,
        ])
      }
      try VectorFile.check("CoreArchive/zip", cases: cases)
    }

    // MARK: Manifest

    @Test func manifest() throws {
      var cases: [[String: Any]] = []
      let encodings: [[String: Any]] = [
        Self.archiveInput(
          files: [("data/csv/transactions.csv", Data("id\n1\n".utf8))], rows: [("transactions", 1)]),
        Self.archiveInput(
          files: [],
          rows: [
            ("a_b", 1), ("ab", 2), ("aB", 3), ("t9", 4), ("t10", 5), ("Z", 6), ("ё", 7), ("é", 8),
          ],
          app: "2.0 \"beta\" \\ / \u{1}\t", platform: "Windows"),
        Self.archiveInput(
          files: [
            ("data/csv/account_groups.csv", Data()), ("data/csv/accounts.csv", Data("x".utf8)),
            ("attachments/ab/cd/" + String(repeating: "ab", count: 32), Data("p".utf8)),
          ], schema: 34, created: "0099-01-01"),
      ]
      for input in encodings {
        let manifest = try Self.builder(input).manifest()
        cases.append([
          "input": ["kind": "encode", "metadata": input],
          "expected": ["text": String(decoding: try manifest.encoded(), as: UTF8.self)],
        ])
      }
      let base =
        #""formatVersion":1,"appVersion":"1.0.0","schemaVersion":7,"createdAt":"2026-09-18","platform":"macOS","rowCounts":{"t":1},"checksums":{"a":"b"}"#
      func replacing(_ field: String, _ value: String?) -> String {
        let pairs = [
          ("formatVersion", "1"), ("appVersion", #""1.0.0""#), ("schemaVersion", "7"),
          ("createdAt", #""2026-09-18""#), ("platform", #""macOS""#), ("rowCounts", #"{"t":1}"#),
          ("checksums", #"{"a":"b"}"#),
        ]
        let body = pairs.compactMap { name, original -> String? in
          if name != field { return "\"\(name)\":\(original)" }
          return value.map { "\"\(name)\":\($0)" }
        }
        return "{" + body.joined(separator: ",") + "}"
      }
      var texts: [String] = ["{" + base + "}"]
      for field in [
        "formatVersion", "appVersion", "schemaVersion", "createdAt", "platform", "rowCounts",
        "checksums",
      ] {
        texts.append(replacing(field, nil))
        texts.append(replacing(field, "null"))
        texts.append(replacing(field, #""7""#))
        texts.append(replacing(field, "7"))
        texts.append(replacing(field, "true"))
        texts.append(replacing(field, "[]"))
        texts.append(replacing(field, "{}"))
      }
      for number in [
        "1.0", "1.5", "1e0", "12.0e1", "-0", "1e-400", "1e19", "9223372036854775807",
        "9223372036854775808", "-9223372036854775808", "9007199254740993.0",
        "1.000000000000000000001",
        "1.0000000000000002", "100e-2",
      ] {
        texts.append(replacing("schemaVersion", number))
      }
      for value in [
        #""18.09.2026""#, #""2026-13-01""#, #""2026-02-30""#, #""2026-9-1""#, #""-2026-09-18""#,
        #""2026-09-18-01""#, #""+2026-09-18""#, #""""#,
      ] {
        texts.append(replacing("createdAt", value))
      }
      for value in [
        #"{"t":"1"}"#, #"{"t":null}"#, #"{"t":1.5}"#, #"{"t":1,"t":"x"}"#, #"{"t":1,"u":2,}"#,
        #"[1]"#,
      ] {
        texts.append(replacing("rowCounts", value))
      }
      texts += [
        "[1, 2]", "1", "", "{", "{} x", #"{"a":1,}"#,
        "{\"formatVersion\":1,\"appVersion\":\"a\tb\"}",
        #"{"formatVersion":1,"formatVersion":2,"appVersion":5}"#,
        #"{"formatVersion":01}"#, #"{"formatVersion":+1}"#, #"{"formatVersion":Infinity}"#,
        #"{"formatVersion":1,"appVersion":"\ud800"}"#, #"{"formatVersion":1,"appVersion":"😀\/"}"#,
        " \n\t\r{" + base + "}\n ", "{" + base + ",\"future\":{\"nested\":[1,2,3]}}",
        "{" + base + "} // comment",
      ]
      var raw: [[UInt8]] = texts.map { Array($0.utf8) }
      raw.append([0xEF, 0xBB, 0xBF] + Array(("{" + base + "}").utf8))
      raw.append(
        [0xFF, 0xFE] + ("{" + base + "}").utf16.flatMap { [UInt8($0 & 0xFF), UInt8($0 >> 8)] })
      raw.append(
        [0xFE, 0xFF] + ("{" + base + "}").utf16.flatMap { [UInt8($0 >> 8), UInt8($0 & 0xFF)] })
      raw.append(Array(#"{"formatVersion":1,"appVersion":""#.utf8) + [0xC3] + Array(#""}"#.utf8))
      raw.append(
        Array("[".utf8) + Array(repeating: UInt8(ascii: "["), count: 600)
          + Array(repeating: UInt8(ascii: "]"), count: 601))
      for data in raw {
        let expected: [String: Any]
        do {
          expected = ["manifest": Self.manifest(try ArchiveManifest.decode(Data(data)))]
        } catch {
          expected = ["error": Self.error(error)]
        }
        cases.append([
          "input": ["kind": "decode", "text": base64(data)], "expected": expected,
        ])
      }
      try VectorFile.check("CoreArchive/manifest", cases: cases)
    }

    // MARK: Archives

    private static let iterations = 1_000

    @Test func archives() throws {
      var cases: [[String: Any]] = []
      let salt = bytes(16, seed: 21)
      let nonce = bytes(12, seed: 22)
      let sample = Self.archiveInput(
        files: [
          (ArchivePaths.database, Data([0x53, 0x51, 0x4C, 0x69, 0x74, 0x65])),
          (
            ArchivePaths.csv(table: "transactions"),
            Data("id,date,amount\n1,2026-09-17,250.0000\n2,2026-09-18,-120.0000\n".utf8)
          ),
          (ArchivePaths.csv(table: "people"), Data("id,name\n1,Sample\n".utf8)),
          (ArchivePaths.settings, Data("{\"language\":\"ru\"}".utf8)),
          (
            "attachments/" + String(SHA256.hexDigest(Data("p".utf8)).prefix(2)) + "/"
              + String(SHA256.hexDigest(Data("p".utf8)).dropFirst(2).prefix(2)) + "/"
              + SHA256.hexDigest(Data("p".utf8)), Data("p".utf8)
          ),
        ], rows: [("transactions", 2), ("people", 1), ("budgets", 41)])
      let inputs: [[String: Any]] = [
        sample,
        Self.archiveInput(files: [], created: "1975-05-05"),
        Self.archiveInput(files: [(ArchivePaths.settings, Data())], schema: 99),
        Self.archiveInput(
          files: [(ArchivePaths.csv(table: "notes"), Data("\u{FEFF}\nid\n1,\"a\nb\"\n\n2\n".utf8))],
          rows: [("notes", 2)]),
        Self.archiveInput(
          files: [(ArchivePaths.csv(table: "notes"), Data("id\n1\n".utf8))], rows: [("notes", 3)]),
        Self.archiveInput(
          files: [(ArchivePaths.csv(table: "notes"), Data("id\n1\n".utf8))], rows: [("notes", -1)]),
        Self.archiveInput(files: [(ArchivePaths.manifest, Data("{}".utf8))]),
        Self.archiveInput(files: [("../x", Data())]),
      ]
      let composed = "\u{043F}\u{0430}\u{0440}\u{043E}\u{043B}\u{044C} \u{0439}"
      let decomposed = "\u{043F}\u{0430}\u{0440}\u{043E}\u{043B}\u{044C} \u{0438}\u{0306}"
      for input in inputs {
        var expected: [String: Any] = [:]
        do {
          let builder = try Self.builder(input)
          let plain = try builder.build()
          expected["plain"] = base64(plain)
          expected["sealed"] = base64(
            try builder.build(
              password: decomposed, cipher: VectorCipher(), salt: salt, nonce: nonce,
              iterations: Self.iterations))
          var random = VectorSplitMix(seed: 7)
          expected["sealed_random"] = base64(
            try builder.build(
              password: "", cipher: VectorCipher(), random: &random, iterations: 1))
        } catch {
          expected = ["error": Self.error(error)]
        }
        cases.append([
          "input": [
            "iterations": Self.iterations, "kind": "build", "metadata": input,
            "nonce": base64(nonce), "password": decomposed, "random_iterations": 1,
            "random_password": "", "random_seed": "7", "salt": base64(salt),
          ],
          "expected": expected,
        ])
      }

      // Opening: the plain and sealed archives above, edited, cut and with every password.
      let builder = try Self.builder(sample)
      let plain = [UInt8](try builder.build())
      let sealed = [UInt8](
        try builder.build(
          password: decomposed, cipher: VectorCipher(), salt: salt, nonce: nonce,
          iterations: Self.iterations))
      var unreadable = ZipWriter()
      try unreadable.add(path: ArchivePaths.manifest, text: #"{"formatVersion":"one"}"#)
      var noManifest = ZipWriter()
      try noManifest.add(path: ArchivePaths.settings, text: "{}")
      var newer = ZipWriter()
      var future = builder.manifest()
      future = ArchiveManifest(
        formatVersion: 2, appVersion: future.appVersion, schemaVersion: 1,
        createdAt: future.createdAt, platform: future.platform, rowCounts: [:], checksums: [:])
      try newer.add(path: ArchivePaths.manifest, data: try future.encoded())
      var older = ZipWriter()
      try older.add(
        path: ArchivePaths.manifest,
        data: try ArchiveManifest(
          formatVersion: 0, appVersion: "0", schemaVersion: 1, createdAt: future.createdAt,
          platform: "macOS", rowCounts: [:], checksums: [:]
        ).encoded())
      var extra = ZipWriter()
      for entry in try ZipReader.entries(in: Data(plain)) {
        try extra.add(path: entry.path, data: entry.data)
      }
      try extra.add(path: "data/csv/extra.csv", text: "id\n1\n")
      var changed = ZipWriter()
      for entry in try ZipReader.entries(in: Data(plain)) {
        var data = entry.data
        if entry.path == ArchivePaths.database { data[data.startIndex] ^= 1 }
        try changed.add(path: entry.path, data: data)
      }
      var upper = ZipWriter()
      try upper.add(
        path: ArchivePaths.manifest,
        data: try ArchiveManifest(
          appVersion: "1", schemaVersion: 1, createdAt: future.createdAt, platform: "Windows",
          rowCounts: [:],
          checksums: [ArchivePaths.settings: SHA256.hexDigest(Data("{}".utf8)).uppercased()]
        ).encoded())
      try upper.add(path: ArchivePaths.settings, text: "{}")
      func flipped(_ data: [UInt8], _ index: Int) -> [UInt8] {
        var copy = data
        copy[index] ^= 0x01
        return copy
      }
      let openings: [(String, [UInt8], String?, Int)] = [
        ("plain", plain, nil, 7), ("plain_old_schema", plain, nil, 99),
        ("plain_new_schema", plain, nil, 6),
        ("plain_with_password", plain, "x", 7),
        ("sealed_without_password", sealed, nil, 7),
        ("sealed_composed", sealed, composed, 7), ("sealed_decomposed", sealed, decomposed, 7),
        ("sealed_wrong", sealed, "parol", 7), ("sealed_empty_password", sealed, "", 7),
        ("sealed_edited_body", flipped(sealed, 60), decomposed, 7),
        ("sealed_edited_salt", flipped(sealed, 20), decomposed, 7),
        ("sealed_edited_tag", flipped(sealed, sealed.count - 1), decomposed, 7),
        ("sealed_cut_header", Array(sealed.prefix(47)), decomposed, 7),
        ("sealed_cut_tag", Array(sealed.prefix(63)), decomposed, 7),
        ("sealed_cut_magic", Array(sealed.prefix(7)), decomposed, 7),
        (
          "sealed_version_two",
          {
            var c = sealed; c[8] = 2; return c
          }(), decomposed, 7
        ),
        (
          "sealed_reserved",
          {
            var c = sealed; c[14] = 1; return c
          }(), decomposed, 7
        ),
        (
          "sealed_iterations_zero",
          {
            var c = sealed; c[16] = 0; c[17] = 0; c[18] = 0; c[19] = 0; return c
          }(), decomposed, 7
        ),
        ("unreadable_manifest", [UInt8](try unreadable.finish()), nil, 7),
        ("no_manifest", [UInt8](try noManifest.finish()), nil, 7),
        ("newer_format", [UInt8](try newer.finish()), nil, 7),
        ("older_format", [UInt8](try older.finish()), nil, 7),
        ("extra_file", [UInt8](try extra.finish()), nil, 7),
        ("changed_file", [UInt8](try changed.finish()), nil, 7),
        ("upper_case_digest", [UInt8](try upper.finish()), nil, 7),
        ("cut_plain", Array(plain.prefix(plain.count / 2)), nil, 7),
      ]
      for (name, data, password, supported) in openings {
        let expected: [String: Any]
        do {
          let archive =
            try password.map {
              try ArchiveOpener.open(
                Data(data), password: $0, cipher: VectorCipher(), supportedSchemaVersion: supported)
            } ?? ArchiveOpener.open(Data(data), supportedSchemaVersion: supported)
          expected = ["opened": Self.opened(archive)]
        } catch {
          expected = ["error": Self.error(error)]
        }
        cases.append([
          "input": [
            "container": base64(data), "kind": "open", "name": name,
            "password": VectorFile.nullable(password), "supported_schema": supported,
          ],
          "expected": expected,
        ])
      }
      try VectorFile.check("CoreArchive/archives", cases: cases)
    }

    // MARK: Header

    @Test func header() throws {
      var cases: [[String: Any]] = []
      let salt = bytes(16, seed: 31)
      let nonce = bytes(12, seed: 32)
      let good = [UInt8](
        try EncryptionHeader(iterations: 600_000, salt: salt, nonce: nonce).encoded())
      func changed(_ offset: Int, _ value: UInt8) -> [UInt8] {
        var copy = good
        copy[offset] = value
        return copy
      }
      let headers: [(String, [UInt8])] = [
        ("good", good), ("cut", Array(good.prefix(47))), ("magic_only", Array(good.prefix(8))),
        ("short", Array(good.prefix(5))), ("foreign_magic", changed(7, UInt8(ascii: "2"))),
        ("version", changed(8, 2)), ("derivation", changed(10, 9)), ("cipher", changed(12, 9)),
        ("reserved", changed(15, 1)), ("iterations_zero", changed(16, 0)),
        (
          "iterations_max",
          Array(good.prefix(16)) + [0xFF, 0xFF, 0xFF, 0xFF] + Array(good.suffix(28))
        ),
        (
          "iterations_bound",
          Array(good.prefix(16)) + [0x80, 0x96, 0x98, 0x00] + Array(good.suffix(28))
        ),
        (
          "iterations_past_bound",
          Array(good.prefix(16)) + [0x81, 0x96, 0x98, 0x00] + Array(good.suffix(28))
        ),
        (
          "iterations_foreign_50m",
          Array(good.prefix(16)) + [0x80, 0xF0, 0xFA, 0x02] + Array(good.suffix(28))
        ),
        ("with_tail", good + [1, 2, 3]),
      ]
      for (name, data) in headers {
        let expected: [String: Any]
        do {
          let header = try EncryptionHeader.decode(Data(data))
          expected = [
            "header": [
              "iterations": header.iterations, "nonce": base64(header.nonce),
              "salt": base64(header.salt), "version": Int(header.version),
            ]
          ]
        } catch {
          expected = ["error": Self.error(error)]
        }
        cases.append([
          "input": ["data": base64(data), "kind": "decode", "name": name], "expected": expected,
        ])
      }
      for (iterations, saltCount, nonceCount) in [
        (1, 16, 12), (10_000_000, 16, 12), (0, 16, 12), (10_000_001, 16, 12),
        (50_000_000, 16, 12), (600_000, 15, 12),
        (600_000, 16, 13),
      ] {
        let expected: [String: Any]
        do {
          expected = [
            "encoded": base64(
              try EncryptionHeader(
                iterations: iterations, salt: bytes(saltCount, seed: 33),
                nonce: bytes(nonceCount, seed: 34)
              ).encoded())
          ]
        } catch {
          expected = ["error": Self.error(error)]
        }
        cases.append([
          "input": [
            "iterations": iterations, "kind": "encode", "nonce_count": nonceCount,
            "salt_count": saltCount,
          ],
          "expected": expected,
        ])
      }
      let passwords = [
        "", "password", "пароль",
        "\u{043F}\u{0430}\u{0440}\u{043E}\u{043B}\u{044C} \u{0438}\u{0306}",
        "e\u{0301}\u{0327}", "\u{212B}", "\u{1E9B}\u{0323}", "한국어", "\u{1100}\u{1161}\u{11A8}",
        "🙂\u{FE0F}", "па\u{0}роль", "\u{FB01}", "\u{0958}", "Å\u{030A}",
      ]
      let header = try EncryptionHeader(iterations: 3, salt: salt, nonce: nonce)
      for password in passwords {
        cases.append([
          "input": [
            "iterations": 3, "kind": "password", "nonce": base64(nonce), "password": password,
            "salt": base64(salt),
          ],
          "expected": [
            "bytes": base64(EncryptionHeader.passwordBytes(password)),
            "key": hex(header.deriveKey(password: password)),
          ],
        ])
      }
      for seed: UInt64 in [0, 1, 20_260_918] {
        var source = VectorSplitMix(seed: seed)
        let salt = EncryptionHeader.makeSalt(using: &source)
        let nonce = EncryptionHeader.makeNonce(using: &source)
        cases.append([
          "input": ["kind": "random", "seed": String(seed)],
          "expected": ["nonce": base64(nonce), "salt": base64(salt)],
        ])
      }
      try VectorFile.check("CoreArchive/header", cases: cases)
    }

    // MARK: Peek and rows

    @Test func peek() throws {
      var cases: [[String: Any]] = []
      let sample = Self.archiveInput(
        files: [(ArchivePaths.csv(table: "transactions"), Data("id\n1\n2\n3\n".utf8))],
        rows: [("transactions", 3), ("categories", 0)], schema: 19, created: "2026-11-01",
        app: "2.7.0")
      let plain = [UInt8](try Self.builder(sample).build())
      let report = [UInt8](
        try Self.builder(Self.archiveInput(files: [], rows: [("report", 4)])).build())
      var notes = ZipWriter()
      try notes.add(path: "notes.txt", text: "hello")
      let sealed = [UInt8](
        try Self.builder(sample).build(
          password: "secret", cipher: VectorCipher(), salt: bytes(16, seed: 1),
          nonce: bytes(12, seed: 2),
          iterations: 1))
      let files: [(String, [UInt8])] = [
        ("plain", plain), ("plain_prefix", Array(plain.prefix(200))), ("report", report),
        ("sealed", sealed), ("sealed_magic", Array(sealed.prefix(8))), ("nothing", []),
        ("csv", Array("id,name\n1,A\n".utf8)), ("notes", [UInt8](try notes.finish())),
        ("cut_inside", Array(plain.prefix(40))),
        (
          "deflate",
          {
            var c = plain; c[8] = 8; return c
          }()
        ),
        (
          "descriptor",
          {
            var c = plain; c[6] |= 0x08; return c
          }()
        ),
      ]
      for (name, data) in files {
        let expected: [String: Any]
        switch ArchivePeek.read(prefix: Data(data)) {
        case .encrypted: expected = ["result": "encrypted"]
        case .unreadable: expected = ["result": "unreadable"]
        case .plain(let facts):
          expected = [
            "app_version": facts.appVersion, "created_at": facts.createdAt.iso,
            "operations": VectorFile.nullable(facts.operations.map(String.init)), "result": "plain",
            "schema_version": facts.schemaVersion, "tables": facts.tables,
          ]
        }
        cases.append([
          "input": ["data": base64(data), "kind": "peek", "name": name], "expected": expected,
        ])
      }
      for text in [
        "", "id\n", "id\n1\n2", "id\r\n1\r\n", "id\r1\r", "\u{FEFF}\nid\n1",
        "id\n\"a\nb\"\n\n\n2\n",
        "id\n\"\"\n", "id\n   \n", "\u{FEFF}\u{FEFF}\nid\n", "id\n\"unterminated\n1\n2", "\n\n\n",
      ] {
        cases.append([
          "input": ["csv": base64(Data(text.utf8)), "kind": "rows"],
          "expected": ["rows": ArchiveOpener.countCSVRows(Data(text.utf8))],
        ])
      }
      try VectorFile.check("CoreArchive/peek", cases: cases)
    }

    // MARK: Recovery code and sync key

    @Test func recovery() throws {
      var cases: [[String: Any]] = []
      for seed: UInt64 in [1, 2, 3, 2026] {
        let entropy = bytes(32, seed: seed)
        let key = try #require(SyncKey(bytes: entropy))
        cases.append([
          "input": ["entropy": base64(entropy), "kind": "key"],
          "expected": [
            "fingerprint": key.fingerprint, "journal": base64(key.key(for: .journal)),
            "snapshot": base64(key.key(for: .snapshot)), "words": key.recoveryWords,
          ],
        ])
      }
      let words = try #require(RecoveryCode.words(for: bytes(32, seed: 5)))
      var swapped = words
      swapped.swapAt(0, 1)
      var unknown = words
      unknown[5] = "bitcoinz"
      var short = words
      short[2] = "abc"
      var typed: [String] = [words.joined(separator: " ")]
      typed.append(words.joined(separator: ",\n  ").uppercased())
      typed.append(words.map { String($0.prefix(4)) }.joined(separator: " "))
      typed.append(words.dropLast().joined(separator: " "))
      typed.append(unknown.joined(separator: " "))
      typed.append(short.joined(separator: " "))
      typed.append(swapped.joined(separator: " "))
      typed.append("")
      typed.append(words.joined(separator: "\u{00A0}"))
      typed.append(words.joined(separator: ";").capitalized)
      typed.append(words.joined(separator: "-"))
      typed.append(words.joined(separator: "\u{2028}"))
      for text in typed {
        let expected: [String: Any]
        switch RecoveryCode.entropy(from: text) {
        case .success(let entropy): expected = ["entropy": base64(entropy)]
        case .failure(.wrongCount(let found)):
          expected = ["problem": "wrong_count", "value": found]
        case .failure(.unknownWord(let index)):
          expected = ["problem": "unknown_word", "value": index]
        case .failure(.checksum): expected = ["problem": "checksum"]
        }
        cases.append(["input": ["kind": "typed", "text": text], "expected": expected])
      }
      var generator = VectorGenerator(seed: 2026)
      let generated = SyncKey.generate(using: &generator)
      cases.append([
        "input": ["kind": "generate", "seed": "2026"],
        "expected": ["bytes": base64(generated.bytes)],
      ])
      try VectorFile.check("CoreArchive/recovery", cases: cases)
    }

    // MARK: Backups

    @Test func backups() throws {
      var cases: [[String: Any]] = []
      let calendars: [(String, Int, Int)] = [
        ("Europe/Moscow", 2, 4), ("America/New_York", 1, 1), ("Asia/Kolkata", 7, 3), ("GMT", 2, 4),
      ]
      let kinds: [BackupEntry.Kind] = [
        .change, .change, .change, .daily, .beforeUpdate, .beforeRestore, .beforeImport,
        .beforeRepair,
      ]
      let names: [BackupEntry.Kind: String] = [
        .change: "change", .daily: "daily", .beforeUpdate: "before_update",
        .beforeRestore: "before_restore", .beforeImport: "before_import",
        .beforeRepair: "before_repair",
      ]
      let nows: [Int64] = [1_792_486_800, 1_793_484_000, 1_773_532_200, 1_796_947_200]
      for (index, (zone, firstWeekday, minimumDays)) in calendars.enumerated() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: zone)!
        calendar.firstWeekday = firstWeekday
        calendar.minimumDaysInFirstWeek = minimumDays
        let now = nows[index]
        var source = VectorSplitMix(seed: UInt64(100 + index))
        var entries: [BackupEntry] = []
        for number in 0..<300 {
          let ago = Int64(source.nextUInt64() % 900) * 86_400 + Int64(source.nextUInt64() % 86_400)
          let kind = kinds[Int(source.nextUInt64() % UInt64(kinds.count))]
          entries.append(
            BackupEntry(
              id: "b\(number % 7)-\(number)",
              moment: Date(timeIntervalSince1970: Double(now - ago)),
              kind: kind, isVerified: source.nextUInt64() % 30 != 0,
              bytes: Int64(source.nextUInt64() % 900_000_000)))
        }
        // Two copies at the very same moment: the later name is the newer one.
        entries.append(
          BackupEntry(
            id: "same-a", moment: Date(timeIntervalSince1970: Double(now - 3 * 86_400)),
            kind: .change))
        entries.append(
          BackupEntry(
            id: "same-b", moment: Date(timeIntervalSince1970: Double(now - 3 * 86_400)),
            kind: .change))
        let date = Date(timeIntervalSince1970: Double(now))
        let plan = BackupSpace.freeUp(
          entries: entries, freeBytes: 300_000_000, now: date, calendar: calendar)
        let runs = [
          now, now - 86_400 * 200, now - 86_400 * 33 + 7_000, 1_774_738_800, 1_772_953_200,
          1_793_502_000,
        ]
        cases.append([
          "input": [
            "calendar": ["first_weekday": firstWeekday, "minimum_days": minimumDays, "zone": zone],
            "entries": entries.map {
              [
                "bytes": String($0.bytes), "id": $0.id, "kind": names[$0.kind]!,
                "moment": String(Int64($0.moment.timeIntervalSince1970)), "verified": $0.isVerified,
              ] as [String: Any]
            },
            "free_bytes": "300000000", "kind": "rules", "now": String(now),
            "runs": runs.map(String.init),
          ],
          "expected": [
            "before_update": BackupSpace.beforeUpdateOlderThanAYear(
              entries: entries, now: date, calendar: calendar
            ).map(\.id),
            "deletions": BackupThinning.deletions(of: entries, now: date, calendar: calendar).map(
              \.id),
            "free_up": plan.removals.map(\.id), "stays_low": plan.staysLow,
            "next_runs": runs.map {
              String(
                Int64(
                  BackupSpace.nextDailyRun(
                    after: Date(timeIntervalSince1970: Double($0)), calendar: calendar
                  ).timeIntervalSince1970))
            },
            "weeks": (0..<40).map { offset -> [Int] in
              let day = Date(timeIntervalSince1970: Double(now - Int64(offset) * 86_400 * 9))
              let parts = calendar.dateComponents([.yearForWeekOfYear, .weekOfYear], from: day)
              return [parts.yearForWeekOfYear ?? 0, parts.weekOfYear ?? 0]
            },
          ],
        ])
      }
      try VectorFile.check("CoreArchive/backups", cases: cases)
    }

    // MARK: Attachments and privacy

    @Test func rules() throws {
      var cases: [[String: Any]] = []
      for hash in [
        String(repeating: "ab", count: 32), String(repeating: "AB", count: 32),
        String(repeating: "a", count: 63),
        String(repeating: "g", count: 64), "../" + String(repeating: "ab", count: 32), "",
      ] {
        let path = AttachmentArchive.path(forHash: hash)
        cases.append([
          "input": ["hash": hash, "kind": "hash_path"],
          "expected": [
            "back": VectorFile.nullable(path.flatMap(AttachmentArchive.hash(forPath:))),
            "path": VectorFile.nullable(path), "valid": AttachmentHash.isValid(hash),
          ],
        ])
      }
      for path in [
        "attachments/ab/ab/" + String(repeating: "ab", count: 32),
        "attachments/cd/ab/" + String(repeating: "ab", count: 32),
        "attachments/AB/AB/" + String(repeating: "AB", count: 32),
        "attachments/ab/AB/" + String(repeating: "AB", count: 32),
        "attachments/../" + String(repeating: "ab", count: 32), "data/csv/x.csv",
        "attachments/ab/ab/ab/x",
      ] {
        cases.append([
          "input": ["kind": "path_hash", "path": path],
          "expected": ["hash": VectorFile.nullable(AttachmentArchive.hash(forPath: path))],
        ])
      }
      var source = VectorSplitMix(seed: 41)
      let start = Date(timeIntervalSince1970: 1_800_000_000)
      let rows: [AttachedFile] = (0..<40).map { index in
        AttachedFile(
          id: UUID(uuidString: String(format: "00000000-0000-0000-0000-%012d", index))!,
          ownerKind: .transaction,
          ownerId: UUID(uuidString: "00000000-0000-0000-0000-000000000000")!,
          contentHash: String(repeating: String(index % 13, radix: 16), count: 64), fileName: "x",
          byteSize: Int64(source.nextUInt64() % 3_000), kind: .receipt,
          addedAt: start.addingTimeInterval(Double(source.nextUInt64() % 1_000_000)))
      }
      for (bytes, entries, maximumBytes, maximumEntries) in [
        (0, 0, 20_000, 100), (1_000, 3, 10_000, 9), (0, 0, Int64(UInt32.max), 65_535),
      ] as [(Int64, Int, Int64, Int)] {
        let plan = AttachmentArchive.plan(
          for: rows, baseBytes: bytes, baseEntries: entries, maximumBytes: maximumBytes,
          maximumEntries: maximumEntries)
        cases.append([
          "input": [
            "base_bytes": String(bytes), "base_entries": entries, "kind": "plan",
            "maximum_bytes": String(maximumBytes), "maximum_entries": maximumEntries,
            "rows": rows.map {
              [
                "added_at": String(Int64($0.addedAt.timeIntervalSince1970)),
                "byte_size": String($0.byteSize), "hash": $0.contentHash,
              ] as [String: Any]
            },
          ],
          "expected": [
            "included": plan.included.map { [$0.hash, String($0.byteSize)] },
            "skipped": plan.skipped.map { [$0.hash, String($0.byteSize)] },
          ],
        ])
      }
      for bytes: Int64 in [
        -5, 0, 999, 1_000, 1_049, 12_345_678, 999_999_999, 2_560_000_000, Int64.max,
      ] {
        let size = StorageSize(bytes: bytes)
        cases.append([
          "input": ["bytes": String(bytes), "kind": "size"],
          "expected": ["number": size.number, "unit": size.unit.rawValue],
        ])
      }
      for stored: Int? in [nil, 0, -4, 1, 90, 3650, 3651, 100_000] {
        cases.append([
          "input": [
            "kind": "journal_days", "stored": VectorFile.nullable(stored.map(String.init)),
          ],
          "expected": ["days": PrivacyJournalRules.days(stored: stored)],
        ])
      }
      try VectorFile.check("CoreArchive/rules", cases: cases)
    }
  }

  private func base64(_ data: Data) -> String { data.base64EncodedString() }
  private func base64(_ bytes: [UInt8]) -> String { Data(bytes).base64EncodedString() }
  private func hex(_ bytes: [UInt8]) -> String { SHA256.hexString(bytes) }

  private func bytes(_ count: Int, seed: UInt64) -> [UInt8] {
    var source = VectorSplitMix(seed: seed)
    return (0..<count).map { _ in UInt8(truncatingIfNeeded: source.nextUInt64()) }
  }

  /// The stand-in cipher of the archive tests, byte for byte: a keystream of SHA-256 blocks over
  /// `key || nonce || counter`, and an HMAC-SHA-256 over `nonce || ciphertext` cut to the 16 bytes
  /// AES-GCM spends on its tag.
  private struct VectorCipher: ArchiveCipher {
    struct Refused: Error {}

    func seal(plaintext: Data, key: Data, nonce: Data) throws -> Data {
      let stream = keystream(count: plaintext.count, key: key, nonce: nonce)
      var output = Data(zip(plaintext, stream).map { $0 ^ $1 })
      output.append(contentsOf: tag(key: key, nonce: nonce, ciphertext: [UInt8](output)))
      return output
    }

    func open(sealed: Data, key: Data, nonce: Data) throws -> Data {
      let all = [UInt8](sealed)
      guard all.count >= EncryptionHeader.tagByteCount else { throw Refused() }
      let split = all.count - EncryptionHeader.tagByteCount
      let ciphertext = [UInt8](all[0..<split])
      guard
        HMACSHA256.equal(
          [UInt8](all[split...]), tag(key: key, nonce: nonce, ciphertext: ciphertext))
      else { throw Refused() }
      return Data(
        zip(ciphertext, keystream(count: ciphertext.count, key: key, nonce: nonce)).map { $0 ^ $1 })
    }

    private func keystream(count: Int, key: Data, nonce: Data) -> [UInt8] {
      var stream = [UInt8]()
      var counter: UInt32 = 0
      while stream.count < count {
        var block = [UInt8](key) + [UInt8](nonce)
        block += [24, 16, 8, 0].map { UInt8(truncatingIfNeeded: counter >> $0) }
        stream.append(contentsOf: SHA256.hash(block))
        counter += 1
      }
      return stream
    }

    private func tag(key: Data, nonce: Data, ciphertext: [UInt8]) -> [UInt8] {
      let code = HMACSHA256(key: key).authenticationCode(for: [UInt8](nonce) + ciphertext)
      return [UInt8](code[0..<EncryptionHeader.tagByteCount])
    }
  }

  /// SplitMix64, the seeded source of the archive tests.
  private struct VectorSplitMix: RandomSource {
    private var state: UInt64
    init(seed: UInt64) { state = seed }

    mutating func nextUInt64() -> UInt64 {
      state = state &+ 0x9E37_79B9_7F4A_7C15
      var result = state
      result = (result ^ (result >> 30)) &* 0xBF58_476D_1CE4_E5B9
      result = (result ^ (result >> 27)) &* 0x94D0_49BB_1331_11EB
      return result ^ (result >> 31)
    }
  }

  private struct VectorGenerator: RandomNumberGenerator {
    var inner: VectorSplitMix
    init(seed: UInt64) { inner = VectorSplitMix(seed: seed) }
    mutating func next() -> UInt64 { inner.nextUInt64() }
  }

#endif
