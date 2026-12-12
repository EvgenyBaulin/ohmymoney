import CoreAccounting
import CoreAnalytics
import CoreKit
import CorePlanning
import Foundation
import Testing

@Suite("Dated thing valuations with their own currencies")
struct ThingValuationTests {
  private let day = DateOnly(year: 2026, month: 11, day: 11)

  private func fixedID(_ value: Int) -> UUID {
    UUID(uuidString: String(format: "00000000-0000-0000-0000-%012d", value))!
  }

  @Test func historyFiltersByOwnerAndOrdersSameDayObservationsDeterministically() throws {
    let owner = fixedID(1)
    let otherOwner = fixedID(2)
    let earlier = ThingValuation(
      id: fixedID(10), owner: .ownedItem, ownerId: owner,
      day: DateOnly(year: 2026, month: 11, day: 10), amountE4: AmountE4(whole: 100),
      currency: .rub, recordedAt: Date(timeIntervalSince1970: 1_800_000_000))
    let sameDayLowId = ThingValuation(
      id: fixedID(11), owner: .ownedItem, ownerId: owner, day: day,
      amountE4: AmountE4(whole: 90), currency: .rub,
      recordedAt: Date(timeIntervalSince1970: 1_800_000_100))
    let sameTimeHighId = ThingValuation(
      id: fixedID(12), owner: .ownedItem, ownerId: owner, day: day,
      amountE4: AmountE4(whole: 80), currency: .usd,
      recordedAt: Date(timeIntervalSince1970: 1_800_000_100))
    let later = ThingValuation(
      id: fixedID(13), owner: .ownedItem, ownerId: owner,
      day: DateOnly(year: 2026, month: 11, day: 12), amountE4: AmountE4(whole: 70),
      currency: .rub, recordedAt: Date(timeIntervalSince1970: 1_800_000_200))
    let wrongOwner = ThingValuation(
      id: fixedID(14), owner: .asset, ownerId: owner, day: day,
      amountE4: AmountE4(whole: 1), currency: .rub,
      recordedAt: Date(timeIntervalSince1970: 1_800_000_300))
    let wrongId = ThingValuation(
      id: fixedID(15), owner: .ownedItem, ownerId: otherOwner, day: day,
      amountE4: AmountE4(whole: 1), currency: .rub,
      recordedAt: Date(timeIntervalSince1970: 1_800_000_300))
    let values = [later, sameTimeHighId, wrongOwner, earlier, wrongId, sameDayLowId]

    #expect(
      ThingValuation.history(values, owner: .ownedItem, id: owner).map(\.id)
        == [earlier.id, sameDayLowId.id, sameTimeHighId.id, later.id])
    #expect(
      ThingValuation.latest(
        values, owner: .ownedItem, id: owner, through: DateOnly(year: 2026, month: 11, day: 10))
        == earlier)
    #expect(
      ThingValuation.latest(
        values, owner: .ownedItem, id: owner, through: DateOnly(year: 2026, month: 11, day: 9))
        == nil)
  }

  @Test func legacyAssetValuationsJoinUpdatesInDayOrderAndKeepTheirCurrency() throws {
    let asset = Asset(id: fixedID(20), name: "Car", currency: CurrencyCode("USD"))
    let legacy = AssetValuation(
      id: fixedID(21), assetId: asset.id, day: DateOnly(year: 2026, month: 1, day: 1),
      valueE4: AmountE4(whole: 10), note: "Imported")
    let update = ThingValuation(
      id: fixedID(22), owner: .asset, ownerId: asset.id,
      day: DateOnly(year: 2026, month: 2, day: 1), amountE4: AmountE4(whole: 12),
      currency: CurrencyCode("EUR"), recordedAt: Date(timeIntervalSince1970: 1_800_000_000))
    let unrelated = ThingValuation(
      id: fixedID(23), owner: .asset, ownerId: fixedID(24), day: update.day,
      amountE4: AmountE4(whole: 99), currency: .rub,
      recordedAt: Date(timeIntervalSince1970: 1_800_000_000))
    let history = ThingValuation.history(
      asset: asset, legacy: [legacy], updates: [update, unrelated])

    #expect(history.map(\.id) == [legacy.id, update.id])
    #expect(history.first?.currency == .usd)
    #expect(
      ThingValuation.latest(history, owner: .asset, id: asset.id, through: update.day) == update)
    #expect(
      ThingValuation.latest(
        history, owner: .asset, id: asset.id, through: DateOnly(year: 2025, month: 12, day: 31))
        == nil)
  }

  @Test func latestExcludesFutureAndOtherOwnersAndKeepsPurchaseDay() {
    let item = OwnedItem(
      name: "Desk", boughtOn: DateOnly(year: 2026, month: 1, day: 1),
      priceE4: AmountE4(whole: 100))
    let current = ThingValuation(
      owner: .ownedItem, ownerId: item.id, day: day,
      amountE4: AmountE4(whole: 80), currency: CurrencyCode("USD"), note: "Value")
    var future = current
    future.id = UUID()
    future.day = DateOnly(year: 2027, month: 1, day: 1)
    future.amountE4 = AmountE4(whole: 1)
    let subject = OwnershipSubject(
      item: item, valuations: [future, current], today: day,
      rubPerUnit: [CurrencyCode("USD"): 90])
    #expect(subject.priceRubE4 == AmountE4(whole: 7200))
    #expect(subject.boughtOn == item.boughtOn)
    #expect(item.priceE4 == AmountE4(whole: 100))
  }

  @Test func revaluationDoesNotCountTheTaggedPurchaseAgain() {
    let bought = CapitalFx.day("2026-01-01")
    let tag = Tag(name: "Desk")
    let purchase = CapitalFx.operation(1, bought.iso, "100")
    let item = OwnedItem(
      name: "Desk", boughtOn: bought,
      priceE4: AmountE4(whole: 100), tagId: tag.id)
    let value = ThingValuation(
      owner: .ownedItem, ownerId: item.id, day: day,
      amountE4: AmountE4(whole: 80), currency: .rub)
    let subject = OwnershipSubject(item: item, valuations: [value], today: day, rubPerUnit: [:])
    let cost = OwnershipCost.compute(
      subject, entries: [purchase],
      tagBook: TagBook(
        tags: [tag], links: purchase.parts.map { PartTag(partId: $0.id, tagId: tag.id) }),
      today: day, calendar: .utc)
    #expect(cost.runningRubE4 == .zero)
    #expect(cost.totalRubE4 == AmountE4(whole: 80))
  }

  @Test func privacyAndPeriodCopiesIncludeNewObservations() {
    let value = ThingValuation(
      owner: .ownedItem, ownerId: UUID(), day: day,
      amountE4: AmountE4(whole: 1), currency: .rub, note: "Private")
    var dataset = Dataset()
    dataset.thingValuations = [value]
    let anonymous = Anonymizer.apply(to: dataset)
    #expect(anonymous.thingValuations.first?.note == nil)
    #expect(dataset.thingValuations.first?.note == "Private")
    let before = DayRange(CapitalFx.day("2026-01-01"), CapitalFx.day("2026-10-01"))
    #expect(PeriodScope.apply(before, to: dataset).thingValuations.isEmpty)
  }

  @Test func unknownExchangeRateDoesNotTreatForeignMoneyAsRubles() {
    let item = OwnedItem(name: "Desk", priceE4: AmountE4(whole: 100))
    let value = ThingValuation(
      owner: .ownedItem, ownerId: item.id, day: day,
      amountE4: AmountE4(whole: 80), currency: CurrencyCode("USD"))
    let subject = OwnershipSubject(item: item, valuations: [value], today: day, rubPerUnit: [:])
    #expect(subject.priceRubE4 == nil)
  }

  @Test func zeroForeignValueNeedsNoExchangeRateAndMissingPriceStaysMissing() {
    #expect(Dataset().thingValuations.isEmpty)
    let item = OwnedItem(
      name: "Worthless", priceE4: .zero, currency: CurrencyCode("USD"))
    let value = ThingValuation(
      owner: .ownedItem, ownerId: item.id, day: day, amountE4: .zero,
      currency: CurrencyCode("EUR"), recordedAt: Date(timeIntervalSince1970: 1_800_000_000))
    let valued = OwnershipSubject(item: item, valuations: [value], today: day, rubPerUnit: [:])
    #expect(valued.purchasePriceRubE4 == .zero)
    #expect(valued.priceRubE4 == .zero)

    let unknown = OwnedItem(name: "Unpriced")
    let absent = OwnershipSubject(
      item: unknown, valuations: [], today: day, rubPerUnit: [:])
    #expect(absent.purchasePriceRubE4 == nil && absent.priceRubE4 == nil)
  }

  @Test func aFirstAssetUpdateSetsItsAcquisitionDayAndNoRateLeavesThePriceUnknown() {
    let asset = Asset(
      name: "Shares", currency: CurrencyCode("USD"))
    let update = ThingValuation(
      owner: .asset, ownerId: asset.id, day: day, amountE4: AmountE4(whole: 40),
      currency: CurrencyCode("EUR"), recordedAt: Date(timeIntervalSince1970: 1_800_000_000))
    let valued = OwnershipSubject(
      asset: asset, valuations: [], updates: [update], today: day,
      rubPerUnit: [CurrencyCode("EUR"): Decimal(100)])
    #expect(valued.boughtOn == day)
    #expect(valued.purchasePriceRubE4 == nil)
    #expect(valued.priceRubE4 == AmountE4(whole: 4_000))

    let missingRate = OwnershipSubject(
      asset: asset, valuations: [], updates: [update], today: day, rubPerUnit: [:])
    #expect(missingRate.boughtOn == day)
    #expect(missingRate.priceRubE4 == nil)
  }

  @Test func aLaterLegacyObservationBeatsAnOlderUpdateAndFutureRowsAreIgnored() {
    let asset = Asset(id: fixedID(30), name: "Car", currency: CurrencyCode("USD"))
    let legacy = AssetValuation(
      id: fixedID(31), assetId: asset.id, day: DateOnly(year: 2026, month: 10, day: 1),
      valueE4: AmountE4(whole: 60))
    let olderUpdate = ThingValuation(
      id: fixedID(32), owner: .asset, ownerId: asset.id,
      day: DateOnly(year: 2026, month: 9, day: 1), amountE4: AmountE4(whole: 40),
      currency: CurrencyCode("EUR"), recordedAt: Date(timeIntervalSince1970: 1_800_000_000))
    let futureUpdate = ThingValuation(
      id: fixedID(33), owner: .asset, ownerId: asset.id,
      day: DateOnly(year: 2027, month: 1, day: 1), amountE4: AmountE4(whole: 10),
      currency: .rub, recordedAt: Date(timeIntervalSince1970: 1_800_000_100))
    let valued = OwnershipSubject(
      asset: asset, valuations: [legacy], updates: [olderUpdate, futureUpdate], today: day,
      rubPerUnit: [CurrencyCode("EUR"): Decimal(100), CurrencyCode("USD"): Decimal(90)])

    #expect(valued.boughtOn == legacy.day)
    #expect(valued.purchasePriceRubE4 == AmountE4(whole: 5_400))
    #expect(valued.priceRubE4 == AmountE4(whole: 5_400))
  }
}

