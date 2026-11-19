import CoreKit
import Foundation
import Testing

@testable import CoreAccounting

// Synthetic data only.

/// Points of a shop or an app tied to a place or a category (0689): earned only on purchases
/// there — a subcategory counts as its category — and spent only there. Points without a scope
/// are earned and spent anywhere, exactly as before schema 35.
@Suite("Points that count only at a place or on a category")
struct PointsScopeTests {
  let fixture = CashbackFixture()
  let club = id(60)
  let shop = id(70)
  let otherShop = id(71)

  func rub(_ text: String) -> Money { Money(amount: money(text), currency: .rub) }

  /// Alfa (cafes 5 %, supermarkets 3 % in September, the rest 1 %) pays its cashback as points
  /// to the club account, which has `scope`.
  func book(scope: PointsScope?) -> CashbackRuleBook {
    var accounts = fixture.accounts.map { account -> PaymentMethod in
      var account = account
      if account.id == fixture.alfa { account.cashbackPointsAccountId = club }
      return account
    }
    accounts.append(PaymentMethod(id: club, name: "Coffee club", pointsScope: scope))
    return CashbackRuleBook(
      rules: fixture.rules, tree: fixture.tree, cards: fixture.cards, accounts: accounts)
  }

  func purchase(_ parts: [(UUID?, AmountE4)], at place: UUID? = nil) -> TransactionEntry {
    var entry = fixture.operation(on: "09-12", parts: parts, account: fixture.alfa)
    entry.transaction.placeId = place
    return entry
  }

  // MARK: Earning

  @Test func aPurchaseInTheCategoryEarns() throws {
    let book = book(scope: PointsScope(categoryId: fixture.cafes))
    let dinner = purchase([(fixture.cafes, money(1000))])
    #expect(try #require(fixture.expected(dinner, book: book)).money == rub("50"))
  }

  @Test func aPurchaseInASubcategoryEarnsAsTheCategory() throws {
    let book = book(scope: PointsScope(categoryId: fixture.cafes))
    let coffee = purchase([(fixture.coffee, money(400))])
    #expect(try #require(fixture.expected(coffee, book: book)).money == rub("20"))
  }

  @Test func aPurchaseInAnotherCategoryEarnsNothing() {
    let book = book(scope: PointsScope(categoryId: fixture.cafes))
    let groceries = purchase([(fixture.supermarkets, money(2000))])
    #expect(fixture.expected(groceries, book: book) == nil)
    let uncategorized = purchase([(nil, money(2000))])
    #expect(fixture.expected(uncategorized, book: book) == nil)
  }

