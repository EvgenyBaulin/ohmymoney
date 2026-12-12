import AppCore
import CoreKit
import Foundation
import GRDB
import Testing

@testable import AppDatabase

@Suite("Device journal delivery, interrupted apply, recovery and undo")
struct SyncDeviceExchangeTests {
  private struct Book {
    let opening = Date(timeIntervalSince1970: 1_789_000_000)
    let card = PaymentMethod(
      id: UUID(uuidString: "10000000-0000-4000-8000-000000000001")!,
      name: "Synthetic card", kind: .card, currency: .rub, isDefault: true)
    let cash = PaymentMethod(
      id: UUID(uuidString: "10000000-0000-4000-8000-000000000002")!,
      name: "Synthetic cash", kind: .cash, currency: .rub)
    let purchaseId = UUID(uuidString: "20000000-0000-4000-8000-000000000001")!
    let incomeId = UUID(uuidString: "20000000-0000-4000-8000-000000000002")!

    var now: Date { opening.addingTimeInterval(86_400) }
    var cardKey: BalanceKey { BalanceKey(accountId: card.id, currency: .rub) }
    var cashKey: BalanceKey { BalanceKey(accountId: cash.id, currency: .rub) }

    func install(on device: TestDevice) throws {
      try AccountRepository(writer: device.stack.writer).finishSetup(
        AccountSetupPlan(
          accounts: [card, cash], mainAccountId: card.id,
          openingBalances: [
            cardKey: AmountE4(raw: 10_000_000), cashKey: AmountE4(raw: 1_000_000),
          ], at: opening), calendar: .utc)
    }

    @discardableResult
    func operation(
      _ id: UUID, kind: TransactionKind = .expense, amount: AmountE4,
      on device: TestDevice
    ) throws -> TransactionEntry {
      var draft = TransactionDraft(
        kind: kind, occurredAt: opening.addingTimeInterval(3_600), amount: amount,
        note: "Synthetic operation", paymentMethodId: card.id)
      draft.normalizeSinglePart()
      return try TransactionRepository(writer: device.stack.writer).save(
        draft.materialize(id: id, now: opening, timeZone: TimeZone(secondsFromGMT: 0)!))
    }

    func edit(_ id: UUID, note: String, amount: AmountE4, on device: TestDevice) throws {
      _ = try TransactionRepository(writer: device.stack.writer).modify(
        ids: [id], at: opening.addingTimeInterval(7_200)
      ) { entry in
        var changed = entry
        changed.transaction.note = note
        changed.transaction.amountE4 = amount
        changed.transaction.amountRubE4 = amount
        changed.parts[0].amountE4 = amount
        changed.parts[0].amountRubE4 = amount
        return changed
      }
    }

    func transfer(on device: TestDevice) throws {
      let transfer = Transfer(
        occurredAt: opening.addingTimeInterval(10_800), fromAccountId: card.id,
        fromCurrency: .rub, fromAmountE4: AmountE4(raw: 300_001), toAccountId: cash.id,
        toCurrency: .rub, toAmountE4: AmountE4(raw: 300_001),
        createdAt: opening, updatedAt: opening)
      _ = try PlanningRepository(writer: device.stack.writer).apply(
        PlanningChange(upsert: PlanningRows(transfers: [transfer]), at: opening))
    }

    func balances(on device: TestDevice) async throws -> AccountBalances {
      let dataset = try await DatasetRepository(writer: device.stack.writer).load(version: 0)
      return AccountsSnapshot.build(
        dataset: dataset, now: now, calendar: .utc, rubPerUnit: [:],
        localeIdentifier: "en_US"
      ).balances
    }
  }

  private func device(_ id: String) throws -> TestDevice {
    try TestDevice(id, journalCodec: EnvelopeFixtureCodec(), snapshotCodec: EnvelopeFixtureCodec())
  }

  private func reopened(_ device: TestDevice) throws -> SyncExchange {
    try SyncExchange(
      writer: device.stack.writer, deviceId: device.id, deviceName: "Device \(device.id)",
      journalCodec: EnvelopeFixtureCodec(), snapshotCodec: EnvelopeFixtureCodec())
  }

