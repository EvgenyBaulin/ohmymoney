import AppCore
import CoreKit
import Foundation
import GRDB
import Testing

@testable import AppDatabase

// Synthetic data only.

/// A card with a balance of its own (0555) is an account with the card's id and the card as its
/// main card. Nothing in the exchange, the CSV files or the transfer archive knows about the
/// switch: these tests hold that the movements of such a card — by `card_id` and by its own
/// account — reach the second device, the files and the archive as they are.
@Suite("A card's own balance in the exchange, the CSV files and the archive")
struct CardOwnBalanceCompatibilityTests {
  let fixture = CardToCreditCardWriteTests()

  /// The card's balance switched on with `past`, a few more purchases by the card (random
  /// amounts, both accounts) and a count of the card's account.
  private func separatedBook(
    _ stack: DatabaseStack, past: CardPastOperations, seed: UInt64
  ) throws -> (CardToCreditCardWriteTests.Book, CreditCardConversionPlan) {
    let book = try fixture.book(stack)
    let plan = try CardOwnBalance.plan(
      separating: book.black.id, past: past, cards: [book.black, book.plain],
      accounts: [book.debit]
    ).get()
    _ = try PlanningRepository(writer: stack.writer, liveCounts: fixture.context)
      .apply(.cardConversion(plan, at: fixture.at("2026-04-01")))
    var rng = SplitMix64(seed: seed)
    let transactions = TransactionRepository(writer: stack.writer, liveCounts: fixture.context)
    for day in 2...(2 + Int(rng.next() % 5)) {
      let whole = Int64(rng.next() % 9_000) + 1
      let onCard = rng.next() % 2 == 0
      _ = try transactions.save(
        fixture.purchase(
          whole, on: String(format: "2026-04-%02d", day),
          account: onCard ? plan.account.id : book.debit.id,
          card: onCard ? book.black.id : book.plain.id, cafe: book.cafe.id))
    }
    try fixture.count(plan.account.id, 3_000, at: fixture.at("2026-04-10"), stack: stack)
    return (book, plan)
  }

  private func cardRows(_ stack: DatabaseStack) throws -> [[String: String]] {
    try stack.writer.read { db in
      try Row.fetchAll(
        db,
        sql: """
          SELECT id, payment_method_id, card_id, amount_e4, deleted_at FROM transactions
          ORDER BY id
          """
      ).map { row in
        Dictionary(
          uniqueKeysWithValues: row.columnNames.map { name in
            (name, String.fromDatabaseValue(row[name] as DatabaseValue) ?? "")
          })
      }
    }
  }

  @Test(arguments: [
    (CardPastOperations.all, UInt64(555)), (.none, 556),
    (.onAndAfter(DateOnly(year: 2026, month: 3, day: 1)), 557),
  ])
  func theCardsMovementsAndBalanceReachTheOtherDevice(
    past: CardPastOperations, seed: UInt64
  )
    throws
  {
    let mac = try TestDevice("own-mac")
    let phone = try TestDevice("own-phone")
    let folder = InMemoryFolder()
    let (book, plan) = try separatedBook(mac.stack, past: past, seed: seed)
    _ = try mac.exchange.exchange(with: folder)
    let outcome = try phone.exchange.exchange(with: folder)
    #expect(outcome.deferred == 0 && outcome.conflictsOpen == 0 && outcome.filesDamaged == 0)
    #expect(try cardRows(phone.stack) == cardRows(mac.stack))
    #expect(try mac.books() == phone.books())
    let (cards, accounts) = try phone.stack.writer.read { db in
      (try PaymentCard.fetchAll(db), try PaymentMethod.fetchAll(db))
    }
    let card = try #require(cards.first { $0.id == book.black.id })
    #expect(CardOwnBalance.isOn(for: card, accounts: accounts))
    let moment = fixture.at("2026-04-20")
    for account in [plan.account.id, book.debit.id] {
      #expect(
        try fixture.balance(account, phone.stack, at: moment)
          == fixture.balance(account, mac.stack, at: moment))
    }
    #expect(try fixture.balance(plan.account.id, phone.stack, at: moment) == AmountE4(whole: 3_000))
    #expect(try fixture.cardsOfOtherAccounts(phone.stack) == 0)
  }

  @Test(arguments: [UInt64(5551), 5552])
  func theCSVFilesCarryTheCardsAccountAndEveryMovementByCard(seed: UInt64) throws {
    let stack = try TestSupport.makeStack()
    let (book, plan) = try separatedBook(stack, past: .all, seed: seed)
    let files = try ExportRepository(writer: stack.writer).tables()
    func file(_ name: String) throws -> [[String: String]] {
      let found = try #require(files.first { $0.fileName == name + ".csv" })
      return try CSVReader.dictionaries(from: found.data)
    }
    let cards = try file("cards")
    let card = try #require(cards.first { $0["id"] == book.black.id.uuidString })
    #expect(card["payment_method_id"] == book.black.id.uuidString)
    let accounts = try file("payment_methods")
    let account = try #require(accounts.first { $0["id"] == plan.account.id.uuidString })
    #expect(account["main_card_id"] == book.black.id.uuidString)
    // Every operation, by card and account, as the database has it.
    let stored = try cardRows(stack)
    let exported = try file("transactions")
    #expect(exported.count == stored.count)
    for row in stored {
      let line = try #require(exported.first { $0["id"] == row["id"] })
      #expect(line["card_id"] == row["card_id"])
      #expect(line["payment_method_id"] == row["payment_method_id"])
    }
    #expect(
      exported.contains {
        $0["card_id"] == book.black.id.uuidString
          && $0["payment_method_id"] == plan.account.id.uuidString
      })
    // The count of the card's own account is in the files too.
    #expect(
      try file("reconciliation_balances").contains {
        $0["payment_method_id"] == plan.account.id.uuidString
      })
  }

  @Test func theArchiveCopyKeepsTheSwitchAndTheBalance() throws {
    let stack = try TestSupport.makeStack()
    let (book, plan) = try separatedBook(stack, past: .all, seed: 5553)
    let folder = FileManager.default.temporaryDirectory
      .appendingPathComponent("own-balance-archive-\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let url = folder.appendingPathComponent("snapshot.sqlite")
    _ = try ExportRepository(writer: stack.writer).snapshot(to: url)
    let copy = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? copy.close() }
    let (cards, accounts) = try copy.writer.read { db in
      (try PaymentCard.fetchAll(db), try PaymentMethod.fetchAll(db))
    }
    let card = try #require(cards.first { $0.id == book.black.id })
    #expect(CardOwnBalance.isOn(for: card, accounts: accounts))
    #expect(try cardRows(copy) == cardRows(stack))
    let moment = fixture.at("2026-04-20")
    #expect(
      try fixture.balance(plan.account.id, copy, at: moment)
        == fixture.balance(plan.account.id, stack, at: moment))
  }
}

private struct SplitMix64 {
  var state: UInt64
  init(seed: UInt64) { state = seed }
  mutating func next() -> UInt64 {
    state &+= 0x9E37_79B9_7F4A_7C15
    var z = state
    z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
    z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
    return z ^ (z >> 31)
  }
}