  /// A scope on a subcategory does not take its parent: the coffee club earns on coffee, not on
  /// a dinner.
  @Test func aScopeOnASubcategoryLeavesTheParentOut() throws {
    let book = book(scope: PointsScope(categoryId: fixture.coffee))
    #expect(fixture.expected(purchase([(fixture.cafes, money(1000))]), book: book) == nil)
    #expect(
      try #require(fixture.expected(purchase([(fixture.coffee, money(1000))]), book: book)).money
        == rub("50"))
  }

  /// Of a receipt with a dinner and a pan only the dinner earns the points of the café club.
  @Test func onlyThePartsInsideTheScopeOfAReceiptEarn() throws {
    let book = book(scope: PointsScope(categoryId: fixture.cafes))
    let receipt = purchase([(fixture.cafes, money(1000)), (fixture.home, money(3000))])
    let expected = try #require(fixture.expected(receipt, book: book))
    #expect(expected.money == rub("50"))
    #expect(expected.source == .rules([id(341)]))
  }

  @Test func withoutAScopeEveryPurchaseEarnsAsBefore() throws {
    let receipt = purchase([(fixture.cafes, money(1000)), (fixture.home, money(3000))])
    let before = try #require(fixture.expected(receipt))
    for book in [book(scope: nil), book(scope: PointsScope())] {
      #expect(fixture.expected(receipt, book: book) == before)
      #expect(before.money == rub("80"))
    }
  }

  @Test func aPlaceScopeEarnsOnlyAtThatPlace() throws {
    let book = book(scope: PointsScope(placeId: shop))
    let there = purchase([(fixture.home, money(1000))], at: shop)
    #expect(try #require(fixture.expected(there, book: book)).money == rub("10"))
    #expect(
      fixture.expected(purchase([(fixture.home, money(1000))], at: otherShop), book: book) == nil)
    #expect(fixture.expected(purchase([(fixture.home, money(1000))]), book: book) == nil)
  }

  /// A place and a category: groceries at that shop, not a toy bought there, not groceries
  /// elsewhere.
  @Test func aPlaceAndACategoryMustBothHold() throws {
    let book = book(scope: PointsScope(placeId: shop, categoryId: fixture.supermarkets))
    let groceries = purchase([(fixture.supermarkets, money(1000))], at: shop)
    #expect(try #require(fixture.expected(groceries, book: book)).money == rub("30"))
    #expect(fixture.expected(purchase([(fixture.home, money(1000))], at: shop), book: book) == nil)
    #expect(
      fixture.expected(purchase([(fixture.supermarkets, money(1000))], at: otherShop), book: book)
        == nil)
  }

  /// A figure the owner typed is the owner's word, scope or not.
  @Test func aTypedCashbackStandsWhateverTheScope() throws {
    let book = book(scope: PointsScope(categoryId: fixture.cafes))
    var groceries = purchase([(fixture.supermarkets, money(2000))])
    groceries.transaction.cashback = rub("40")
    #expect(try #require(fixture.expected(groceries, book: book)).money == rub("40"))
  }

  /// The points account that holds its own points earns under its own scope; a card of the
  /// account follows the account.
  @Test func theBookTellsWhereAHolderEarns() {
    let book = book(scope: PointsScope(categoryId: fixture.cafes))
    #expect(book.earningScope(of: .account(fixture.alfa)) == PointsScope(categoryId: fixture.cafes))
    #expect(
      book.earningScope(of: .card(fixture.alfaCard)) == PointsScope(categoryId: fixture.cafes))
    #expect(book.earningScope(of: .account(fixture.tBank)) == nil)
    #expect(book.earns(for: .card(fixture.alfaCard), categoryId: fixture.coffee, placeId: nil))
    #expect(!book.earns(for: .card(fixture.alfaCard), categoryId: fixture.home, placeId: nil))
    #expect(book.earns(for: .card(fixture.black), categoryId: fixture.home, placeId: nil))
  }

  // MARK: Spending

  func clubAccount(_ scope: PointsScope?) -> PaymentMethod {
    PaymentMethod(id: club, name: "Coffee club", pointsScope: scope)
  }

  @Test func spendingInsideTheScopeSaysNothing() {
    let account = clubAccount(PointsScope(categoryId: fixture.cafes))
    for category in [fixture.cafes, fixture.coffee] {
      #expect(
        PointsScopeRules.spendingIssues(
          kind: .expense, categories: [category], placeId: nil, account: account,
          tree: fixture.tree
        ).isEmpty)
    }
  }

  @Test func spendingOnAnotherCategoryIsNamedNotRefused() {
    let account = clubAccount(PointsScope(categoryId: fixture.cafes))
    #expect(
      PointsScopeRules.spendingIssues(
        kind: .expense, categories: [fixture.coffee, fixture.home, fixture.supermarkets, nil],
        placeId: nil, account: account, tree: fixture.tree) == [.otherCategory(parts: 2)])
  }

  @Test func spendingAtAnotherPlaceIsNamed() {
    let account = clubAccount(PointsScope(placeId: shop))
    let draft = TransactionDraft(
      kind: .expense, amount: money(300), placeId: otherShop, paymentMethodId: club,
      parts: [PartDraft(categoryId: fixture.home, amount: money(300))])
    #expect(
      PointsScopeRules.spendingIssues(draft, account: account, tree: fixture.tree)
        == [.otherPlace])
    var here = draft
    here.placeId = shop
    #expect(PointsScopeRules.spendingIssues(here, account: account, tree: fixture.tree).isEmpty)
  }

  /// Points arrive as income and come back with a refund: neither spends them. An account
  /// without a scope spends anywhere.
  @Test func onlyAnExpenseFromAScopedAccountIsChecked() {
    let scoped = clubAccount(PointsScope(categoryId: fixture.cafes))
    for kind in [TransactionKind.income, .refund, .reimbursement] {
      #expect(
        PointsScopeRules.spendingIssues(
          kind: kind, categories: [fixture.home], placeId: nil, account: scoped,
          tree: fixture.tree
        ).isEmpty)
    }
    for account in [clubAccount(nil), nil] {
      #expect(
        PointsScopeRules.spendingIssues(
          kind: .expense, categories: [fixture.home], placeId: nil, account: account,
          tree: fixture.tree
        ).isEmpty)
    }
  }

  @Test func theAccountsAPurchaseMayBePaidFrom() {
    let anywhere = PaymentMethod(id: id(80), name: "Card")
    let cafeClub = clubAccount(PointsScope(categoryId: fixture.cafes))
    let shopPoints = PaymentMethod(
      id: id(81), name: "Shop", pointsScope: PointsScope(placeId: shop))
    let all = [anywhere, cafeClub, shopPoints]
    #expect(
      PointsScopeRules.spendable(all, categoryId: fixture.coffee, placeId: nil, tree: fixture.tree)
        .map(\.id) == [anywhere.id, club])
    #expect(
      PointsScopeRules.spendable(all, categoryId: fixture.home, placeId: shop, tree: fixture.tree)
        .map(\.id) == [anywhere.id, shopPoints.id])
  }

  // MARK: The scope itself

  @Test func anEmptyScopeIsKeptAsNone() {
    #expect(PaymentMethod(name: "Points", pointsScope: PointsScope()).pointsScope == nil)
    #expect(PointsScope().nonEmpty == nil)
    #expect(PointsScope(placeId: shop).nonEmpty == PointsScope(placeId: shop))
  }

  /// A broken chain of parents (a hand edit) cannot hang the walk; an id that names no category
  /// matches only itself.
  @Test func theWalkUpTheTreeIsBounded() {
    let a = id(90)
    let b = id(91)
    let loop = CategoryTree([
      CoreKit.Category(id: a, parentId: b, kind: .expense, name: "A"),
      CoreKit.Category(id: b, parentId: a, kind: .expense, name: "B"),
    ])
    #expect(PointsScopeRules.isWithin(a, b, tree: loop))
    #expect(!PointsScopeRules.isWithin(a, fixture.cafes, tree: loop))
    let missing = id(92)
    #expect(PointsScopeRules.isWithin(missing, missing, tree: fixture.tree))
    #expect(
      !PointsScopeRules.covers(
        PointsScope(categoryId: missing), categoryId: fixture.cafes, placeId: nil,
        tree: fixture.tree))
  }
}
