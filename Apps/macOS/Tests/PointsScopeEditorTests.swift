import AppCore
import XCTest

@testable import OhMyMoney

// Synthetic data only.

/// «Только в категории» and «Только в месте» of the editor of an account (0689): the draft carries
/// the scope both ways, an empty one is none, the category picker offers the owner's expense
/// categories in the order of the tree, and both labels read in Russian and English.
@MainActor
final class PointsScopeEditorTests: XCTestCase {
  func testTheDraftCarriesTheScopeBothWays() {
    let shop = UUID()
    let cafes = UUID()
    var draft = AccountDraft(newIn: .rub)
    draft.name = "Coffee club"
    XCTAssertFalse(draft.hasPointsScope)
    XCTAssertNil(draft.account(over: nil).pointsScope, "no scope: points count anywhere")

    draft.pointsScopeCategoryId = cafes
    XCTAssertTrue(draft.hasPointsScope)
    XCTAssertEqual(draft.account(over: nil).pointsScope, PointsScope(categoryId: cafes))
    draft.pointsScopePlaceId = shop
    let club = draft.account(over: nil)
    XCTAssertEqual(club.pointsScope, PointsScope(placeId: shop, categoryId: cafes))

    let back = AccountDraft(club)
    XCTAssertEqual(back.pointsScopeCategoryId, cafes)
    XCTAssertEqual(back.pointsScopePlaceId, shop)

    // Both back to «Везде»: the account keeps no scope, not an empty one.
    var cleared = back
    cleared.pointsScopeCategoryId = nil
    cleared.pointsScopePlaceId = nil
    XCTAssertNil(cleared.account(over: club).pointsScope)
  }

  /// «Баллы» shows on an account in the owner's own points currency, not on a coin wallet or a
  /// plain ruble account; a scope or a card paying points to the account shows it too.
  func testThePointsSectionShowsForPointsNotForCoins() {
    let points = CurrencyCode("PTS")
    let coin = CurrencyCode("BTC")
    let catalog = CurrencyCatalog(custom: [
      CustomCurrency(code: points, name: "Points"),
      CustomCurrency(code: coin, name: "Bitcoin", rateSource: .coingecko, coinId: "bitcoin"),
    ])
    XCTAssertTrue(
      AccountDraft.holdsPoints(AccountDraft(newIn: points), accounts: [], catalog: catalog))
    XCTAssertFalse(
      AccountDraft.holdsPoints(AccountDraft(newIn: coin), accounts: [], catalog: catalog))
    XCTAssertFalse(
      AccountDraft.holdsPoints(AccountDraft(newIn: .rub), accounts: [], catalog: catalog))

    var scoped = AccountDraft(newIn: .rub)
    scoped.pointsScopeCategoryId = UUID()
    XCTAssertTrue(AccountDraft.holdsPoints(scoped, accounts: [], catalog: catalog))
    let bonus = AccountDraft(newIn: .rub)
    let card = PaymentMethod(name: "Card", cashbackPointsAccountId: bonus.id)
    XCTAssertTrue(AccountDraft.holdsPoints(bonus, accounts: [card], catalog: catalog))
  }

  func testTheCategoryChoicesAreTheOwnersExpenseCategoriesInTreeOrder() {
    let food = CoreKit.Category(kind: .expense, name: "Еда", sort: 1)
    let cafes = CoreKit.Category(parentId: food.id, kind: .expense, name: "Кафе", sort: 2)
    let shops = CoreKit.Category(parentId: food.id, kind: .expense, name: "Магазины", sort: 1)
    let home = CoreKit.Category(kind: .expense, name: "Дом", sort: 2)
    let old = CoreKit.Category(kind: .expense, name: "Старое", sort: 3, archived: true)
    let salary = CoreKit.Category(kind: .income, name: "Зарплата")
    let goals = CoreKit.Category(kind: .expense, name: "Цели", systemRole: .goals)
    let all = [home, cafes, salary, old, goals, shops, food]

    XCTAssertEqual(
      PointsScopeFields.categoryChoices(all, keeping: nil).map(\.name),
      ["Еда", "Магазины", "Кафе", "Дом"])
    XCTAssertEqual(
      PointsScopeFields.categoryChoices(all, keeping: old.id).map(\.name),
      ["Еда", "Магазины", "Кафе", "Дом", "Старое"], "the scope's own archived category stays")
  }

  func testTheLabelsReadInBothLanguages() {
    let keys = [
      "account.editor.pointsScopeCategory", "account.editor.pointsScopePlace",
      "account.editor.pointsScopeAnywhere", "account.editor.pointsScopeHint",
    ]
    for russian in [true, false] {
      let environment = AppEnvironment()
      environment.language.choice = russian ? .russian : .english
      let language = russian ? "ru" : "en"
      for key in keys {
        XCTAssertNotEqual(environment.language(key, table: "Accounts"), key, "\(key) \(language)")
      }
      XCTAssertNotEqual(
        environment.language("integrity.finding.pointsScopeWithoutRow", table: "Settings"),
        "integrity.finding.pointsScopeWithoutRow")
    }
  }
}
