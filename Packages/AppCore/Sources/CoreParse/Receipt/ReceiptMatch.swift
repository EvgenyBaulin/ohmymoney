import CoreKit
import Foundation

/// An operation of the books as the matching of a receipt sees it.
public struct ReceiptCandidate: Hashable, Sendable {
  public var id: UUID
  public var kind: TransactionKind
  public var occurredAt: Date
  /// The zone the operation was recorded in (`nil`: the books' own).
  public var timeZoneId: String?
  public var currency: CurrencyCode
  public var amountE4: AmountE4
  /// The numbers of the receipt the operation already holds; `nil`: none.
  public var receipt: ReceiptNumbers?

  public init(
    id: UUID, kind: TransactionKind, occurredAt: Date, timeZoneId: String? = nil,
    currency: CurrencyCode = .rub, amountE4: AmountE4, receipt: ReceiptNumbers? = nil
  ) {
    self.id = id
    self.kind = kind
    self.occurredAt = occurredAt
    self.timeZoneId = timeZoneId
    self.currency = currency
    self.amountE4 = amountE4
    self.receipt = receipt
  }
}

/// What to offer for a scanned receipt.
public enum ReceiptProposal: Hashable, Sendable {
  /// The same receipt is already on an operation: nothing is written, the operation is shown.
  case alreadyRecorded(ReceiptCandidate)
  /// An operation of the same sum a day either way: add the time of the receipt (and a photo).
  /// `moment` is on the clock of the zone the operation was recorded in.
  /// `others` are further operations that fit, nearest first.
  case supplement(ReceiptCandidate, moment: Date, others: [ReceiptCandidate])
  /// Nothing fits: a new operation with the sum, the day and the time of the receipt.
  case new(ReceiptDraft)
}

/// An operation that nearly fits a receipt, and why: the sum differs by `sumDifferenceE4` (the
/// operation's minus the receipt's) and the operation's own day is `dayOffset` days from the
/// receipt's (−1 the day before, 0 the same day, 1 the day after).
public struct ReceiptNearMatch: Hashable, Sendable {
  public var candidate: ReceiptCandidate
  public var sumDifferenceE4: Int64
  public var dayOffset: Int

  /// The sums differ by no more than a rouble: a rounding, not a tip or another purchase.
  public var isRounding: Bool { abs(sumDifferenceE4) <= ReceiptMatch.roundingE4 }
}

/// The fields of a new operation read from a receipt.
public struct ReceiptDraft: Hashable, Sendable {
  public var kind: TransactionKind
  public var currency: CurrencyCode
  public var amountE4: AmountE4
  public var moment: Date
  public var day: DateOnly
  public var time: TimeOfDay
  /// Operations of the same kind that are close without being the same: the sum differs by a
  /// rounding or a tip and the moment is within a day (`ReceiptMatch.similar`). Offered
  /// to choose from, never taken for the receipt's own.
  public var similar: [ReceiptCandidate] = []
  /// The same operations as `similar`, each with what makes it close (the difference of sums and
  /// the day), so the screen can say why it is offered.
  public var nearby: [ReceiptNearMatch] = []
  /// Smaller operations of the same kind and currency written for the day of the receipt that
  /// hold no receipt yet: a purchase paid in two ways was entered as two operations, and a third
  /// one for the whole receipt would count it twice. Nearest to the receipt's moment first.
  public var sameDay: [ReceiptCandidate] = []
  /// Two to four of `sameDay` that add up to the sum of the receipt exactly: the receipt is
  /// most likely theirs. Empty when no such few exist.
  public var splitParts: [ReceiptCandidate] = []
  /// Every operation of the receipt's kind written for its day that holds no receipt yet, of
  /// any sum and currency, nearest to the receipt's moment first: before a new operation is
  /// made the owner may tick those that are this very purchase («Это уже записано»). Never
  /// ticked for the owner.
  public var ofTheDay: [ReceiptCandidate] = []
}

/// What the operations ticked as «already recorded» add up to against the receipt.
public struct ReceiptCover: Hashable, Sendable {
  /// How many operations are ticked.
  public var count: Int
  /// Their sum when all are in the receipt's currency; `nil` when one is not (sums of two
  /// currencies are not added), the sum overflows, or none is ticked.
  public var totalE4: AmountE4?
  /// `totalE4` minus the receipt's sum; `nil` with it.
  public var differenceE4: Int64?

