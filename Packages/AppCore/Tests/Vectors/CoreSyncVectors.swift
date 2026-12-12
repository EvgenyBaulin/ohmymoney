// The vectors are recorded on macOS, and the bytes are checked against the Foundation of macOS;
// on Linux the Rust core checks the same files (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreKit
  import Foundation
  import Testing

  @testable import CoreSync

  /// The exchange vectors: the journal file and its name to the byte, what a damaged or newer file
  /// is refused as, the merge of a set of files applied in many orders (the result may not depend on
  /// the order), the stored form of the exchange memory, the history of an operation, a whole run
  /// over a folder and the sealed form of a file. Every key is lower-case letters and underscores;
  /// field dictionaries travel as their JSON text, bytes as base64, stamps as «instant|device».
  ///
  /// The data is synthetic: devices, rows and notes come from a seeded generator, with texts in two
  /// Unicode forms on purpose, since Swift compares strings by canonical equivalence.
  @Suite("CoreSync vectors")
  struct CoreSyncVectors {
    // MARK: Synthetic data

    struct SplitMix {
      var state: UInt64
      mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
      }
      mutating func below(_ bound: Int) -> Int { Int(next() % UInt64(bound)) }
      mutating func shuffled<T>(_ items: [T]) -> [T] {
        var a = items
        guard a.count > 1 else { return a }
        for i in stride(from: a.count - 1, to: 0, by: -1) { a.swapAt(i, below(i + 1)) }
        return a
      }
    }

    func at(_ second: Int, day: String = "2026-11-03") -> SyncInstant {
      SyncInstant(
        String(format: "%@T%02d:%02d:%02dZ", day, second / 3600, second / 60 % 60, second % 60))!
    }

    let notes = [
      "кофе", "Кофе", "café", "cafe\u{0301}", "ёлка", "е\u{0308}лка", "tea", "", "a/b",
      "line\nbreak",
      "\"quoted\"", "👨‍👩‍👧", "Ⅻ", "x",
    ]

    func fields(_ rng: inout SplitMix, deleted: Bool) -> [String: SyncValue] {
      var out: [String: SyncValue] = [
        "description": .string(notes[rng.below(notes.count)]),
        "amount_e4": .int(Int64(rng.below(2_000_000)) - 500_000),
      ]
      switch rng.below(5) {
      case 0: out["flag"] = .bool(rng.below(2) == 0)
      case 1: out["note"] = .null
      case 2:
        out["external_id"] = .string(
          ["reconcile:r1", "tax:2026", "sched:x", "reconcile"][rng.below(4)])
      default: break
      }
      out["deleted_at"] = deleted ? .string("2026-11-03T12:00:00Z") : .null
      return out
    }

    // MARK: Writing the output

    func fieldsText(_ fields: [String: SyncValue]) -> String {
      let encoder = JSONEncoder()
      encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
      return String(decoding: try! encoder.encode(fields), as: UTF8.self)
    }

    func stampText(_ stamp: VersionStamp) -> String {
      "\(stamp.updatedAt.text)|\(stamp.deviceId)"
    }

    func optionalStamp(_ stamp: VersionStamp?) -> Any { stamp.map(stampText) ?? NSNull() }

    func version(_ v: RecordVersion) -> [String: Any] {
      [
        "stamp": stampText(v.stamp), "op": v.op.rawValue, "fields": fieldsText(v.fields),
        "base": optionalStamp(v.base),
        "resolves": v.resolves.map { $0.map(stampText) as Any } ?? NSNull(),
        "sequence": v.sequence, "index": v.index,
      ]
    }

    func dispositionName(_ d: SyncDisposition) -> String {
      switch d {
      case .keepLocal: "keepLocal"
      case .applyWinner: "applyWinner"
      case .conflict: "conflict"
      }
    }

    func keyText(_ key: RecordKey) -> String { "\(key.table)/\(key.uuid)" }

    func record(_ r: ResolvedRecord, devices: [String]) -> [String: Any] {
      [
        "key": keyText(r.key), "winner": version(r.winner), "conflicts": r.conflicts.map(version),
        "contested": r.contested.map { stampText($0.stamp) }, "deleted": r.isDeleted,
        "heads": r.heads.map { stampText($0.stamp) },
        "dispositions": devices.map { dispositionName(r.disposition(ownDeviceId: $0)) },
        "role": SyncRowRole.of(table: r.key.table, fields: r.fields) == .computed
          ? "computed" : "owner",
      ]
    }

    func conflict(_ c: DeviceConflict) -> [String: Any] {
      [
        "key": keyText(c.key), "mine": stampText(c.mine.stamp), "theirs": stampText(c.theirs.stamp),
        "unsettled": c.unsettled.map(stampText), "differing": c.differingFields,
      ]
    }

    func line(_ r: ChangeRecord) -> [String: Any] {
      [
        "seq": r.seq, "key": keyText(r.key), "op": r.op.rawValue, "at": r.at.text,
        "device": r.deviceId, "name": r.deviceName, "fields": fieldsText(r.fields),
        "deleted": r.isDeleted,
      ]
    }

    func value(_ v: SyncValue) -> Any {
      switch v {
      case .null: ["null"]
      case .bool(let b): ["bool", b]
      case .int(let i): ["int", i]
      case .string(let s): ["string", s]
      }
    }

    func event(_ e: HistoryEvent) -> [String: Any] {
      let kind: String =
        switch e.kind {
        case .created: "created"
        case .edited: "edited"
        case .deleted: "deleted"
        case .restored: "restored"
        }
      return [
        "kind": kind, "at": e.at.text, "device": e.deviceId, "name": e.deviceName, "id": e.id,
        "changes": e.changes.map { change -> [String: Any] in
          let scope: String =
            switch change.scope {
            case .operation: "operation"
            case .part(let id): "part:\(id)"
            }
          let what: Any =
            switch change.change {
            case .value(let before, let after): ["value", value(before), value(after)]
            case .partAdded: ["partAdded"]
            case .partRemoved: ["partRemoved"]
            }
          return ["scope": scope, "field": change.field, "change": what]
        },
      ]
    }

    func errorText(_ error: Error) -> String {
      switch error as? SyncError {
      case .unsupportedFormatVersion(let found, let supported)?:
        "unsupportedFormatVersion:\(found):\(supported)"
      case .malformed?: "malformed"
      case .nameMismatch?: "nameMismatch"
      case .fileChanged(let name)?: "fileChanged:\(name)"
      case .codec?: "codec"
      case .plainAfterSealed?: "plainAfterSealed"
      case nil: "other"
      }
    }

    /// Everything the exchange says about a state, in a fixed order.
    func projection(
      _ state: SyncState, devices: [String], operations: [String]
    )
      -> [String: Any]
    {
      let history = ChangeHistory.records(from: state)
      return [
        "records": state.allRecords().map { record($0, devices: devices) },
        "conflicts": state.conflicts().map { keyText($0.key) },
        "open": devices.map { device in state.openConflicts(ownDeviceId: device).map(conflict) },
        "names": devices.map { state.deviceName(of: $0) ?? "" },
        "applied": state.appliedFileNames.sorted(),
        "history": history.map(line),
        "events": operations.map { op in
          ChangeHistory.events(forOperation: op, records: history).map(event)
        },
      ]
    }

    func encode(_ file: JournalFile) -> Data { try! JournalCoder.encode(file) }

    func text(_ data: Data) -> String { String(decoding: data, as: UTF8.self) }

    // MARK: Topics

    /// Names of files, device ids and the moments of the format.
    @Test func format() throws {
      var cases: [[String: Any]] = []
      for (device, sequence) in [
        ("dev-a", 0), ("mac", 7), ("A-1", 1_234_567_890), ("x", 99_999_999_999), ("y", -5),
      ] {
        cases.append([
          "input": ["kind": "name", "device": device, "sequence": sequence],
          "expected": SyncFormat.fileName(deviceId: device, sequence: sequence),
        ])
      }
      let names = [
        "journal-dev-a-0000000003.json", "journal-a-1.json", "notes.txt",
        "journal--0000000001.json",
        "journal-a-000000000x.json", ".writing-journal-a-0000000001.json",
        "journal-a-b-c-0000000012.json", "journal-é-0000000001.json", "journal-a-00000000０1.json",
        "journal-a-0000000001.json\u{0301}", "journal-a\u{0301}-0000000001.json",
        "journal-\(String(repeating: "a", count: 64))-0000000001.json",
        "journal-\(String(repeating: "a", count: 65))-0000000001.json",
        "journal-a_b-0000000001.json", "journal-a-9999999999.json", "JOURNAL-a-0000000001.json",
        "journal-a-0000000001.JSON", "journal-.json", "journal-a-00000000001.json",
        "journal-a\r\nb-0000000001.json",
      ]
      for name in names {
        let parsed = SyncFormat.parse(fileName: name)
        cases.append([
          "input": ["kind": "parse", "name": name],
          "expected": parsed.map { [$0.deviceId, $0.sequence] as Any } ?? NSNull(),
        ])
      }
      for id in [
        "mac", "", "a b", "é", "e\u{0301}", "A-z-0", String(repeating: "x", count: 64), "a\nb",
      ] {
        cases.append([
          "input": ["kind": "device", "id": id], "expected": SyncDevice.isValid(id: id),
        ])
      }
      let texts = [
        "2026-10-21T10:00:00Z", "2026-10-21T10:00:00+03:00", "2026-10-21 10:00:00Z",
        "2025-02-29T10:00:00Z", "2026-02-30T00:00:00Z", "2026-02-31T23:59:59Z",
        "2026-01-32T00:00:00Z", "2026-13-01T00:00:00Z", "2026-00-10T00:00:00Z",
        "2026-01-00T00:00:00Z", "2026-10-21T24:00:00Z", "2026-10-21T23:59:60Z",
        "2026-10-21T99:99:99Z", "9999-12-31T23:59:59Z", "0000-01-01T00:00:00Z",
        "0000-02-29T00:00:00Z", "0001-01-01T00:00:00Z", "1582-10-04T00:00:00Z",
        "1582-10-05T00:00:00Z", "1582-10-10T00:00:00Z", "1582-10-14T24:00:00Z",
        "1582-10-15T00:00:00Z", "1700-02-29T00:00:00Z", "1969-12-31T23:59:59Z",
        "1970-01-01T00:00:00Z", "2026-10-2１T10:00:00Z", "2026-10-21t10:00:00Z",
      ]
      for text in texts {
        let instant = SyncInstant(text)
        var expected: [String: Any] = ["valid": instant != nil]
        if let instant {
          expected["seconds"] =
            instant.date.map { Int64($0.timeIntervalSince1970) as Any } ?? NSNull()
          expected["added"] = [-86_400 * 400, -1, 1, 59, 3_600, 86_400 * 366].map {
            instant.adding(seconds: $0).text
          }
        }
        cases.append(["input": ["kind": "instant", "text": text], "expected": expected])
      }
      for seconds: Int64 in [
        0, -1, 1_790_000_000, 253_402_300_799, 253_402_300_800, -62_135_769_600, -62_167_392_000,
        -62_167_392_001, -12_219_292_800, -12_219_292_801, 3_093_496_444_800, -62_293_536_000,
      ] {
        cases.append([
          "input": ["kind": "date", "seconds": seconds],
          "expected": SyncInstant(date: Date(timeIntervalSince1970: TimeInterval(seconds))).text,
        ])
      }
      // A moment written with five digits of the year reads back, and moves on.
      let wide = SyncInstant(date: Date(timeIntervalSince1970: 253_402_300_800))
      cases.append([
        "input": ["kind": "wide", "seconds": 253_402_300_800],
        "expected": [
          wide.text, wide.date.map { Int64($0.timeIntervalSince1970) as Any } ?? NSNull(),
          wide.adding(seconds: 1).text,
        ],
      ])
      try VectorFile.check("CoreSync/format", cases: cases)
    }

    /// Journal texts read and written again: a refusal, or the file as the coder writes it.
    @Test func coder() throws {
      var cases: [[String: Any]] = []
      func add(_ label: String, _ data: Data) {
        var expected: [String: Any]
        do {
          let file = try JournalCoder.decode(data)
          expected = ["file": text(encode(file)), "name": file.name]
        } catch {
          expected = ["error": errorText(error)]
        }
        cases.append([
          "input": ["label": label, "bytes": data.base64EncodedString()], "expected": expected,
        ])
      }
      let entry =
        #"{"table":"transactions","uuid":"u1","op":"created","fields":{"a":1},"updatedAt":"2026-10-21T10:00:00Z"}"#
      func whole(
        _ entries: String, version: String = "1", device: String = "\"mac\"", sequence: String = "0"
      )
        -> String
      {
        #"{"formatVersion":\#(version),"deviceId":\#(device),"deviceName":"Mac","sequence":\#(sequence),"entries":[\#(entries)]}"#
      }
      let texts: [(String, String)] = [
        ("empty", ""), ("not json", "not json"), ("empty object", "{}"), ("array", "[]"),
        ("version only", #"{"formatVersion":1}"#), ("version 0", #"{"formatVersion":0}"#),
        ("version -1", whole(entry, version: "-1")),
        ("version 99", #"{"formatVersion":99,"x":[1,2]}"#),
        ("version 2 whole", whole(entry, version: "2")),
        ("version text", whole(entry, version: "\"1\"")),
        ("version 1.0", whole(entry, version: "1.0")),
        ("version 1e0", whole(entry, version: "1e0")),
        ("version 1.5", whole(entry, version: "1.5")),
        ("version huge", whole(entry, version: "1e30")),
        ("version null", whole(entry, version: "null")), ("whole", whole(entry)),
        ("no entries", whole("")), ("two entries", whole(entry + "," + entry)),
        ("device with space", whole(entry, device: "\"a b\"")),
        ("device empty", whole(entry, device: "\"\"")),
        ("device number", whole(entry, device: "1")),
        ("sequence -1", whole(entry, sequence: "-1")),
        ("sequence 1.0", whole(entry, sequence: "1.0")),
        ("sequence max", whole(entry, sequence: "9223372036854775807")),
        ("sequence over", whole(entry, sequence: "9223372036854775808")),
        (
          "trailing comma",
          #"{"formatVersion":1,"deviceId":"mac","deviceName":"Mac","sequence":0,"entries":[],}"#
        ),
        (
          "repeated device",
          #"{"formatVersion":1,"deviceId":"mac","deviceId":"a b","deviceName":"Mac","sequence":0,"entries":[]}"#
        ),
        (
          "unknown keys",
          #"{"formatVersion":1,"deviceId":"mac","deviceName":"Mac","sequence":0,"entries":[],"more":{"x":[1]}}"#
        ),
        (
          "deep unknown",
          #"{"formatVersion":1,"deviceId":"mac","deviceName":"Mac","sequence":0,"entries":[],"more":"#
            + String(repeating: "[", count: 600) + String(repeating: "]", count: 600) + "}"
        ),
        ("trailing newline", whole(entry) + "\n"), ("leading space", " " + whole(entry)),
        ("truncated", String(whole(entry).dropLast())),
      ]
      for (label, body) in texts { add(label, Data(body.utf8)) }
      let fieldsCases = [
        #"{"a":1.5}"#, #"{"a":1.0}"#, #"{"a":1e2}"#, #"{"a":-0}"#, #"{"a":true}"#, #"{"a":null}"#,
        #"{"a":"x"}"#, #"{"a":[]}"#, #"{"a":{}}"#, #"{"a":9223372036854775807}"#,
        #"{"a":9223372036854775808}"#, #"{"a":-9223372036854775808}"#, #"{"a":1,"a":2}"#,
        #"{"é":1,"é":2}"#, #"{"é":1,"é":2}"#, #"{"b":1,"B":2,"a10":3,"a9":4,"_":5,"é":6}"#,
        #"{"s":"a\/b\u0001\t\r\n\"\\   😀"}"#, #"{"s":"\ud800"}"#, "[]",
      ]
      for (index, f) in fieldsCases.enumerated() {
        add(
          "fields \(index)",
          Data(
            whole(
              #"{"table":"t","uuid":"u","op":"updated","fields":\#(f),"updatedAt":"2026-10-21T10:00:00Z"}"#
            ).utf8))
      }
      let entryCases = [
        #"{"table":"T!","uuid":"u","op":"created","fields":{},"updatedAt":"2026-10-21T10:00:00Z"}"#,
        #"{"table":"","uuid":"u","op":"created","fields":{},"updatedAt":"2026-10-21T10:00:00Z"}"#,
        #"{"table":"t","uuid":"","op":"created","fields":{},"updatedAt":"2026-10-21T10:00:00Z"}"#,
        #"{"table":"t","uuid":"é","op":"created","fields":{},"updatedAt":"2026-10-21T10:00:00Z"}"#,
        #"{"table":"tablé","uuid":"u","op":"created","fields":{},"updatedAt":"2026-10-21T10:00:00Z"}"#,
        #"{"table":"t","uuid":"u","op":"moved","fields":{},"updatedAt":"2026-10-21T10:00:00Z"}"#,
        #"{"table":"t","uuid":"u","op":"Created","fields":{},"updatedAt":"2026-10-21T10:00:00Z"}"#,
        #"{"table":"t","uuid":"u","op":"deleted","fields":{},"updatedAt":"yesterday"}"#,
        #"{"table":"t","uuid":"u","op":"deleted","fields":{},"updatedAt":"2026-13-45T99:99:99Z"}"#,
        #"{"table":"t","uuid":"u","op":"deleted","updatedAt":"2026-10-21T10:00:00Z"}"#,
        #"{"table":"t","uuid":"u","op":"updated","fields":{},"updatedAt":"2026-10-21T10:00:00Z","base":null,"resolves":null}"#,
        #"{"table":"t","uuid":"u","op":"updated","fields":{},"updatedAt":"2026-10-21T10:00:00Z","base":{"updatedAt":"2026-10-21T09:00:00Z","deviceId":"a b é"},"resolves":[]}"#,
        #"{"table":"t","uuid":"u","op":"updated","fields":{},"updatedAt":"2026-10-21T10:00:00Z","resolves":[{"updatedAt":"2026-10-21T09:00:00Z","deviceId":"x"},{"updatedAt":"2026-10-21T08:00:00Z","deviceId":"y"}]}"#,
        #"{"table":"t","uuid":"u","op":"updated","fields":{},"updatedAt":"2026-10-21T10:00:00Z","base":{"updatedAt":"bad","deviceId":"x"}}"#,
        #"{"table":"t","uuid":"u","op":"updated","fields":{},"updatedAt":"2026-10-21T10:00:00Z","base":{"deviceId":"x"}}"#,
        #"{"table":"t","uuid":"u","op":"updated","fields":{},"updatedAt":"2026-10-21T10:00:00Z","resolves":{}}"#,
        #"{"table":"t_1","uuid":"u/1","op":"updated","fields":{"url":"https://x/y"},"updatedAt":"2026-10-21T10:00:00Z"}"#,
      ]
      for (index, e) in entryCases.enumerated() { add("entry \(index)", Data(whole(e).utf8)) }
      // Byte forms JSONDecoder takes or refuses: marks of byte order, UTF-16, broken UTF-8.
      let plain = Data(whole(entry).utf8)
      add("bom utf8", Data([0xEF, 0xBB, 0xBF]) + plain)
      add("utf16 le", Data([0xFF, 0xFE]) + whole(entry).data(using: .utf16LittleEndian)!)
      add("utf16 be", Data([0xFE, 0xFF]) + whole(entry).data(using: .utf16BigEndian)!)
      add("broken utf8", Data(whole(entry).utf8.map { $0 == UInt8(ascii: "u") ? 0xFF : $0 }))
      // Files the coder wrote itself: every value kind, both Unicode forms, slashes and controls.
      var rng = SplitMix(state: 7)
      for index in 0..<6 {
        var entries: [SyncEntry] = []
        for row in 0..<(1 + rng.below(4)) {
          let op: SyncOp = [.created, .updated, .deleted][rng.below(3)]
          var e = SyncEntry(
            table: ["transactions", "transaction_parts", "places_2"][rng.below(3)],
            uuid: ["u\(row)", "é", "e\u{0301}", "id/\(row)"][rng.below(4)], op: op,
            fields: fields(&rng, deleted: op == .deleted), updatedAt: at(rng.below(86_400)))
          if rng.below(2) == 0 {
            e.base = VersionStamp(updatedAt: at(rng.below(86_400)), deviceId: "dev-b")
          }
          if rng.below(3) == 0 {
            e.resolves = (0..<rng.below(3)).map {
              VersionStamp(updatedAt: at($0 * 7), deviceId: "dev-\($0)")
            }
          }
          entries.append(e)
        }
        let file = JournalFile(
          deviceId: "dev-\(index)", deviceName: ["Mac", "iPhone «Ж»", "", "a/b"][rng.below(4)],
          sequence: rng.below(1000), entries: entries)
        add("written \(index)", encode(file))
      }
      try VectorFile.check("CoreSync/coder", cases: cases)
    }

    /// A set of files applied in many orders: the result (winners, conflicts, what each device
    /// does, the history) is one and the same; what each step changed is recorded per order.
    @Test func merge() throws {
      var cases: [[String: Any]] = []
      func add(
        _ label: String, _ files: [JournalFile], orders: [[Int]], devices: [String],
        operations: [String], orderFree: Bool = true
      ) {
        let named = files.map { ($0, $0.name, encode($0)) }
        var projections: [[String: Any]] = []
        var steps: [[[String]]] = []
        for order in orders {
          var state = SyncState()
          var changed: [[String]] = []
          for index in order {
            let (file, name, bytes) = named[index]
            do {
              let touched = try state.ingest(file, name: name, bytes: bytes)
              changed.append(touched.sorted().map(keyText))
            } catch {
              changed.append(["error:" + errorText(error)])
            }
          }
          steps.append(changed)
          projections.append(projection(state, devices: devices, operations: operations))
        }
        if orderFree {
          let first = try! JSONSerialization.data(
            withJSONObject: projections[0], options: [.sortedKeys])
          for p in projections.dropFirst() {
            #expect(
              try! JSONSerialization.data(withJSONObject: p, options: [.sortedKeys]) == first,
              "\(label)")
          }
        }
        cases.append([
          "input": [
            "label": label, "files": named.map { text($0.2) }, "orders": orders, "devices": devices,
            "operations": operations, "order_free": orderFree,
          ],
          "expected": [
            "steps": steps,
            "projections": orderFree ? [projections[0]] : projections,
          ],
        ])
      }
      func stamp(_ s: Int, _ d: String) -> VersionStamp {
        VersionStamp(updatedAt: at(s), deviceId: d)
      }
      func e(
        _ uuid: String, _ op: SyncOp, _ note: String, _ time: Int, base: VersionStamp? = nil,
        resolves: [VersionStamp]? = nil, table: String = "transactions",
        extra: [String: SyncValue] = [:]
      ) -> SyncEntry {
        var f: [String: SyncValue] = ["description": .string(note)]
        f.merge(extra) { $1 }
        if op == .deleted { f["deleted_at"] = .string("2026-11-03T12:00:00Z") }
        return SyncEntry(
          table: table, uuid: uuid, op: op, fields: f, updatedAt: at(time), base: base,
          resolves: resolves)
      }
      func file(_ d: String, _ s: Int, _ entries: [SyncEntry], name: String? = nil) -> JournalFile {
        JournalFile(deviceId: d, deviceName: name ?? d.uppercased(), sequence: s, entries: entries)
      }
      func every(_ n: Int) -> [[Int]] {
        func perms(_ a: [Int]) -> [[Int]] {
          a.count <= 1
            ? [a]
            : a.indices.flatMap { i -> [[Int]] in
              var rest = a
              let x = rest.remove(at: i)
              return perms(rest).map { [x] + $0 }
            }
        }
        return perms(Array(0..<n))
      }
      // The hand-made cases of the tests, each in every order.
      add(
        "small set",
        [
          file("dev-a", 0, [e("u1", .created, "a1", 1), e("u2", .created, "a2", 2)]),
          file("dev-a", 1, [e("u1", .updated, "a3", 5, base: stamp(1, "dev-a"))]),
          file("dev-b", 0, [e("u1", .updated, "b1", 4, base: stamp(1, "dev-a"))]),
          file("dev-b", 1, [e("u2", .deleted, "b2", 6, base: stamp(2, "dev-a"))]),
          file("dev-c", 0, [e("u3", .created, "c", 3, table: "places")]),
        ], orders: every(5), devices: ["dev-a", "dev-b", "dev-c", "dev-me"],
        operations: ["u1", "u2"])
      add(
        "settled conflict",
        [
          file("mac", 0, [e("u1", .updated, "mine", 5, base: stamp(1, "x"))]),
          file("phone", 0, [e("u1", .updated, "theirs", 9, base: stamp(1, "x"))]),
          file(
            "mac", 1,
            [e("u1", .updated, "mine", 7, base: stamp(5, "mac"), resolves: [stamp(9, "phone")])]),
          file("tablet", 0, [e("u1", .updated, "late", 20, base: stamp(7, "mac"))]),
        ], orders: every(4), devices: ["mac", "phone", "tablet"], operations: ["u1"])
      add(
        "delete against edit",
        [
          file("mac", 0, [e("op", .created, "coffee", 1)]),
          file("mac", 1, [e("op", .updated, "a", 4, base: stamp(1, "mac"))]),
          file("phone", 0, [e("op", .deleted, "coffee", 6, base: stamp(1, "mac"))]),
          file("phone", 1, [e("op", .updated, "b", 11, base: stamp(6, "phone"))]),
          file("mac", 2, [e("op", .deleted, "coffee", 9, base: stamp(4, "mac"))]),
        ], orders: every(5), devices: ["mac", "phone"], operations: ["op"])
      add(
        "operation with parts",
        [
          file(
            "mac", 0,
            [
              e("op", .created, "shop", 1),
              e(
                "p1", .created, "", 1, table: "transaction_parts",
                extra: ["transaction_id": .string("op"), "amount_e4": .int(2_000_000)]),
              e(
                "p2", .created, "", 1, table: "transaction_parts",
                extra: ["transaction_id": .string("op"), "amount_e4": .int(1_000_000)]),
            ]),
          file("mac", 1, [e("op", .deleted, "shop", 4, base: stamp(1, "mac"))]),
          file(
            "phone", 0,
            [
              e("op", .updated, "shop!", 7, base: stamp(1, "mac")),
              e(
                "p2", .updated, "", 7, base: stamp(1, "mac"), table: "transaction_parts",
                extra: ["transaction_id": .string("op"), "amount_e4": .int(1_500_000)]),
              e(
                "p3", .created, "", 7, table: "transaction_parts",
                extra: ["transaction_id": .string("op"), "amount_e4": .int(10)]),
            ]),
          file(
            "phone", 1,
            [
              e(
                "p1", .deleted, "", 8, base: stamp(1, "mac"), table: "transaction_parts",
                extra: ["transaction_id": .string("op")])
            ]),
        ], orders: every(4), devices: ["mac", "phone"], operations: ["op", "p1"])
      add(
        "computed rows",
        [
          file(
            "mac", 0,
            [
              e(
                "diff", .created, "d", 1,
                extra: ["external_id": .string("reconcile:r1:b1"), "amount_e4": .int(-50_000)])
            ]),
          file(
            "mac", 1,
            [
              e(
                "diff", .updated, "d", 5, base: stamp(1, "mac"),
                extra: ["external_id": .string("reconcile:r1:b1"), "amount_e4": .int(-80_000)])
            ]),
          file(
            "phone", 0,
            [
              e(
                "diff", .updated, "d", 7, base: stamp(1, "mac"),
                extra: ["external_id": .string("reconcile:r1:b1"), "amount_e4": .int(-80_000)])
            ]),
          file(
            "phone", 1,
            [
              e(
                "t", .created, "t", 2, table: "transfers",
                extra: ["external_id": .string("transfer:x")])
            ]),
          file(
            "pad", 0,
            [
              e(
                "t", .updated, "t2", 3, base: stamp(2, "phone"), table: "transfers",
                extra: ["external_id": .string("transfer\u{0301}:x")])
            ]),
        ], orders: every(5), devices: ["mac", "phone", "pad"], operations: ["diff"])
      add(
        "equal stamps and same second",
        [
          file("dev-a", 0, [e("u1", .created, "from a", 7), e("u1", .updated, "again a", 7)]),
          file("dev-b", 0, [e("u1", .created, "from b", 7)]),
          file("dev-a", 1, [e("u1", .updated, "third a", 7, base: stamp(7, "dev-b"))]),
        ], orders: every(3), devices: ["dev-a", "dev-b"], operations: ["u1"])
      add(
        "chains of choices",
        [
          file("a", 0, [e("r", .created, "0", 1)]),
          file("b", 0, [e("r", .updated, "b", 3, base: stamp(1, "a"))]),
          file("c", 0, [e("r", .updated, "c", 4, base: stamp(1, "a"))]),
          file(
            "a", 1,
            [
              e(
                "r", .updated, "a", 2, base: stamp(1, "a"),
                resolves: [stamp(3, "b"), stamp(4, "c")])
            ]),
          file("d", 0, [e("r", .updated, "d", 5, base: stamp(4, "c"))]),
          file("b", 1, [e("r", .deleted, "b2", 6, base: stamp(3, "b"), resolves: [stamp(5, "d")])]),
        ], orders: every(6), devices: ["a", "b", "c", "d", "e"], operations: ["r"])
      // Two Unicode forms of one text: one row, one field, no difference — Swift compares strings
      // by canonical equivalence. The spelling kept is the one that came first, so these keep
      // one order.
      add(
        "unicode forms",
        [
          file(
            "mac", 0,
            [e("caf\u{00E9}", .created, "caf\u{00E9}", 1, extra: ["n\u{00E9}": .string("x")])]),
          file(
            "phone", 0,
            [
              e(
                "cafe\u{0301}", .updated, "cafe\u{0301}", 2, base: stamp(1, "mac"),
                extra: ["ne\u{0301}": .string("y")])
            ]),
          file("pad", 0, [e("cafe\u{0301}", .updated, "caf\u{00E9}!", 3, base: stamp(1, "mac"))]),
          file(
            "mac", 1,
            [
              e(
                "caf\u{00E9}", .updated, "x", 4,
                base: VersionStamp(updatedAt: at(1), deviceId: "mac"))
            ]),
        ], orders: [[0, 1, 2, 3], [1, 2, 0, 3]], devices: ["mac", "phone", "pad"],
        operations: ["caf\u{00E9}", "cafe\u{0301}"], orderFree: false)
      // Refusals inside a sequence: a name that lies, the same name with other bytes.
      do {
        let good = file("mac", 0, [e("u1", .created, "x", 1)])
        let changed = file("mac", 0, [e("u1", .created, "y", 1)])
        var state = SyncState()
        var steps: [String] = []
        for (f, name) in [
          (good, good.name), (good, "journal-phone-0000000000.json"),
          (good, "journal-mac-0000000001.json"),
          (good, "not-a-journal.json"), (changed, good.name), (good, good.name),
        ] {
          do {
            steps.append(
              try state.ingest(f, name: name, bytes: encode(f)).sorted().map(keyText).joined(
                separator: ","))
          } catch {
            steps.append("error:" + errorText(error))
          }
        }
        cases.append([
          "input": [
            "label": "refusals", "file": text(encode(good)), "changed": text(encode(changed)),
            "names": [
              good.name, "journal-phone-0000000000.json", "journal-mac-0000000001.json",
              "not-a-journal.json", good.name, good.name,
            ],
            "which": [0, 0, 0, 0, 1, 0],
          ],
          "expected": [
            "steps": steps, "projection": projection(state, devices: ["mac"], operations: ["u1"]),
          ],
        ])
      }
      // Random sets: three to four devices, rows edited, deleted, settled and brought back, in
      // shuffled orders.
      for seed: UInt64 in [1, 2, 3, 4, 5, 6] {
        var rng = SplitMix(state: seed)
        let devices = ["dev-a", "dev-b", "dev-c", "dev-d"].prefix(3 + rng.below(2)).map { $0 }
        var made: [VersionStamp] = []
        var files: [JournalFile] = []
        for device in devices {
          for sequence in 0..<(2 + rng.below(4)) {
            var entries: [SyncEntry] = []
            for _ in 0..<(1 + rng.below(5)) {
              let op: SyncOp = [.created, .updated, .updated, .deleted][rng.below(4)]
              let time = rng.below(600)
              var entry = SyncEntry(
                table: rng.below(4) == 0 ? "transaction_parts" : "transactions",
                uuid: "u\(rng.below(6))", op: op, fields: fields(&rng, deleted: op == .deleted),
                updatedAt: at(time))
              if !made.isEmpty, rng.below(3) != 0 { entry.base = made[rng.below(made.count)] }
              if !made.isEmpty, rng.below(6) == 0 {
                entry.resolves = (0..<(1 + rng.below(2))).map { _ in made[rng.below(made.count)] }
              }
              if entry.table == "transaction_parts" {
                entry.fields["transaction_id"] = .string("u\(rng.below(6))")
              }
              entries.append(entry)
              made.append(VersionStamp(updatedAt: at(time), deviceId: device))
            }
            files.append(file(device, sequence, entries, name: rng.below(5) == 0 ? "" : nil))
          }
        }
        var orders = [Array(files.indices)]
        for _ in 0..<12 { orders.append(rng.shuffled(Array(files.indices))) }
        add(
          "random \(seed)", files, orders: orders, devices: devices + ["dev-me"],
          operations: ["u0", "u1", "u2"])
      }
      try VectorFile.check("CoreSync/merge", cases: cases)
    }

    /// The stored exchange memory: a text with the rows in any order reads back to the same
    /// state, and the canonical text — rows in key order — is what the Rust core writes; Swift
    /// reads that too.
    @Test func state() throws {
      var cases: [[String: Any]] = []
      let encoder = JSONEncoder()
      encoder.outputFormatting = [.sortedKeys]
      // Rows in key order, or shuffled by a seed the way a hash table orders them.
      func canonical(_ state: SyncState, shuffledBy seed: UInt64? = nil) -> String {
        func text<T: Encodable>(_ value: T) -> String {
          String(decoding: try! encoder.encode(value), as: UTF8.self)
        }
        var keys = state.versions.keys.sorted()
        if let seed {
          var rng = SplitMix(state: seed)
          keys = rng.shuffled(keys)
        }
        var pairs: [String] = []
        for key in keys {
          pairs.append(text(key))
          pairs.append(text(state.versions[key]!))
        }
        var parts: [String] = []
        if let devices = state.devices { parts.append("\"devices\":" + text(devices)) }
        parts.append("\"files\":" + text(state.files))
        parts.append("\"versions\":[" + pairs.joined(separator: ",") + "]")
        return "{" + parts.joined(separator: ",") + "}"
      }
      func add(_ label: String, _ state: SyncState) {
        // Swift's own text orders the rows by its hash table, which changes with every process:
        // it is checked here, and a seeded order of the same rows stands for it in the file.
        let own = try! encoder.encode(state)
        #expect(try! JSONDecoder().decode(SyncState.self, from: own) == state, "\(label)")
        let stored = canonical(state, shuffledBy: 99)
        let canon = canonical(state)
        #expect(
          try! JSONDecoder().decode(SyncState.self, from: Data(stored.utf8)) == state, "\(label)")
        #expect(
          try! JSONDecoder().decode(SyncState.self, from: Data(canon.utf8)) == state, "\(label)")
        cases.append([
          "input": ["label": label, "stored": stored],
          "expected": [
            "canonical": canon,
            "projection": projection(state, devices: ["dev-a", "dev-b"], operations: []),
          ],
        ])
      }
      add("empty", SyncState())
      for seed: UInt64 in [11, 12, 13] {
        var rng = SplitMix(state: seed)
        var state = SyncState()
        for sequence in 0..<(2 + rng.below(3)) {
          for device in ["dev-a", "dev-b"] {
            var entries: [SyncEntry] = []
            for _ in 0..<(1 + rng.below(3)) {
              let op: SyncOp = [.created, .updated, .deleted][rng.below(3)]
              var entry = SyncEntry(
                table: "transactions", uuid: ["u1", "u2", "u/3", "é"][rng.below(4)], op: op,
                fields: fields(&rng, deleted: op == .deleted), updatedAt: at(rng.below(300)))
              if rng.below(2) == 0 {
                entry.base = VersionStamp(updatedAt: at(rng.below(300)), deviceId: "dev-a")
              }
              if rng.below(4) == 0 {
                entry.resolves = [VersionStamp(updatedAt: at(1), deviceId: "dev-b")]
              }
              entries.append(entry)
            }
            let file = JournalFile(
              deviceId: device, deviceName: rng.below(3) == 0 ? "" : "Name/\(device)",
              sequence: sequence,
              entries: entries)
            try state.ingest(file, name: file.name, bytes: encode(file))
          }
        }
        add("random \(seed)", state)
      }
      // Hand-written bodies: older shapes, odd numbers, repeats and damage.
      let base =
        #"{"files":{"journal-a-0000000000.json":{"byteCount":10,"checksum":%@}},"versions":[{"table":"t","uuid":"u"},[{"stamp":{"updatedAt":"2026-11-03T00:00:01Z","deviceId":"a"},"op":"created","fields":{"x":1},"sequence":0,"index":0}]]%@}"#
      let bodies: [(String, String)] = [
        ("old", #"{"files":{},"versions":[]}"#),
        ("devices null", #"{"files":{},"versions":[],"devices":null}"#),
        ("no versions", #"{"files":{}}"#), ("no files", #"{"versions":[]}"#),
        ("checksum max", String(format: base, "18446744073709551615", "")),
        ("checksum over", String(format: base, "18446744073709551616", "")),
        ("checksum negative", String(format: base, "-1", "")),
        ("checksum exponent", String(format: base, "1e3", "")),
        ("checksum fraction", String(format: base, "1.5", "")),
        (
          "devices",
          String(
            format: base, "5",
            #","devices":{"a":{"name":"Mac","sequence":3},"b":{"name":"","sequence":-1}}"#)
        ),
        ("odd versions", #"{"files":{},"versions":[{"table":"t","uuid":"u"}]}"#),
        (
          "repeated key",
          #"{"files":{},"versions":[{"table":"t","uuid":"u"},[],{"table":"t","uuid":"u"},[{"stamp":{"updatedAt":"2026-11-03T00:00:01Z","deviceId":"a"},"op":"created","fields":{},"sequence":0,"index":0}]]}"#
        ),
        (
          "repeated key forms",
          #"{"files":{},"versions":[{"table":"t","uuid":"é"},[{"stamp":{"updatedAt":"2026-11-03T00:00:01Z","deviceId":"a"},"op":"created","fields":{},"sequence":0,"index":0}],{"table":"t","uuid":"é"},[]]}"#
        ),
        (
          "missing index",
          #"{"files":{},"versions":[{"table":"t","uuid":"u"},[{"stamp":{"updatedAt":"2026-11-03T00:00:01Z","deviceId":"a"},"op":"created","fields":{},"sequence":0}]]}"#
        ),
        (
          "bad op",
          #"{"files":{},"versions":[{"table":"t","uuid":"u"},[{"stamp":{"updatedAt":"2026-11-03T00:00:01Z","deviceId":"a"},"op":"x","fields":{},"sequence":0,"index":0}]]}"#
        ),
        ("slash escaped", #"{"files":{"a\/b":{"byteCount":1,"checksum":2}},"versions":[]}"#),
        ("not json", "nope"),
      ]
      for (label, body) in bodies {
        var expected: [String: Any]
        if let state = try? JSONDecoder().decode(SyncState.self, from: Data(body.utf8)) {
          expected = [
            "canonical": canonical(state),
            "projection": projection(state, devices: ["a", "b"], operations: []),
          ]
        } else {
          expected = ["error": "refused"]
        }
        cases.append(["input": ["label": label, "stored": body], "expected": expected])
      }
      try VectorFile.check("CoreSync/state", cases: cases)
    }

    /// What the next line of the journal says, and the history of an operation over journal lines
    /// of synthetic rows.
    @Test func history() throws {
      var cases: [[String: Any]] = []
      func record(
        _ seq: Int64, _ table: String, _ uuid: String, _ op: SyncOp, _ time: Int, _ device: String,
        _ fields: [String: SyncValue]
      ) -> ChangeRecord {
        ChangeRecord(
          seq: seq, key: RecordKey(table: table, uuid: uuid), op: op, at: at(time),
          deviceId: device,
          deviceName: device == "mac" ? "MacBook" : "iPhone «Ж»", fields: fields)
      }
      let shapes: [[String: SyncValue]?] = [
        nil, [:], ["a": .int(1)], ["a": .int(2)], ["a": .int(1), "deleted_at": .string("x")],
        ["a": .int(1), "deleted_at": .null], ["a": .int(1), "deleted_at": .int(0)],
        ["a": .string("caf\u{00E9}")], ["a": .string("cafe\u{0301}")],
      ]
      let ops: [SyncOp] = [.created, .updated, .deleted]
      for current in shapes {
        for lastFields in shapes {
          for lastOp in ops {
            let last = lastFields.map { record(1, "transactions", "x", lastOp, 1, "mac", $0) }
            if lastFields == nil && lastOp != .created { continue }
            cases.append([
              "input": [
                "kind": "op", "current": current.map { fieldsText($0) as Any } ?? NSNull(),
                "last_fields": lastFields.map { fieldsText($0) as Any } ?? NSNull(),
                "last_op": lastOp.rawValue,
              ],
              "expected": ChangeHistory.op(current: current, last: last)?.rawValue ?? "none",
            ])
          }
        }
      }
      for seed: UInt64 in [21, 22, 23, 24, 25] {
        var rng = SplitMix(state: seed)
        var records: [ChangeRecord] = []
        for seq in 1...(10 + rng.below(25)) {
          let isPart = rng.below(2) == 0
          let op: SyncOp = [.created, .updated, .deleted][rng.below(3)]
          var f = fields(&rng, deleted: op == .deleted && rng.below(2) == 0)
          if isPart { f["transaction_id"] = .string(["op", "other"][rng.below(2)]) }
          f["updated_at"] = .string("t\(seq)")
          if rng.below(4) == 0 { f = [:] }
          records.append(
            record(
              Int64(rng.below(5) == 0 ? 7 : seq),
              isPart ? "transaction_parts" : (rng.below(6) == 0 ? "categories" : "transactions"),
              isPart ? "p\(rng.below(4))" : ["op", "other"][rng.below(3) == 0 ? 1 : 0], op,
              rng.below(5) * 30,
              ["mac", "phone"][rng.below(2)], f))
        }
        cases.append([
          "input": ["kind": "events", "records": records.map(line), "operation": "op"],
          "expected": ChangeHistory.events(forOperation: "op", records: records).map(event),
        ])
      }
      try VectorFile.check("CoreSync/history", cases: cases)
    }

    /// A whole run over a folder: files planted as they are, the report, the rows applied, and a
    /// second run; then the writer's numbering.
    @Test func run() throws {
      var cases: [[String: Any]] = []
      func file(_ d: String, _ s: Int, _ entries: [(String, SyncOp, Int, VersionStamp?)]) -> Data {
        encode(
          JournalFile(
            deviceId: d, deviceName: d, sequence: s,
            entries: entries.map {
              SyncEntry(
                table: "transactions", uuid: $0.0, op: $0.1, fields: ["description": .string($0.0)],
                updatedAt: at($0.2), base: $0.3)
            }))
      }
      let a0 = file("dev-a", 0, [("u1", .created, 1, nil), ("u2", .created, 2, nil)])
      let me0 = file(
        "dev-me", 0, [("u2", .updated, 9, VersionStamp(updatedAt: at(2), deviceId: "dev-a"))])
      let b0 = file(
        "dev-b", 0, [("u1", .updated, 5, VersionStamp(updatedAt: at(1), deviceId: "dev-a"))])
      let planted: [(String, Data)] = [
        ("journal-dev-a-0000000000.json", a0), ("journal-dev-me-0000000000.json", me0),
        ("journal-dev-b-0000000000.json", b0),
        ("journal-dev-b-0000000001.json", b0.prefix(b0.count / 2)),
        ("journal-dev-new-0000000000.json", Data(#"{"formatVersion":2}"#.utf8)),
        ("journal-dev-c-0000000000.json", a0),
        (".writing-journal-dev-c-0000000001.json", Data("{".utf8)),
        ("notes.txt", Data("hello".utf8)),
      ]
      for count in [1, 3, planted.count] {
        for own in ["dev-me", "dev-a"] {
          let folder = InMemoryFolder()
          for (name, data) in planted.prefix(count) { folder.plant(name: name, data: data) }
          let applier = InMemoryApplier()
          let store = InMemoryStateStore()
          var reports: [[String: Any]] = []
          for _ in 0..<2 {
            let report = try SyncRun(ownDeviceId: own).run(
              folder: folder, applier: applier, store: store)
            reports.append([
              "pairs": report.logPairs.map { [$0.0, $0.1] as [Any] },
              "refused": report.filesRefused.keys.sorted().map {
                [$0, errorText(report.filesRefused[$0]!)]
              },
            ])
          }
          cases.append([
            "input": [
              "kind": "run", "own": own,
              "files": planted.prefix(count).map { [$0.0, $0.1.base64EncodedString()] },
            ],
            "expected": [
              "reports": reports,
              "applied": applier.records.keys.sorted().map {
                keyText($0) + "=" + stampText(applier.records[$0]!.winner.stamp)
              },
              "remembered": try store.load().appliedFileNames.sorted(),
            ],
          ])
        }
      }
      // The writer numbers after the device's last file and ignores temporary files and others.
      let folder = InMemoryFolder()
      folder.plant(name: "journal-mac-0000000004.json", data: Data("{}".utf8))
      folder.plant(name: "journal-mac-x-0000000009.json", data: Data("{}".utf8))
      folder.plant(name: ".writing-journal-mac-0000000007.json", data: Data("{".utf8))
      let writer = JournalWriter(deviceId: "mac", deviceName: "Mac/Book")
      var written: [Any] = []
      for time in [1, 2] {
        let name = try writer.write(
          [
            SyncEntry(
              table: "transactions", uuid: "u", op: .created, fields: [:], updatedAt: at(time))
          ],
          to: folder)
        written.append(
          name.map { [$0, try! folder.read(name: $0).base64EncodedString()] as Any } ?? NSNull())
      }
      cases.append([
        "input": ["kind": "writer"],
        "expected": ["written": written, "names": try folder.listNames()],
      ])
      try VectorFile.check("CoreSync/run", cases: cases)
    }

    /// The sealed form with the stand-in cipher of the tests and a fixed nonce: the bytes, and what
    /// opening a changed, cut or plain file gives.
    @Test func sealed() throws {
      var cases: [[String: Any]] = []
      let key = Data((0..<32).map { UInt8($0) })
      let journal = JournalFile(
        deviceId: "mac", deviceName: "Mac", sequence: 3,
        entries: [
          SyncEntry(
            table: "transactions", uuid: "u1", op: .created,
            fields: ["description": .string("coffee"), "amount_e4": .int(2_500_000)],
            updatedAt: SyncInstant("2026-11-01T10:00:00Z")!)
        ])
      for nonce: UInt8 in [0, 7, 255] {
        let codec = SealedPayloadCodec(
          cipher: VectorFakeCipher(), key: key, makeNonce: { [UInt8](repeating: nonce, count: 12) })
        let sealed = try JournalCoder.encode(journal, codec: codec)
        cases.append([
          "input": ["kind": "seal", "nonce": Int(nonce)],
          "expected": sealed.base64EncodedString(),
        ])
        var trials: [(String, Data, Bool)] = [
          ("whole", sealed, true), ("plain", encode(journal), true),
          ("plain refused", encode(journal), false),
          ("garbage", Data("garbage".utf8), true), ("magic only", Data("OMMSEAL1".utf8), true),
        ]
        for index in [0, 8, 20, sealed.count - 1] {
          var changed = sealed
          changed[index] ^= 0x01
          trials.append(("byte \(index)", changed, true))
        }
        for length in [0, 7, 8, 19, 20, 35, 36] {
          trials.append(("cut \(length)", sealed.prefix(length), true))
        }
        for (label, data, acceptsPlain) in trials {
          let reader = SealedPayloadCodec(
            cipher: VectorFakeCipher(), key: key, acceptsPlain: acceptsPlain)
          var expected: String
          do {
            expected = text(encode(try JournalCoder.decode(data, codec: reader)))
          } catch {
            expected = "error:" + errorText(error)
          }
          cases.append([
            "input": [
              "kind": "open", "label": label, "bytes": data.base64EncodedString(),
              "accepts_plain": acceptsPlain,
            ],
            "expected": expected,
          ])
        }
      }
      try VectorFile.check("CoreSync/sealed", cases: cases)
    }

    /// The second envelope (`OMMSEAL2`, the file's name in the tag) beside the first, which
    /// `sealed` keeps unchanged: the bytes, and what opening them under their own name, under
    /// another, without a name, changed or cut gives; a first-envelope file under any name.
    @Test func sealedNamed() throws {
      var cases: [[String: Any]] = []
      let key = Data((0..<32).map { UInt8($0) })
      let journal = JournalFile(
        deviceId: "mac", deviceName: "Mac", sequence: 3,
        entries: [
          SyncEntry(
            table: "transactions", uuid: "u1", op: .created,
            fields: ["description": .string("coffee"), "amount_e4": .int(2_500_000)],
            updatedAt: SyncInstant("2026-11-01T10:00:00Z")!)
        ], opensEnvelope: 2)
      let own = journal.name
      let names: [(String, String?)] = [
        ("own name", own), ("other sequence", "journal-mac-0000000004.json"),
        ("other device", "journal-phone-0000000003.json"), ("empty name", ""),
        ("no name", nil),
      ]
      func opened(_ data: Data, _ name: String?) -> String {
        let reader = SealedPayloadCodec(cipher: VectorFakeCipher(), key: key, acceptsPlain: true)
        do {
          return text(encode(try JournalCoder.decode(data, codec: reader, name: name)))
        } catch {
          return "error:" + errorText(error)
        }
      }
      for nonce: UInt8 in [0, 7, 255] {
        let codec = SealedPayloadCodec(
          cipher: VectorFakeCipher(), key: key, makeNonce: { [UInt8](repeating: nonce, count: 12) })
        let named = try JournalCoder.encode(journal, codec: codec, bindingName: true)
        let first = try JournalCoder.encode(journal, codec: codec)
        cases.append([
          "input": ["kind": "seal", "nonce": Int(nonce), "name": own],
          "expected": named.base64EncodedString(),
        ])
        var trials: [(String, Data)] = [("named", named), ("first envelope", first)]
        for index in [0, 7, 8, 20, named.count - 1] {
          var changed = named
          changed[index] ^= 0x01
          trials.append(("named byte \(index)", changed))
        }
        for length in [8, 19, 20, 35, 36] {
          trials.append(("named cut \(length)", named.prefix(length)))
        }
        for (label, data) in trials {
          for (nameLabel, name) in names {
            cases.append([
              "input": [
                "kind": "open", "label": label + " · " + nameLabel,
                "bytes": data.base64EncodedString(), "name": name.map { $0 as Any } ?? NSNull(),
              ],
              "expected": opened(data, name),
            ])
          }
        }
      }
      try VectorFile.check("CoreSync/sealed-named", cases: cases)
    }
  }

  /// The stand-in cipher of the sealed-codec tests: a keystream from FNV-1a over key, nonce and
  /// counter, a 16-byte tag over key, nonce and ciphertext.
  private struct VectorFakeCipher: ArchiveCipher {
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
        var word = mix(
          Array(key) + Array(nonce) + withUnsafeBytes(of: counter.littleEndian) { Array($0) })
        for _ in 0..<8 {
          out.append(UInt8(truncatingIfNeeded: word))
          word >>= 8
        }
        counter += 1
      }
      return Array(out.prefix(count))
    }

    /// Associated data goes after the nonce and after the key: without any, the tag of before.
    private func tag(key: Data, nonce: Data, aad: Data, cipher: [UInt8]) -> [UInt8] {
      let a = mix(Array(key) + Array(nonce) + Array(aad) + cipher)
      let b = mix(cipher + Array(nonce) + Array(key) + Array(aad))
      return withUnsafeBytes(of: a.littleEndian) { Array($0) }
        + withUnsafeBytes(of: b.littleEndian) { Array($0) }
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

#endif
