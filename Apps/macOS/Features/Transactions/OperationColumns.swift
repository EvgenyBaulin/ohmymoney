import Foundation

/// A column of the table of «Операции». The raw value is what `OperationColumnLayout` keeps in
/// `UserDefaults`: it is never renamed.
///
/// The order of the cases is the standard order of the table, as the design draws it: the
/// description, the category, the account, the time and the amount; the other columns follow,
/// hidden until the owner shows them.
enum OperationColumn: String, CaseIterable, Identifiable, Hashable, Sendable {
  case description
  case category
  case account
  case time
  case amount
  case place
  case forWhom
  case quality
  case cashback
  case note
  case event
  /// The merchant category code the bank gave the shop, four digits.
  case mcc

  var id: String { rawValue }

  /// The key of its title in the «Transactions» table of strings.
  var titleKey: String {
    switch self {
    case .account: "transactions.column.paymentMethod"
    default: "transactions.column.\(rawValue)"
    }
  }

  /// The description and the amount name the row: they are always shown.
  var canBeHidden: Bool { self != .description && self != .amount }

  /// Shown until the owner says otherwise: the five columns of the design.
  var shownByDefault: Bool {
    switch self {
    case .description, .category, .account, .time, .amount: true
    default: false
    }
  }

  /// The narrowest a column may be: what its fixed text needs (`TransactionColumnWidths`).
  var minimumWidth: Int {
    switch self {
    case .time: 64
    case .amount: 104
    case .description: 120
    // A category and an account are read by their names: squeezed to the old 80 and 60 pt
    // they showed «Повсе…» beside the open editor.
    case .category: 140
    case .account: 130
    default: 60
    }
  }

  /// The width a column starts with: the five of the design as wide as it draws them at
  /// 1440 pt (`OperationsMetrics`), the description taking the rest of the card.
  var standardWidth: Int {
    switch self {
    case .time: Int(OperationsMetrics.timeWidth)
    case .description: 582
    case .amount: Int(OperationsMetrics.amountWidth)
    case .category: Int(OperationsMetrics.categoryWidth)
    case .account: Int(OperationsMetrics.accountWidth)
    case .place: 90
    case .forWhom: 80
    case .quality: 80
    case .cashback: 80
    case .note: 140
    case .event: 90
    case .mcc: 60
    }
  }

  /// The widest the owner can make it in «Настроить столбцы…».
  var maximumWidth: Int {
    switch self {
    case .time: 96
    case .amount, .quality, .cashback: 200
    case .description, .note: 600
    default: 400
    }
  }

  /// The name in the header of the table, in capitals as the design writes it: «ОПИСАНИЕ».
  @MainActor
  func headerTitle(language: AppLanguage) -> String {
    language(titleKey, table: "Transactions").uppercased(with: language.locale)
  }

  /// Amounts line up on the right.
  var isNumeric: Bool { self == .amount || self == .cashback }
}

/// Which columns of «Операции» are shown, in which order and how wide: a setting of this Mac,
/// kept in `UserDefaults` under `storageKey` as one line of text — never in the database or an
/// archive. «Настроить столбцы…» edits it; «Сбросить к настройкам по умолчанию» brings back
/// `standard`.
///
/// The text lists every column in its order, separated by commas; a hidden one starts with «-»
/// and a width the owner chose follows a colon: `time,description:220,amount,-event:90`. Reading
/// it, an unknown name is dropped, a repeated one keeps its first place, a column not named comes
/// at its standard place in the order and with its standard visibility, and a width is kept inside
/// the column's bounds. The description and the amount are never hidden.
struct OperationColumnLayout: Hashable, Sendable {
  static let storageKey = "operations.columns"

  private(set) var order: [OperationColumn]
  private(set) var hidden: Set<OperationColumn>
  private(set) var widths: [OperationColumn: Int]

  static let standard = OperationColumnLayout(
    order: OperationColumn.allCases,
    hidden: Set(OperationColumn.allCases.filter { !$0.shownByDefault }), widths: [:])

  private init(
    order: [OperationColumn], hidden: Set<OperationColumn>, widths: [OperationColumn: Int]
  ) {
    self.order = order
    self.hidden = hidden
    self.widths = widths
  }

  /// The layout kept as text; nothing, or a text naming nothing known, is `standard`.
  init(storage: String?) {
    var order: [OperationColumn] = []
    var hidden: Set<OperationColumn> = []
    var widths: [OperationColumn: Int] = [:]
    var named: Set<OperationColumn> = []
    for item in (storage ?? "").split(separator: ",") {
      var word = item.trimmingCharacters(in: .whitespaces)
      let hides = word.hasPrefix("-")
      if hides { word.removeFirst() }
      let pieces = word.split(separator: ":", maxSplits: 1).map(String.init)
      guard let name = pieces.first, let column = OperationColumn(rawValue: name),
        named.insert(column).inserted
      else { continue }
      order.append(column)
      if hides, column.canBeHidden { hidden.insert(column) }
      if pieces.count == 2, let width = Int(pieces[1]) {
        widths[column] = Self.clamped(width, column)
      }
    }
    // A column the text does not name — one added after the text was written — takes its
    // standard place: after the columns that stand before it in the standard order.
    for column in OperationColumn.allCases where !named.contains(column) {
      let before = OperationColumn.allCases.prefix { $0 != column }
      let index = order.lastIndex { before.contains($0) }.map { $0 + 1 } ?? 0
      order.insert(column, at: index)
      if !column.shownByDefault { hidden.insert(column) }
    }
    self.init(order: order, hidden: hidden, widths: widths)
  }