  /// The ticked operations add up to the receipt exactly.
  public var isExact: Bool { count > 0 && differenceE4 == 0 }
}

public enum ReceiptMatch {
  /// Looks for an operation of the receipt's kind with the same sum in roubles, whose own
  /// day (in the zone it was recorded in) is the day of the receipt, the day before or the
  /// day after. The nearest to the receipt's moment comes first: the same day before the
  /// neighbouring ones, then by the distance in time. Nothing goes to the network.
  ///
  /// An operation that already holds this very receipt (`recorded`) comes before everything:
  /// the receipt is not recorded twice and gives no time to another operation. An operation
  /// that holds another receipt is another purchase and is never offered.
  public static func propose(
    _ receipt: ReceiptQR, among all: [ReceiptCandidate], calendar: CalendarContext
  ) -> ReceiptProposal {
    if let holder = recorded(receipt, among: all) { return .alreadyRecorded(holder) }
    let candidates = all.filter { $0.receipt == nil }
    let moment = receipt.moment(in: calendar)
    let kind = receipt.operation.transactionKind
    let fitting =
      candidates
      .filter {
        $0.kind == kind && $0.currency == receipt.currency && $0.amountE4 == receipt.amountE4
      }
      .compactMap {
        candidate -> (candidate: ReceiptCandidate, apart: Int, distance: TimeInterval)? in
        let day = calendar.day(of: candidate.occurredAt, recordedIn: candidate.timeZoneId)
        let apart = abs(daysBetween(day, receipt.day, calendar))
        guard apart <= 1 else { return nil }
        return (candidate, apart, abs(candidate.occurredAt.timeIntervalSince(moment)))
      }
      .sorted {
        if $0.apart != $1.apart { return $0.apart < $1.apart }
        if $0.distance != $1.distance { return $0.distance < $1.distance }
        return $0.candidate.id.uuidString < $1.candidate.id.uuidString
      }
      .map(\.candidate)
    if let first = fitting.first {
      // The receipt's clock is the shop's: it is read in the zone the operation was recorded in.
      let zone = CalendarContext(timeZone: calendar.zone(recordedIn: first.timeZoneId))
      return .supplement(
        first, moment: receipt.moment(in: zone), others: Array(fitting.dropFirst()))
    }
    var draft = draft(for: receipt, calendar: calendar)
    draft.nearby =
      nearby(to: receipt, among: candidates, calendar: calendar)
      + prepaid(to: receipt, among: candidates, calendar: calendar)
    draft.similar = draft.nearby.map(\.candidate)
    draft.sameDay = sameDay(of: receipt, among: candidates, calendar: calendar)
    draft.splitParts = split(receipt.amountE4, among: draft.sameDay)
    draft.ofTheDay = ofTheDay(of: receipt, among: candidates, calendar: calendar)
    return .new(draft)
  }

  /// The operation that already holds the receipt: the same drive and document number (as
  /// numbers) and no other fiscal sign. A receipt without a key is never recorded; of several
  /// holders — two devices that read it apart — the earliest recorded comes first.
  public static func recorded(
    _ receipt: ReceiptQR, among candidates: [ReceiptCandidate]
  ) -> ReceiptCandidate? {
    guard let numbers = receipt.numbers else { return nil }
    return recorded(numbers: numbers, among: candidates)
  }

  /// The same for the bare numbers of a receipt (a link that names it without a sum).
  public static func recorded(
    numbers: ReceiptNumbers, among candidates: [ReceiptCandidate]
  ) -> ReceiptCandidate? {
    candidates
      .filter { $0.receipt.map { $0.isSameReceipt(as: numbers) } ?? false }
      .min {
        if $0.occurredAt != $1.occurredAt { return $0.occurredAt < $1.occurredAt }
        return $0.id.uuidString < $1.id.uuidString
      }
  }

  /// The largest difference of sums that still looks like the same purchase: 5 % of the receipt.
  static func tolerance(of receipt: AmountE4) -> Int64 {
    receipt.raw / 20
  }

  /// The longest distance between the moment of the receipt and the operation's.
  static let window: TimeInterval = 24 * 3_600

  /// The largest difference that is still a rounding to the rouble: 1 ₽.
  static let roundingE4: Int64 = 10_000