@Suite("Latest thing valuations in net worth")
struct ThingValuationCapitalTests {
  @Test func anOwnedThingEntersCapitalOnceAndUsesItsObservationCurrency() {
    let day = CapitalFx.day("2026-11-11")
    let item = OwnedItem(
      name: "Desk", boughtOn: CapitalFx.day("2026-01-01"),
      priceE4: AmountE4(whole: 100))
    var dataset = Dataset(ownedItems: [item])
    dataset.thingValuations = [
      ThingValuation(
        owner: .ownedItem, ownerId: item.id, day: CapitalFx.day("2026-10-01"),
        amountE4: AmountE4(whole: 80), currency: CurrencyCode("USD")),
      ThingValuation(
        owner: .ownedItem, ownerId: item.id, day: day,
        amountE4: AmountE4(whole: 70), currency: CurrencyCode("EUR")),
      ThingValuation(
        owner: .ownedItem, ownerId: item.id, day: CapitalFx.day("2027-01-01"),
        amountE4: AmountE4(whole: 1), currency: .rub),
    ]
    let capital = CapitalFx.capital(dataset, today: day, rates: [CurrencyCode("EUR"): 100])
    #expect(capital.now.assetsRub == AmountE4(whole: 7000))
    #expect(capital.breakdown.have.count == 1)
  }

