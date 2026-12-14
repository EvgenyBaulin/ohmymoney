import CoreKit
import Foundation
import Testing

@testable import CoreAccounting

@Suite("Rules: stored form and validation")
struct RuleModelTests {
  let book = RuleBook()

  @Test func everyConditionAndActionSurvivesTheStoredForm() throws {
    let id = UUID()
    let conditions: [RuleCondition] = [
      .textContains("Яндекс Go"), .place(id), .amountAbove(AmountE4(whole: 1_000)),
      .amountBelow(AmountE4(raw: 12_345)), .account(id), .card(id), .kind(.refund),
      .category(id), .weekdays([6, 7]), .timeBetween(fromMinute: 1_320, toMinute: 360),
    ]
    let actions: [RuleAction] = [
      .setCategory(id), .setQuality(.good), .setForWhom(.partner), .setForPerson(id),
      .setPlace(id), .addTag(id),
    ]
    let rule = Rule(name: "всё", position: 3, conditions: conditions, actions: actions)
    let data = try JSONEncoder().encode(rule)
    #expect(try JSONDecoder().decode(Rule.self, from: data) == rule)
  }

  @Test func theStoredKeysAreFixed() throws {
    let rule = Rule(
      conditions: [.amountAbove(AmountE4(whole: 1)), .kind(.income)],
      actions: [.setQuality(.bad), .addTag(UUID())])
    let encoder = JSONEncoder()
    encoder.outputFormatting = .sortedKeys
    let json = try #require(String(data: try encoder.encode(rule), encoding: .utf8))
    #expect(json.contains(#"{"amountE4":10000,"type":"amountAbove"}"#))
    #expect(json.contains(#"{"kind":"income","type":"kind"}"#))
    #expect(json.contains(#"{"quality":"bad","type":"setQuality"}"#))
    #expect(json.contains(#""origin":"manual""#))
  }

  @Test func anUnknownTypeIsRefusedNotGuessed() {
    let json = Data(#"{"type":"phaseOfTheMoon"}"#.utf8)
    #expect(throws: DecodingError.self) { try JSONDecoder().decode(RuleCondition.self, from: json) }
    #expect(throws: DecodingError.self) { try JSONDecoder().decode(RuleAction.self, from: json) }
  }

  @Test func personalMeansAnAccountACardOrAPerson() {
    #expect(book.rule([.account(UUID())], [.addTag(UUID())]).isPersonal)
    #expect(book.rule([.card(UUID())], [.addTag(UUID())]).isPersonal)
    #expect(book.rule([.kind(.expense)], [.setForPerson(UUID())]).isPersonal)
    #expect(
      !book.rule([.textContains("x")], [.setCategory(book.cafe.id), .addTag(UUID())]).isPersonal)
  }

  // MARK: Validator

  private func problems(_ rule: Rule, tags: Set<UUID>? = nil) -> [RuleProblem] {
    RuleValidator.problems(of: rule, tree: book.tree, tags: tags)
  }

  @Test func aGoodRuleHasNoProblems() {
    #expect(problems(book.rule([.textContains("кофе")], [.setCategory(book.coffee.id)])).isEmpty)
  }

  @Test func aRuleNeedsConditionsAndActions() {
    #expect(problems(book.rule([], [.addTag(UUID())])) == [.noConditions])
    #expect(problems(book.rule([.kind(.expense)], [])) == [.noActions])
  }