  /// Operations of the receipt's kind in roubles whose sum is within `tolerance` of the receipt
  /// (but not the same) and whose moment is within `window` of the receipt's; the nearest sum
  /// first, then the nearest moment. A suggestion only: the owner picks it.
  public static func similar(
    to receipt: ReceiptQR, among candidates: [ReceiptCandidate], calendar: CalendarContext
  ) -> [ReceiptCandidate] {
    nearby(to: receipt, among: candidates, calendar: calendar).map(\.candidate)
  }

  /// `similar` with the reason each operation is offered. The receipt carries the shop's clock,
  /// so it is read on the clock of the zone each operation was recorded in: a purchase of a
  /// trip is a few hours from its receipt there, however far apart the owner's own clock puts
  /// them.
  public static func nearby(
    to receipt: ReceiptQR, among candidates: [ReceiptCandidate], calendar: CalendarContext
  ) -> [ReceiptNearMatch] {
    let kind = receipt.operation.transactionKind
    let allowed = tolerance(of: receipt.amountE4)
    return
      candidates
      .filter { $0.kind == kind && $0.currency == receipt.currency && $0.receipt == nil }
      .compactMap { candidate -> (ReceiptNearMatch, Int64, TimeInterval)? in
        let difference = candidate.amountE4.raw - receipt.amountE4.raw
        let zone = CalendarContext(timeZone: calendar.zone(recordedIn: candidate.timeZoneId))
        let distance = abs(candidate.occurredAt.timeIntervalSince(receipt.moment(in: zone)))
        guard difference != 0, abs(difference) <= allowed, distance <= window else { return nil }
        let day = calendar.day(of: candidate.occurredAt, recordedIn: candidate.timeZoneId)
        let match = ReceiptNearMatch(
          candidate: candidate, sumDifferenceE4: difference,
          dayOffset: daysBetween(receipt.day, day, calendar))
        return (match, abs(difference), distance)
      }
      .sorted {
        if $0.1 != $1.1 { return $0.1 < $1.1 }
        if $0.2 != $1.2 { return $0.2 < $1.2 }
        return $0.0.candidate.id.uuidString < $1.0.candidate.id.uuidString
      }
      .map(\.0)
  }

  /// How far before the receipt's day a prepaid order may have been paid: two weeks. The money
  /// leaves at the order, the shop's clock in the receipt is the day of the assembly or the
  /// delivery (an assumption of the lane — the owner set no figure).
  public static let prepaidWindowDays = 14

  /// Operations of the receipt's kind and currency with the very sum of the receipt, written
  /// two to `prepaidWindowDays` days before its day: a delivery or a marketplace order paid when
  /// it was made. The ±1 day window of `propose` does not reach them. Shown as «similar» with
  /// the days apart in `dayOffset`; the nearest day first. Only a suggestion: the owner picks
  /// it, nothing is tied by itself.
  public static func prepaid(
    to receipt: ReceiptQR, among candidates: [ReceiptCandidate], calendar: CalendarContext
  ) -> [ReceiptNearMatch] {
    let kind = receipt.operation.transactionKind
    return
      candidates
      .filter {
        $0.kind == kind && $0.currency == receipt.currency && $0.receipt == nil
          && $0.amountE4 == receipt.amountE4
      }
      .compactMap { candidate -> ReceiptNearMatch? in
        let day = calendar.day(of: candidate.occurredAt, recordedIn: candidate.timeZoneId)
        let offset = daysBetween(receipt.day, day, calendar)
        guard offset <= -2, offset >= -prepaidWindowDays else { return nil }
        return ReceiptNearMatch(candidate: candidate, sumDifferenceE4: 0, dayOffset: offset)
      }
      .sorted {
        if $0.dayOffset != $1.dayOffset { return $0.dayOffset > $1.dayOffset }
        return $0.candidate.id.uuidString < $1.candidate.id.uuidString
      }
  }

  /// How many operations of the day are looked at for a split: the combinations stay few.
  static let sameDayLimit = 12