  private func folder(_ transport: FileTransportFixture) -> TransportExchangeFolder {
    TransportExchangeFolder(transport: transport)
  }

  private func publish(
    _ device: TestDevice, to transport: FileTransportFixture, at moment: String
  ) throws {
    try device.stamp(moment)
    _ = try device.exchange.exchange(with: folder(transport))
  }

  private func deliver(
    _ names: [String], from source: FileTransportFixture, to target: FileTransportFixture
  ) throws {
    for name in names {
      try target.writeFile(named: name, data: source.readFile(named: name), replacing: false)
    }
  }

  private func settle(_ devices: [TestDevice], through transport: FileTransportFixture) throws {
    for _ in 0..<4 {
      for device in devices { _ = try device.exchange.exchange(with: folder(transport)) }
    }
    for device in devices {
      let outcome = try device.exchange.exchange(with: folder(transport))
      #expect(outcome.entriesWritten == 0 && outcome.recordsApplied == 0)
      #expect(outcome.deferred == 0 && outcome.conflictsOpen == 0)
    }
  }

  private func assertReplayChangesNothing(
    _ device: TestDevice, through transport: FileTransportFixture
  ) throws {
    let stateBefore = try DatabaseSyncStateStore(writer: device.stack.writer).load()
    // SyncState contains dictionaries whose encoded order is not part of the stored meaning.
    let before = try device.stack.writer.read {
      try TestSupport.contents($0).filter { $0.key != "sync_state" }
    }
    let files = try transport.files()
    let outcome = try reopened(device).exchange(with: folder(transport))
    let after = try device.stack.writer.read {
      try TestSupport.contents($0).filter { $0.key != "sync_state" }
    }
    #expect(try DatabaseSyncStateStore(writer: device.stack.writer).load() == stateBefore)
    #expect(outcome.filesApplied == 0 && outcome.recordsApplied == 0)
    #expect(outcome.entriesWritten == 0 && outcome.deferred == 0 && outcome.conflictsOpen == 0)
    #expect(after == before, "Replay must preserve history, heads, outbox and books")
    #expect(try transport.files() == files)
  }