  /// The text kept in `UserDefaults`.
  var storage: String {
    order.map { column in
      let name = (hidden.contains(column) ? "-" : "") + column.rawValue
      return widths[column].map { "\(name):\($0)" } ?? name
    }
    .joined(separator: ",")
  }

  /// The columns the table shows, in their order.
  var visible: [OperationColumn] { order.filter { !hidden.contains($0) } }

  func isShown(_ column: OperationColumn) -> Bool { !hidden.contains(column) }

  /// The width the column is laid out with: the owner's, or its standard one.
  func width(of column: OperationColumn) -> Int {
    widths[column] ?? column.standardWidth
  }

  /// What a table spends beside its columns' widths: the cell insets and spacing of each column
  /// (measured: 100 pt for the five default ones).
  static func tableInsets(of columns: Int) -> Int { 20 * columns }

  /// The layout laid out for a card `room` points wide, table insets included (question 82 А
  /// with its note of 15.11). Columns are squeezed to their minimums (`fitted(toWidth:)`), never
  /// below: a category squeezed to 24 pt read «По…». If even the minimums do not fit — beside the
  /// editor column in windows of 1 000 and 1 120 pt —, the optional columns go, from the last in
  /// the order to the first and the time last, until they do. The description and the amount
  /// always stay. The stored layout is untouched.
  func fitted(toRoom room: Int, step: Int = 1) -> OperationColumnLayout {
    var layout = self
    func narrowest(_ layout: OperationColumnLayout) -> Int {
      layout.visible.reduce(0) { $0 + $1.minimumWidth }
        + Self.tableInsets(of: layout.visible.count)
    }
    let droppable = visible.filter { $0.canBeHidden }
    let order = droppable.filter { $0 != .time }.reversed() + droppable.filter { $0 == .time }
    for column in order where narrowest(layout) > room {
      layout.hidden.insert(column)
    }
    // The widths follow the room in `step`s (never below the minimums), so that a window edge
    // being dragged does not change them on every point.
    let columns = max(0, room - Self.tableInsets(of: layout.visible.count))
    return layout.fitted(toWidth: columns / max(1, step) * max(1, step))
  }

  /// A temporary fit may truncate text below the minimum permitted in saved preferences.
  func minimumWidth(of column: OperationColumn) -> Int {
    min(column.minimumWidth, width(of: column))
  }

  /// The same layout with its widths squeezed to fit `available` points, for a window too narrow
  /// for the widths the owner or the design chose: the description gives way first (down to its
  /// minimum), then the other columns share what is left, each in proportion to the room it has
  /// above its own minimum. Time and amount keep what their fixed text needs. A table whose
  /// minimums alone are wider than `available` stays at those minimums and scrolls. The stored
  /// layout is untouched; this is only what the table is laid out with.
  func fitted(toWidth available: Int) -> OperationColumnLayout {
    let columns = visible
    let total = columns.reduce(0) { $0 + width(of: $1) }
    var excess = total - available
    guard excess > 0 else { return self }
    var fitted = widths
    for column in columns { fitted[column] = width(of: column) }
    if let description = columns.first(where: { $0 == .description }) {
      let give = min(excess, max(0, width(of: description) - description.minimumWidth))
      fitted[description] = width(of: description) - give
      excess -= give
    }
    if excess > 0 {
      let others = columns.filter { $0 != .description }
      let room = others.reduce(0) { $0 + max(0, width(of: $1) - $1.minimumWidth) }
      if room > 0 {
        let take = min(excess, room)
        var taken = 0
        for column in others {
          let spare = max(0, width(of: column) - column.minimumWidth)
          let share = take * spare / room
          fitted[column] = width(of: column) - share
          taken += share
        }
        // Whole points left over by the division come off the widest spare, one each.
        var rest = take - taken
        for column in others.sorted(by: { width(of: $0) > width(of: $1) }) where rest > 0 {
          if let current = fitted[column], current > column.minimumWidth {
            fitted[column] = current - 1
            rest -= 1
          }
        }
      }
    }
    return OperationColumnLayout(order: order, hidden: hidden, widths: fitted)
  }

  /// Shows or hides a column; the description and the amount stay.
  mutating func setShown(_ shown: Bool, _ column: OperationColumn) {
    if shown {
      hidden.remove(column)
    } else if column.canBeHidden {
      hidden.insert(column)
    }
  }

  /// A width for the column, kept inside its bounds.
  mutating func setWidth(_ width: Int, of column: OperationColumn) {
    widths[column] = Self.clamped(width, column)
  }

  /// Moves a column one place up (`offset` −1) or down (+1); at either end nothing moves.
  mutating func move(_ column: OperationColumn, by offset: Int) {
    guard let index = order.firstIndex(of: column) else { return }
    let target = index + offset
    guard order.indices.contains(target) else { return }
    order.swapAt(index, target)
  }

  /// A drag in the list of «Настроить столбцы…».
  mutating func move(fromOffsets source: IndexSet, toOffset destination: Int) {
    let moving = source.sorted().compactMap { order.indices.contains($0) ? order[$0] : nil }
    guard !moving.isEmpty else { return }
    let before = order.prefix(min(max(destination, 0), order.count)).filter {
      !moving.contains($0)
    }.count
    var rest = order.filter { !moving.contains($0) }
    rest.insert(contentsOf: moving, at: before)
    order = rest
  }

  private static func clamped(_ width: Int, _ column: OperationColumn) -> Int {
    min(max(width, column.minimumWidth), column.maximumWidth)
  }
}