  @Test func updatesOverrideLegacyValuationsWithoutDoubleCountingAndMissingRateIsReported() {
    let day = CapitalFx.day("2026-11-11")
    let asset = Asset(name: "Car")
    var dataset = Dataset(
      assets: [asset],
      assetValuations: [
        AssetValuation(
          assetId: asset.id, day: CapitalFx.day("2026-01-01"),
          valueE4: AmountE4(whole: 100))
      ])
    dataset.thingValuations = [
      ThingValuation(
        owner: .asset, ownerId: asset.id, day: day,
        amountE4: AmountE4(whole: 80), currency: CurrencyCode("USD"))
    ]
    let missing = CapitalFx.capital(dataset, today: day)
    #expect(missing.now.assetsRub == .zero)
    #expect(missing.now.withoutRate == [CurrencyCode("USD")])
    let capital = CapitalFx.capital(dataset, today: day, rates: [CurrencyCode("USD"): 90])
    #expect(capital.now.assetsRub == AmountE4(whole: 7200))
    #expect(capital.breakdown.have.count == 1)
  }

  @Test func differentOwnerTablesMayUseTheSameIdentifier() {
    let day = CapitalFx.day("2026-11-11")
    let id = UUID()
    let asset = Asset(id: id, name: "Car")
    let item = OwnedItem(id: id, name: "Desk")
    var dataset = Dataset(
      assets: [asset],
      assetValuations: [
        AssetValuation(assetId: id, day: day, valueE4: AmountE4(whole: 100))
      ], ownedItems: [item])
    dataset.thingValuations = [
      ThingValuation(
        owner: .ownedItem, ownerId: id, day: day,
        amountE4: AmountE4(whole: 80), currency: .rub)
    ]
    let capital = CapitalFx.capital(dataset, today: day)
    #expect(capital.now.assetsRub == AmountE4(whole: 180))
    #expect(capital.breakdown.have.count == 2)
  }
}