  /// The operations of the receipt's kind and currency with no receipt, recorded on the day of
  /// the receipt, each smaller than the receipt; the nearest to its moment first.
  public static func sameDay(
    of receipt: ReceiptQR, among candidates: [ReceiptCandidate], calendar: CalendarContext
  ) -> [ReceiptCandidate] {
    let moment = receipt.moment(in: calendar)
    let kind = receipt.operation.transactionKind
    return Array(
      candidates
        .filter {
          $0.kind == kind && $0.currency == receipt.currency && $0.receipt == nil
            && $0.amountE4.raw > 0 && $0.amountE4 < receipt.amountE4
            && calendar.day(of: $0.occurredAt, recordedIn: $0.timeZoneId) == receipt.day
        }
        .sorted {
          let left = abs($0.occurredAt.timeIntervalSince(moment))
          let right = abs($1.occurredAt.timeIntervalSince(moment))
          return left != right ? left < right : $0.id.uuidString < $1.id.uuidString
        }
        .prefix(sameDayLimit))
  }

  /// How many operations of the day are listed to tick: the list stays readable.
  public static let ofTheDayLimit = 12

  /// The operations of the receipt's kind with no receipt whose own day (in the zone each was
  /// recorded in) is the receipt's day, whatever their sum and currency — a purchase paid in
  /// two ways, or written in another currency, is still this receipt; nearest to the receipt's
  /// moment first.
  public static func ofTheDay(
    of receipt: ReceiptQR, among candidates: [ReceiptCandidate], calendar: CalendarContext
  ) -> [ReceiptCandidate] {
    let moment = receipt.moment(in: calendar)
    let kind = receipt.operation.transactionKind
    return Array(
      candidates
        .filter {
          $0.kind == kind && $0.receipt == nil
            && calendar.day(of: $0.occurredAt, recordedIn: $0.timeZoneId) == receipt.day
        }
        .sorted {
          let left = abs($0.occurredAt.timeIntervalSince(moment))
          let right = abs($1.occurredAt.timeIntervalSince(moment))
          return left != right ? left < right : $0.id.uuidString < $1.id.uuidString
        }
        .prefix(ofTheDayLimit))
  }

  /// What `chosen` add up to against the receipt. Only operations of the receipt's currency
  /// are summed; one of another currency leaves the total unsaid.
  public static func cover(_ receipt: ReceiptQR, by chosen: [ReceiptCandidate]) -> ReceiptCover {
    guard !chosen.isEmpty, chosen.allSatisfy({ $0.currency == receipt.currency }) else {
      return ReceiptCover(count: chosen.count, totalE4: nil, differenceE4: nil)
    }
    var total = AmountE4.zero
    for candidate in chosen {
      guard let next = total.adding(candidate.amountE4) else {
        return ReceiptCover(count: chosen.count, totalE4: nil, differenceE4: nil)
      }
      total = next
    }
    let (difference, overflow) = total.raw.subtractingReportingOverflow(receipt.amountE4.raw)
    return ReceiptCover(
      count: chosen.count, totalE4: total,
      differenceE4: overflow ? nil : difference)
  }

  /// The fewest of `parts` (two to four) whose sums add up to `total` exactly, in the order they
  /// are given; empty when none do.
  public static func split(_ total: AmountE4, among parts: [ReceiptCandidate]) -> [ReceiptCandidate]
  {
    guard parts.count >= 2 else { return [] }
    func search(
      from start: Int, left: Int64, need: Int, chosen: [Int]
    ) -> [Int]? {
      if need == 0 { return left == 0 ? chosen : nil }
      guard start < parts.count else { return nil }
      for index in start..<parts.count {
        let raw = parts[index].amountE4.raw
        guard raw <= left else { continue }
        if let found = search(
          from: index + 1, left: left - raw, need: need - 1, chosen: chosen + [index])
        {
          return found
        }
      }
      return nil
    }
    for size in 2...min(4, parts.count) {
      if let found = search(from: 0, left: total.raw, need: size, chosen: []) {
        return found.map { parts[$0] }
      }
    }
    return []
  }

  /// A new operation with the sum, the day and the time of the receipt, on the clock of `calendar`.
  public static func draft(for receipt: ReceiptQR, calendar: CalendarContext) -> ReceiptDraft {
    ReceiptDraft(
      kind: receipt.operation.transactionKind, currency: receipt.currency,
      amountE4: receipt.amountE4,
      moment: receipt.moment(in: calendar), day: receipt.day, time: receipt.time)
  }

  private static func daysBetween(
    _ from: DateOnly, _ to: DateOnly, _ calendar: CalendarContext
  )
    -> Int
  {
    let start = calendar.startOfDay(from)
    let end = calendar.startOfDay(to)
    // Rounded: a day with the clocks moved is 23 or 25 hours long.
    return Int((end.timeIntervalSince(start) / 86_400).rounded())
  }
}