  @Test func badConditionValues() {
    #expect(problems(book.rule([.textContains(" ")], [.addTag(UUID())])) == [.emptyText])
    #expect(
      problems(book.rule([.amountAbove(AmountE4(whole: -1))], [.addTag(UUID())]))
        == [.negativeAmount])
    #expect(problems(book.rule([.weekdays([])], [.addTag(UUID())])) == [.badWeekdays])
    #expect(problems(book.rule([.weekdays([8])], [.addTag(UUID())])) == [.badWeekdays])
    #expect(
      problems(book.rule([.timeBetween(fromMinute: 60, toMinute: 60)], [.addTag(UUID())]))
        == [.badTime])
    #expect(
      problems(book.rule([.timeBetween(fromMinute: 0, toMinute: 1_440)], [.addTag(UUID())]))
        == [.badTime])
  }

  @Test func categoriesMustExistBeLiveAndBeOrdinary() {
    let ghost = UUID()
    #expect(
      problems(book.rule([.kind(.expense)], [.setCategory(ghost)])) == [.unknownCategory(ghost)])
    #expect(
      problems(book.rule([.kind(.expense)], [.setCategory(book.goals.id)]))
        == [.systemCategory(book.goals.id)])
    var retired = book.cafe
    retired.archived = true
    let tree = CategoryTree([retired, book.coffee])
    #expect(
      RuleValidator.problems(
        of: book.rule([.kind(.expense)], [.setCategory(book.coffee.id)]), tree: tree)
        == [.retiredCategory(book.coffee.id)], "a subcategory of an archived category")
  }

  @Test func conditionsThatContradictEachOtherCanNeverFire() {
    let cafe = book.coffee.id
    // More than 1 000 and less than 500: no sum fits.
    #expect(
      problems(
        book.rule(
          [.amountAbove(AmountE4(raw: 10_000_000)), .amountBelow(AmountE4(raw: 5_000_000))],
          [.setCategory(cafe)])) == [.contradictoryAmounts])
    // The same figure on both sides leaves nothing too: «never equal» on each.
    #expect(
      problems(
        book.rule(
          [.amountAbove(AmountE4(raw: 5_000_000)), .amountBelow(AmountE4(raw: 5_000_000))],
          [.setCategory(cafe)])) == [.contradictoryAmounts])
    // A window is fine.
    #expect(
      problems(
        book.rule(
          [.amountAbove(AmountE4(raw: 5_000_000)), .amountBelow(AmountE4(raw: 10_000_000))],
          [.setCategory(cafe)])
      ).isEmpty)
    // An operation is one kind.
    #expect(
      problems(book.rule([.kind(.income), .kind(.expense)], [.setCategory(cafe)]))
        .contains(.contradictoryKinds))
    #expect(problems(book.rule([.kind(.expense), .kind(.expense)], [.setCategory(cafe)])).isEmpty)
  }

  @Test func amountBoundsNeedAtLeastOneRepresentableNonnegativeAmount() {
    func check(_ conditions: [RuleCondition]) -> [RuleProblem] {
      problems(book.rule(conditions, [.setQuality(.bad)]))
    }
    #expect(check([.amountAbove(AmountE4(raw: .max))]) == [.impossibleAmount])
    #expect(check([.amountBelow(.zero)]) == [.impossibleAmount])
    #expect(
      check([.amountAbove(AmountE4(raw: 10)), .amountBelow(AmountE4(raw: 11))])
        == [.contradictoryAmounts])
    #expect(
      check([
        .amountAbove(.zero), .amountAbove(AmountE4(raw: 11)),
        .amountBelow(AmountE4(raw: 12)), .amountBelow(AmountE4(raw: 100)),
      ])
        == [.contradictoryAmounts])
    #expect(check([.amountAbove(AmountE4(raw: 10)), .amountBelow(AmountE4(raw: 12))]).isEmpty)
    #expect(check([.amountAbove(AmountE4(raw: Int64.max - 1))]).isEmpty)
    #expect(check([.amountBelow(AmountE4(raw: 1))]).isEmpty)
  }

  @Test func invalidAmountBoundsDoNotAlsoReportImpossibleAmounts() {
    let negative = AmountE4(whole: -5)
    let conditions: [[RuleCondition]] = [
      [.amountBelow(negative)],
      [.amountAbove(negative)],
      [.amountAbove(.zero), .amountBelow(negative)],
      [.amountAbove(AmountE4(raw: .max)), .amountAbove(negative)],
    ]
    for bounds in conditions {
      #expect(problems(book.rule(bounds, [.setQuality(.bad)])) == [.negativeAmount])
    }
  }

  @Test func archivedPlacesAndAccountsAreSaveProblemsWhenLiveReferencesAreKnown() {
    let place = UUID()
    let account = UUID()
    let rule = book.rule([.place(place), .account(account)], [.setPlace(place)])
    #expect(
      RuleValidator.problems(of: rule, tree: book.tree, live: RuleLiveReferences())
        == [.retiredPlace(place), .retiredAccount(account)])
    #expect(
      RuleValidator.problems(
        of: rule, tree: book.tree,
        live: RuleLiveReferences(places: [place], accounts: [account])
      ).isEmpty)
    #expect(RuleValidator.problems(of: rule, tree: book.tree).isEmpty)
    #expect(
      RuleValidator.problems(
        of: book.rule([.kind(.expense)], [.setPlace(place)]), tree: book.tree,
        live: RuleLiveReferences()) == [.retiredPlace(place)])
  }

  @Test func kindsOfCategoriesMustAgree() {
    let mixed = book.rule([.category(book.cafe.id)], [.setCategory(book.salary.id)])
    #expect(problems(mixed) == [.mixedCategoryKinds])
    let never = book.rule([.kind(.income)], [.setCategory(book.cafe.id)])
    #expect(problems(never) == [.categoryNeverFits])
  }

  @Test func twoActionsOnOneFieldAreFlaggedButTagsMayRepeat() {
    let two = book.rule(
      [.kind(.expense)], [.setCategory(book.cafe.id), .setCategory(book.groceries.id)])
    #expect(problems(two) == [.twoActionsOnOneField(.category)])
    let whom = book.rule([.kind(.expense)], [.setForWhom(.family), .setForPerson(UUID())])
    #expect(problems(whom) == [.twoActionsOnOneField(.forWhom)])
    let tags = book.rule([.kind(.expense)], [.addTag(UUID()), .addTag(UUID())])
    #expect(problems(tags).isEmpty)
  }

  @Test func anUnknownTagIsFlaggedWhenTheLiveOnesAreKnown() {
    let tag = UUID()
    let rule = book.rule([.kind(.expense)], [.addTag(tag)])
    #expect(problems(rule, tags: []) == [.unknownTag(tag)])
    #expect(problems(rule, tags: [tag]).isEmpty)
    #expect(problems(rule).isEmpty)
  }
}

@Suite("Rules: references to records that are gone")
struct RuleDeadReferenceTests {
  @Test func aRuleNamingADeletedOrArchivedRecordWillNotFire() {
    let place = UUID()
    let account = UUID()
    let card = UUID()
    let person = UUID()
    let rule = Rule(
      conditions: [.place(place), .account(account), .card(card), .textContains("x")],
      actions: [.setForPerson(person), .setPlace(place), .setQuality(.good)])
    let live = RuleLiveReferences(accounts: [account])
    let dead = RuleValidator.deadReferences(of: rule, live: live)
    #expect(
      dead == [
        RuleDeadReference(kind: .place, id: place), RuleDeadReference(kind: .card, id: card),
        RuleDeadReference(kind: .person, id: person),
      ])
  }

  @Test func aRuleOfLiveRecordsOrOfCategoriesAndTagsOnlyIsFine() {
    let place = UUID()
    let rule = Rule(
      conditions: [.place(place), .category(UUID())], actions: [.addTag(UUID())])
    #expect(
      RuleValidator.deadReferences(of: rule, live: RuleLiveReferences(places: [place])).isEmpty)
  }
}