  @Test(arguments: [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]])
  func everyDeliveryOrderKeepsAccountsOperationsAndExactBalances(order: [Int]) async throws {
    let book = Book()
    let mac = try device("mac")
    let phone = try device("phone")
    let tablet = try device("tablet")
    let uploaded = FileTransportFixture()
    try book.install(on: mac)
    try publish(mac, to: uploaded, at: "2026-09-11T10:00:00Z")
    let bootstrap = try uploaded.files().map(\.name)
    try book.operation(book.purchaseId, amount: AmountE4(raw: 1_000_000), on: mac)
    try publish(mac, to: uploaded, at: "2026-09-11T10:01:00Z")
    try book.edit(book.purchaseId, note: "Repriced", amount: AmountE4(raw: 1_234_567), on: mac)
    try book.operation(book.incomeId, kind: .income, amount: AmountE4(raw: 2_000_003), on: mac)
    try publish(mac, to: uploaded, at: "2026-09-11T10:02:00Z")
    try book.transfer(on: mac)
    try mac.sql(
      "UPDATE payment_methods SET name = 'Renamed card' WHERE id = ?", [book.card.id.uuidString])
    try publish(mac, to: uploaded, at: "2026-09-11T10:03:00Z")
    let changes = try uploaded.files().map(\.name).filter { !bootstrap.contains($0) }.sorted()
    try #require(changes.count == 3)
    let expectedBooks = try mac.books()
    let expectedBalances = try await book.balances(on: mac)
    #expect(expectedBalances[book.cardKey]?.amountE4 == AmountE4(raw: 10_465_435))
    #expect(expectedBalances[book.cashKey]?.amountE4 == AmountE4(raw: 1_300_001))

    // Separate delivery batches prevent the exchange's sorted listing from hiding reordering.
    for (receiver, indices) in [(phone, order), (tablet, Array(order.reversed()))] {
      let visible = FileTransportFixture()
      let batches = indices.map { [changes[$0]] }
      let deliveries = receiver.id == "phone" ? [bootstrap] + batches : batches + [bootstrap]
      for batch in deliveries {
        try deliver(batch, from: uploaded, to: visible)
        let before = try receiver.books()
        let stateBefore = try DatabaseSyncStateStore(writer: receiver.stack.writer).load()
        do {
          let outcome = try reopened(receiver).exchange(with: folder(visible))
          #expect(outcome.deferred == 0 && outcome.conflictsOpen == 0)
        } catch SyncFailure.database {
          // Missing accounts must leave the batch retryable until their creation file arrives.
          try #require(receiver.id == "tablet" && batch != bootstrap)
          #expect(try receiver.books() == before)
          #expect(try DatabaseSyncStateStore(writer: receiver.stack.writer).load() == stateBefore)
        }
      }
      #expect(try receiver.books() == expectedBooks)
      let balances = try await book.balances(on: receiver)
      #expect(balances == expectedBalances)
      #expect(try receiver.count("transactions") == 2)
      #expect(try receiver.count("transaction_parts") == 2)
      #expect(try receiver.count("transfers") == 1)
      #expect(try receiver.outboxCount() == 0)
      try assertReplayChangesNothing(receiver, through: visible)
    }
  }

  @Test(arguments: [false, true])
  func interruptedApplyRetriesAfterRestartWithoutLosingOrDuplicatingRows(
    afterRowsCommit: Bool
  ) async throws {
    let book = Book()
    let mac = try device("mac")
    let phone = try device("phone")
    let transport = FileTransportFixture()
    try book.install(on: mac)
    try publish(mac, to: transport, at: "2026-09-11T10:00:00Z")
    _ = try phone.exchange.exchange(with: folder(transport))
    let before = try phone.books()
    let stateBefore = try DatabaseSyncStateStore(writer: phone.stack.writer).load()
    let historyBefore = try phone.count("sync_history")
    try book.operation(book.purchaseId, amount: AmountE4(raw: 1_234_567), on: mac)
    try book.operation(book.incomeId, kind: .income, amount: AmountE4(raw: 2_000_003), on: mac)
    try publish(mac, to: transport, at: "2026-09-11T10:01:00Z")

    let table = afterRowsCommit ? "sync_state" : "transactions"
    let condition = afterRowsCommit ? "" : "WHEN NEW.id = '\(book.incomeId.uuidString)'"
    // A non-constraint SQLite error aborts the batch instead of deferring a single row.
    try phone.sql(
      """
      CREATE TRIGGER synthetic_interruption BEFORE INSERT ON \(table) \(condition)
      BEGIN SELECT abs(-9223372036854775808); END
      """)
    #expect(throws: SyncFailure.database) {
      try phone.exchange.exchange(with: folder(transport))
    }
    #expect(try DatabaseSyncStateStore(writer: phone.stack.writer).load() == stateBefore)
    if afterRowsCommit {
      #expect(try phone.books() == mac.books(), "Rows committed before the state write failed")
      #expect(try phone.count("sync_history") == historyBefore + 4)
    } else {
      #expect(try phone.books() == before, "The entire interrupted apply must roll back")
      #expect(try phone.count("sync_history") == historyBefore)
      #expect(try phone.count("transactions") == 0 && phone.count("transaction_parts") == 0)
    }
    #expect(try phone.outboxCount() == 0)
    try phone.sql("DROP TRIGGER synthetic_interruption")

    let retried = try reopened(phone).exchange(with: folder(transport))
    #expect(retried.filesApplied == 1 && retried.entriesWritten == 0)
    #expect(retried.deferred == 0 && retried.conflictsOpen == 0)
    #expect(try phone.books() == mac.books())
    #expect(try phone.count("transactions") == 2 && phone.count("transaction_parts") == 2)
    #expect(try phone.count("sync_history") == historyBefore + 4)
    let balances = try await book.balances(on: phone)
    let expected = try await book.balances(on: mac)
    #expect(balances == expected)
    #expect(
      try DatabaseSyncStateStore(writer: phone.stack.writer).load().appliedFileNames
        == Set(transport.files().map(\.name)))
    try assertReplayChangesNothing(phone, through: transport)
  }

  @Test(arguments: [false, true], [false, true])
  func conflictChoiceSurvivesRestartAndArrivesBeforeTheVersionsItResolves(
    chooseOnPhone: Bool, takeTheirs: Bool
  ) async throws {
    let book = Book()
    let mac = try device("mac")
    let phone = try device("phone")
    let tablet = try device("tablet")
    let transport = FileTransportFixture()
    try book.install(on: mac)
    let original = try book.operation(book.purchaseId, amount: AmountE4(raw: 1_000_000), on: mac)
    try publish(mac, to: transport, at: "2026-09-11T10:00:00Z")
    _ = try phone.exchange.exchange(with: folder(transport))
    let bootstrap = try transport.files().map(\.name)
    try book.edit(book.purchaseId, note: "Mac version", amount: AmountE4(raw: 1_234_567), on: mac)
    try mac.stamp("2026-09-11T10:01:00Z")
    try book.edit(
      book.purchaseId, note: "Phone version", amount: AmountE4(raw: 2_345_678), on: phone)
    try phone.stamp("2026-09-11T10:02:00Z")
    _ = try mac.exchange.flush(to: folder(transport))
    _ = try phone.exchange.flush(to: folder(transport))
    let branches = try transport.files().map(\.name).filter { !bootstrap.contains($0) }
    let transactionKey = RecordKey(table: "transactions", uuid: book.purchaseId.uuidString)
    let partKey = RecordKey(table: "transaction_parts", uuid: original.parts[0].id.uuidString)
    for device in [mac, phone] {
      _ = try reopened(device).exchange(with: folder(transport))
      let conflicts = try device.exchange.conflicts()
      #expect(Set(conflicts.map(\.key)) == Set([transactionKey, partKey]))
      let operation = try #require(conflicts.first { $0.key == transactionKey })
      let part = try #require(conflicts.first { $0.key == partKey })
      let mine: Int64 = device.id == "mac" ? 1_234_567 : 2_345_678
      let theirs: Int64 = device.id == "mac" ? 2_345_678 : 1_234_567
      #expect(operation.mine.fields["amount_e4"] == .int(mine))
      #expect(operation.theirs.fields["amount_e4"] == .int(theirs))
      #expect(part.mine.fields["amount_e4"] == .int(mine))
      #expect(part.theirs.fields["amount_e4"] == .int(theirs))
      #expect(
        try device.note(book.purchaseId.uuidString)
          == (device.id == "mac" ? "Mac version" : "Phone version"))
      let balances = try await book.balances(on: device)
      #expect(balances[book.cardKey]?.amountE4 == AmountE4(raw: 10_000_000) - AmountE4(raw: mine))
    }

    let choosing = chooseOnPhone ? phone : mac
    for key in [transactionKey, partKey] {
      if takeTheirs {
        try choosing.exchange.takeTheirs(key)
      } else {
        try choosing.exchange.keepMine(key)
      }
    }
    let restarted = try reopened(choosing)
    #expect(try restarted.conflicts().isEmpty)
    #expect(try restarted.pendingCount() == 2)
    try choosing.stamp("2026-09-11T10:03:00Z")
    _ = try restarted.exchange(with: folder(transport))
    let answers = try transport.files().map(\.name)
      .filter { !bootstrap.contains($0) && !branches.contains($0) }
    #expect(answers.count == 1)

    let visible = FileTransportFixture()
    try deliver(bootstrap + answers, from: transport, to: visible)
    _ = try tablet.exchange.exchange(with: folder(visible))
    for name in branches.reversed() {
      try deliver([name], from: transport, to: visible)
      _ = try reopened(tablet).exchange(with: folder(visible))
    }
    try settle([mac, phone], through: transport)
    let phoneWins = chooseOnPhone != takeTheirs
    let chosen = phoneWins ? AmountE4(raw: 2_345_678) : AmountE4(raw: 1_234_567)
    let expectedBooks = try choosing.books()
    let expectedBalances = try await book.balances(on: choosing)
    for device in [mac, phone, tablet] {
      #expect(try device.books() == expectedBooks)
      #expect(
        try device.note(book.purchaseId.uuidString) == (phoneWins ? "Phone version" : "Mac version")
      )
      #expect(try device.exchange.conflicts().isEmpty)
      let entry = try #require(
        try TransactionRepository(writer: device.stack.writer).entry(id: book.purchaseId))
      #expect(entry.isBalanced && entry.transaction.amountE4 == chosen)
      let balances = try await book.balances(on: device)
      #expect(balances == expectedBalances)
      try assertReplayChangesNothing(device, through: device.id == "tablet" ? visible : transport)
    }
  }

  @Test(arguments: [false, true])
  func emptyDeviceRebuildsTheFullBookIncludingItsPreviousIncarnation(
    retainingDeviceID: Bool
  ) async throws {
    let book = Book()
    let mac = try device("mac")
    let phone = try device("phone")
    let transport = FileTransportFixture()
    try book.install(on: mac)
    try book.operation(book.purchaseId, amount: AmountE4(raw: 1_000_000), on: mac)
    try publish(mac, to: transport, at: "2026-09-11T10:00:00Z")
    _ = try phone.exchange.exchange(with: folder(transport))
    try book.edit(
      book.purchaseId, note: "Phone repricing", amount: AmountE4(raw: 1_234_567), on: phone)
    try book.operation(book.incomeId, kind: .income, amount: AmountE4(raw: 2_000_003), on: phone)
    try publish(phone, to: transport, at: "2026-09-11T10:01:00Z")
    try book.transfer(on: mac)
    try publish(mac, to: transport, at: "2026-09-11T10:02:00Z")
    try settle([mac, phone], through: transport)
    let files = try transport.files()
    let expected = try mac.books()
    let expectedBalances = try await book.balances(on: mac)

    // Reusing the installation ID must recover its earlier writes as well as foreign writes.
    let recovered = try device(retainingDeviceID ? "phone" : "tablet")
    #expect(try recovered.count("transactions") == 0)
    #expect(try recovered.exchange.databaseWasReplaced() == 0)
    let outcome = try recovered.exchange.exchange(with: folder(transport))
    #expect(outcome.filesApplied == files.count)
    #expect(outcome.entriesWritten == 0 && outcome.deferred == 0 && outcome.conflictsOpen == 0)
    #expect(
      try DatabaseSyncStateStore(writer: recovered.stack.writer).load().appliedFileNames
        == Set(files.map(\.name)))
    #expect(try recovered.books() == expected)
    #expect(try recovered.count("transactions") == 2 && recovered.count("transaction_parts") == 2)
    let balances = try await book.balances(on: recovered)
    #expect(balances == expectedBalances)
    #expect(try recovered.outboxCount() == 0)
    #expect(try transport.files() == files, "A joining device must not reseed received rows")
    try assertReplayChangesNothing(recovered, through: transport)
    #expect(try recovered.books() == expected, "A repeat must not leave the recovery incomplete")
  }

  @Test(arguments: [false, true])
  func anUnpublishedNewerLocalEditSurvivesItsOlderOwnJournal(retainingLocalHead: Bool) throws {
    let mac = try device("mac")
    let transport = FileTransportFixture()
    try mac.insertOperation("own-operation", note: "Published version")
    try publish(mac, to: transport, at: "2026-09-11T10:00:00Z")
    try mac.setNote("own-operation", "Unpublished newer version")
    try mac.stamp("2026-09-11T10:01:00Z")
    if !retainingLocalHead {
      // Snapshot recovery can leave local rows and pending edits without journal heads.
      try mac.sql(
        "DELETE FROM sync_heads WHERE table_name = 'transactions' AND row_key = 'own-operation'")
    }
    let before = try mac.stack.writer.read { try TestSupport.contents($0) }
    let files = try transport.files()
    let applier = DatabaseRecordApplier(writer: mac.stack.writer, ownDeviceId: mac.id)

    // Reading directly keeps the local edit unpublished while the older own version is offered.
    let report = try SyncRun(ownDeviceId: mac.id, codec: EnvelopeFixtureCodec()).run(
      folder: folder(transport), applier: applier, store: InMemoryStateStore())
    let tally = applier.takeTally()
    let after = try mac.stack.writer.read { try TestSupport.contents($0) }
    #expect(report.recordsChanged == 2)
    #expect(tally.applied == 0 && tally.conflicts == 0)
    #expect(tally.deferred == 1)
    #expect(try mac.note("own-operation") == "Unpublished newer version")
    #expect(try mac.outboxCount() == 1)
    #expect(
      after.filter { $0.key != "sync_deferred" } == before.filter { $0.key != "sync_deferred" })
    #expect(try transport.files() == files)
  }

  @Test func anIntactDatabaseDoesNotRewriteOwnRowsWhenReadingTheFolderAgain() throws {
    let mac = try device("mac")
    let transport = FileTransportFixture()
    try mac.insertOperation("own-operation", note: "Published version")
    try publish(mac, to: transport, at: "2026-09-11T10:00:00Z")
    let before = try mac.stack.writer.read { try TestSupport.contents($0) }
    let applier = DatabaseRecordApplier(writer: mac.stack.writer, ownDeviceId: mac.id)

    // Fresh read state forces own rows through the applier so the local heads guard is exercised.
    let report = try SyncRun(ownDeviceId: mac.id, codec: EnvelopeFixtureCodec()).run(
      folder: folder(transport), applier: applier, store: InMemoryStateStore())
    #expect(report.recordsChanged == 2)
    #expect(applier.takeTally() == ApplyTally())
    let after = try mac.stack.writer.read { try TestSupport.contents($0) }
    #expect(after == before, "Own replay must preserve rows, history, heads and outbox")
    try assertReplayChangesNothing(mac, through: transport)
  }

  @Test func anOlderLocalHeadIsAdvancedByANewerOwnJournalVersion() throws {
    let original = try device("mac")
    let restored = try device("mac")
    let transport = FileTransportFixture()
    try original.insertOperation("own-operation", note: "Original version")
    try publish(original, to: transport, at: "2026-09-11T10:00:00Z")
    _ = try restored.exchange.exchange(with: folder(transport))
    try original.setNote("own-operation", "Newer published version")
    try publish(original, to: transport, at: "2026-09-11T10:01:00Z")
    let files = try transport.files()

    let outcome = try restored.exchange.exchange(with: folder(transport))
    #expect(outcome.recordsApplied == 1 && outcome.entriesWritten == 0)
    #expect(outcome.deferred == 0 && outcome.conflictsOpen == 0)
    #expect(try restored.note("own-operation") == "Newer published version")
    #expect(try restored.books() == original.books())
    let restoredHead = try restored.stack.writer.read {
      try SyncBook.head($0, RecordKey(table: "transactions", uuid: "own-operation"))
    }
    #expect(
      restoredHead == VersionStamp(updatedAt: SyncInstant("2026-09-11T10:01:00Z")!, deviceId: "mac")
    )
    #expect(try restored.outboxCount() == 0)
    #expect(try transport.files() == files)
    try assertReplayChangesNothing(restored, through: transport)
  }

  @Test func aDelayedOwnEditInTheSameSecondReplacesTheEarlierRecoveredFields() throws {
    let original = try device("mac")
    let restored = try device("mac")
    let uploaded = FileTransportFixture()
    let visible = FileTransportFixture()
    let key = RecordKey(table: "transactions", uuid: "own-operation")
    let moment = "2026-09-11T10:01:00Z"
    let stamp = VersionStamp(updatedAt: SyncInstant(moment)!, deviceId: original.id)
    try original.insertOperation(key.uuid, note: "Original version")
    try publish(original, to: uploaded, at: "2026-09-11T10:00:00Z")
    try original.setNote(key.uuid, "Earlier same-second edit")
    try publish(original, to: uploaded, at: moment)
    let earlierFiles = try uploaded.files().map(\.name)
    try original.setNote(key.uuid, "Later same-second edit")
    try publish(original, to: uploaded, at: moment)
    let delayedFiles = try uploaded.files().map(\.name).filter { !earlierFiles.contains($0) }
    try #require(earlierFiles.count == 2 && delayedFiles.count == 1)
    #expect(try restored.exchange.databaseWasReplaced() == 0)

    // Separate listings expose the earlier recovered row before its same-stamp successor arrives.
    try deliver(earlierFiles, from: uploaded, to: visible)
    _ = try restored.exchange.exchange(with: folder(visible))
    #expect(try restored.note(key.uuid) == "Earlier same-second edit")
    let earlierHead = try restored.stack.writer.read { try SyncBook.head($0, key) }
    #expect(earlierHead == stamp)
    let historyBefore = try restored.count("sync_history")

    try deliver(delayedFiles, from: uploaded, to: visible)
    let outcome = try reopened(restored).exchange(with: folder(visible))
    #expect(outcome.filesApplied == 1 && outcome.recordsApplied == 1)
    #expect(outcome.entriesWritten == 0 && outcome.deferred == 0 && outcome.conflictsOpen == 0)
    #expect(try restored.note(key.uuid) == "Later same-second edit")
    #expect(try restored.books() == original.books())
    let laterHead = try restored.stack.writer.read { try SyncBook.head($0, key) }
    // The writer never gives one device two versions with the same stamp: the second edit of the
    // same second is stamped a second later, so the recovered head moves forward.
    #expect(laterHead.map { $0 > stamp } == true)
    let state = try DatabaseSyncStateStore(writer: restored.stack.writer).load()
    let winner = try #require(state.resolve(key)?.winner)
    #expect(winner.stamp > stamp && winner.stamp == laterHead)
    #expect(try restored.count("sync_history") == historyBefore + 1)
    #expect(try restored.outboxCount() == 0)
    #expect(try visible.files() == uploaded.files())
    try assertReplayChangesNothing(restored, through: visible)
  }

  @Test(arguments: [false, true])
  func repositoryDeletionAndUndoRemainOrderedWhenTheRestoreArrivesFirst(
    restoreFirst: Bool
  ) async throws {
    let book = Book()
    let mac = try device("mac")
    let phone = try device("phone")
    let tablet = try device("tablet")
    let transport = FileTransportFixture()
    try book.install(on: mac)
    let original = try book.operation(book.purchaseId, amount: AmountE4(raw: 1_234_567), on: mac)
    try publish(mac, to: transport, at: "2026-09-11T10:00:00Z")
    _ = try phone.exchange.exchange(with: folder(transport))
    let bootstrap = try transport.files().map(\.name)
    let visible = FileTransportFixture()
    try deliver(bootstrap, from: transport, to: visible)
    _ = try tablet.exchange.exchange(with: folder(visible))
    let before = try mac.books()
    let balancesBefore = try await book.balances(on: mac)
    let repository = TransactionRepository(writer: mac.stack.writer)
    let effects = try repository.softDelete(id: book.purchaseId, at: book.now)
    try publish(mac, to: transport, at: "2026-09-11T10:01:00Z")
    let deletion = try transport.files().map(\.name).filter { !bootstrap.contains($0) }
    _ = try phone.exchange.exchange(with: folder(transport))
    let deleted = try #require(
      try TransactionRepository(writer: phone.stack.writer).entry(id: book.purchaseId))
    #expect(deleted.transaction.isDeleted && deleted.parts == original.parts)
    let deletedBalances = try await book.balances(on: phone)
    #expect(deletedBalances[book.cardKey]?.amountE4 == AmountE4(raw: 10_000_000))
    #expect(try phone.books() == mac.books())

    try repository.restore(
      id: book.purchaseId, at: book.now.addingTimeInterval(60), effects: effects)
    try publish(mac, to: transport, at: "2026-09-11T10:02:00Z")
    let restoration = try transport.files().map(\.name)
      .filter { !bootstrap.contains($0) && !deletion.contains($0) }
    #expect(deletion.count == 1 && restoration.count == 1)
    _ = try phone.exchange.exchange(with: folder(transport))
    for batch in restoreFirst ? [restoration, deletion] : [deletion, restoration] {
      try deliver(batch, from: transport, to: visible)
      _ = try reopened(tablet).exchange(with: folder(visible))
      let entry = try #require(
        try TransactionRepository(writer: tablet.stack.writer).entry(id: book.purchaseId))
      #expect(entry.transaction.isDeleted == (!restoreFirst && batch == deletion))
    }
    for device in [mac, phone, tablet] {
      #expect(try device.books() == before)
      let balances = try await book.balances(on: device)
      #expect(balances == balancesBefore)
      let restored = try #require(
        try TransactionRepository(writer: device.stack.writer).entry(id: book.purchaseId))
      #expect(restored == original)
      #expect(try device.count("transactions") == 1 && device.count("transaction_parts") == 1)
      try assertReplayChangesNothing(device, through: device.id == "tablet" ? visible : transport)
    }
  }
}
