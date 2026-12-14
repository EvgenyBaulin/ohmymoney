import AppCore
import Foundation
import Observation

/// The sections of the settings, in the order of the sidebar, as System Settings lists its own:
/// a name, a symbol, and the settings each holds — the index the search field reads.
enum SettingsSection: String, CaseIterable, Hashable, Sendable {
  case general
  case appearance
  case currencies
  case accounts
  case categories
  case references
  case entry
  case categoryHints
  case templates
  case planning
  case rules
  case attachments
  case purchases
  case privacy
  case backups

  /// The name of the section, a key of the Settings table.
  var titleKey: String {
    switch self {
    case .general: "settings.tab.general"
    case .appearance: "settings.tab.appearance"
    case .currencies: "settings.tab.currencies"
    case .accounts: "settings.tab.accounts"
    case .categories: "settings.tab.categories"
    case .references: "settings.tab.references"
    case .entry: "settings.tab.entry"
    case .templates: "settings.templates"
    case .planning: "settings.tab.planning"
    case .rules: "settings.tab.rules"
    case .attachments: "settings.tab.attachments"
    case .purchases: "settings.tab.purchases"
    case .privacy: "settings.tab.privacy"
    case .categoryHints: "settings.tab.categoryHints"
    case .backups: "settings.tab.backups"
    }
  }

  /// The line symbol of the section (`tileSymbol`).
  var symbol: String { tileSymbol }

  /// The groups of the phone's list of settings, as drawn: what the books are, how they are
  /// entered, and the rest. Every section stands in one group, once.
  static let phoneGroups: [[SettingsSection]] = [
    [.general, .appearance, .currencies, .accounts],
    [.categories, .references, .entry, .categoryHints, .templates],
    [.planning, .rules, .attachments, .purchases, .privacy, .backups],
  ]

  /// Spotlight, the notifications and the bank messages, in «Приватность» on the Mac only.
  private static var macCaptions: [SettingsCaption] {
    #if os(macOS)
      [
        .macFeatures("mac.settings.title"), .macFeatures("mac.settings.spotlight"),
        .macFeatures("mac.settings.payments"), .macFeatures("mac.settings.limits"),
        .macFeatures("mac.settings.summaries"), .macFeatures("mac.settings.privacy"),
        .macFeatures("mac.settings.evening"), .autoEntry("autoEntry.settings.title"),
        .autoEntry("autoEntry.settings.mode"),
      ]
    #else
      []
    #endif
  }

  /// The captions of the settings the section holds, as keys of the catalogs: what a search
  /// finds a section by besides its name. A caption added to a section is added here, so the
  /// search finds it (`SettingsSearchTests` checks every key has words in both languages).
  var index: [SettingsCaption] {
    switch self {
    case .general:
      [
        .settings("settings.language"), .settings("settings.numbers"),
        .settings("settings.starter"),
        .settings("settings.tips.off"), .settings("settings.privacy"),
        .settings("settings.privacy.hideAmounts"), .settings("settings.privacy.lock"),
        .settings("settings.privacy.idle"), .settings("settings.privacy.password"),
        .settings("settings.events.automatic"), .settings("settings.forWhomLabels"),
        .settings("settings.forWhom.people"), .settings("settings.updates"),
        .settings("settings.updates.automatic"), .settings("report.title"),
      ] + (CloudKitSync.isCompiledIn ? [.sync("sync.cloudKit.enabled")] : [])
    case .appearance:
      [
        .settings("settings.appearance.scheme"), .settings("settings.appearance.accent"),
        .settings("settings.appearance.fontSize"), .settings("settings.appearance.currencyStyle"),
        .settings("settings.tiles"),
      ]
    case .currencies:
      [
        .settings("settings.currencies.default"), .settings("settings.currencies.enabled"),
        .settings("currencies.custom"), .settings("currencies.custom.add"),
        .settings("currencies.custom.rates"),
      ]
    case .accounts:
      [
        .accounts("accounts.section.banks"), .accounts("accounts.section.accounts"),
        .accounts("accounts.section.groups"), .accounts("accounts.newBank"),
        .accounts("accounts.newAccount"), .accounts("accounts.newGroup"),
        .accounts("card.cashback"), .accounts("accounts.section.archive"),
        .accounts("account.mainCard"), .accounts("account.credit.title"),
        .settings("accounts.creditTerms"), .imports("import.settings.title"),
        .imports("import.settings.load"), .imports("import.identity.open"),
        .imports("import.history.undo"),
      ]
    case .categories:
      [
        .settings("categories.essential"), .settings("categories.cashback"),
        .settings("categories.limit.rollover"), .settings("categories.showArchived"),
        .settings("categories.tax"), .incomeSavings("income.basket.menu"),
        .settings("categories.appearance.suggest"),
      ]
    case .references:
      [.settings("settings.people"), .settings("settings.places"), .settings("settings.events")]
    case .entry:
      [
        .settings("settings.entry.style"), .settings("settings.entry.chips"),
        .settings("settings.entry.historyHints"), .settings("settings.entry.appleHints"),
        .settings("settings.entry.order"),
        .overview("overview.small.field.title"), .settingsAccounts("settings.entry.mainAccount"),
        .settingsAccounts("settings.entry.defaultCurrency"),
        .settingsAccounts("settings.entry.firstPurchase"),
      ]
    case .templates:
      [.settings("templates.showArchive")]
    case .planning:
      [
        .settings("settings.planning.screen"), .settings("settings.planning.limits"),
        .settings("settings.planning.limitsTopN"), .settings("settings.planning.listLength"),
        .settings("settings.planning.includesGoals"), .settings("settings.planning.goalValuation"),
        .settings("settings.planning.reserve"), .settings("settings.planning.reserveEvents"),
        .settings("settings.planning.cushion"), .settings("settings.planning.cushionOut"),
        .settings("settings.planning.reconciliation"), .settings("settings.planning.savings"),
        .settings("settings.anomalies"), .settings("settings.anomalies.sensitivity"),
        .settings("settings.selfEmployed"), .settings("settings.selfEmployed.enabled"),
        .settings("settings.selfEmployed.deductionLeft"),
        .settings("settings.selfEmployed.taxAccount"),
        .settings("settings.selfEmployed.reference"), .settings("settings.allocation"),
        .settings("settings.allocation.rules"), .settings("settings.hints"),
        .settings("settings.hints.burnout"), .settings("settings.hints.creditHistory"),
        .spending("spending.settings.title"), .spending("spending.settings.weekend"),
        .spending("spending.settings.hours.enabled"),
        .incomeSavings("income.settings.title"), .incomeSavings("income.settings.needs"),
        .incomeSavings("income.settings.wants"), .incomeSavings("income.settings.earningsOnly"),
        .incomeSavings("income.settings.trendNudge"),
        .summaries("summaries.settings.title"), .summaries("summaries.settings.week"),
        .summaries("summaries.settings.month"), .summaries("summaries.settings.year"),
        .summaries("summaries.settings.open"),
        .habits("settings.habits.title"), .habits("settings.habits.missedAfter"),
        .habits("settings.habits.evening"), .habits("settings.habits.eveningHour"),
        .habits("settings.habits.beginner"),
      ]
    case .rules:
      [
        .rules("rules.title"), .rules("rules.new"), .rules("rules.backfill"),
        .rules("tags.title"), .rules("tags.rename"), .rules("tags.merge"),
        .rules("tags.archive"), .rules("tags.delete"), .rules("exchange.title"),
        .rules("exchange.export"), .rules("exchange.open"),
      ]
    case .attachments:
      [
        .attachments("att.settings.title"), .attachments("att.settings.keepReceipts"),
        .attachments("att.settings.mirror"), .attachments("att.settings.archive"),
        .attachments("att.settings.trashWord"), .attachments("att.settings.openTrash"),
        .attachments("att.trash.title"),
      ]
    case .purchases:
      [
        .purchases("purchases.settings.title"), .purchases("purchases.settings.pause"),
        .purchases("purchases.settings.pausePercent"), .purchases("purchases.settings.regret"),
        .purchases("purchases.settings.askAfter"), .purchases("purchases.settings.mileage"),
      ]
    case .privacy:
      [
        .privacyExport("privacy.settings.autoHide"), .privacyExport("privacy.settings.readOnly"),
        .privacyExport("privacy.settings.lock"), .privacyExport("privacy.settings.journal"),
        .privacyExport("privacy.settings.storage"), .privacyExport("privacy.settings.exportCopy"),
        .privacyExport("privacy.settings.demo"), .privacyExport("privacy.journal.keep"),
        .privacyExport("privacy.journal.clear"), .privacyExport("privacy.copy.title"),
      ] + Self.macCaptions
    case .categoryHints:
      [
        .settings("settings.categoryHints.title"), .analytics("analytics.block.modelCategories"),
        .analytics("analytics.block.modelForecast"),
        .settings("settings.categoryHints.accuracy"),
        .settings("settings.categoryHints.macroF1"), .settings("settings.categoryHints.coverage"),
        .settings("settings.categoryHints.examples"),
      ]
    case .backups:
      [
        .settings("settings.backups.folder"), .settings("settings.backups.choose"),
        .settings("integrity.heading"), .settings("integrity.check"),
        .settings("backups.space.freeUp"), .settings("backups.beforeUpdate.deleteOld"),
      ]
    }
  }
}

/// A caption of a setting: its key and the catalog it is in.
struct SettingsCaption: Hashable, Sendable {
  let key: String
  let table: String

  static func settings(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Settings")
  }

  static func accounts(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Accounts")
  }

  static func settingsAccounts(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "SettingsAccounts")
  }

  static func sync(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Sync")
  }

  static func analytics(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Analytics")
  }

  static func spending(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Spending")
  }

  static func rules(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Rules")
  }

  static func overview(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Overview")
  }

  static func imports(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Import")
  }

  static func summaries(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Summaries")
  }

  static func macFeatures(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "MacFeatures")
  }

  static func autoEntry(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "AutoEntry")
  }

  static func attachments(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Attachments")
  }

  static func purchases(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Purchases")
  }

  static func privacyExport(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "PrivacyExport")
  }

  static func incomeSavings(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "IncomeSavings")
  }

  static func habits(_ key: String) -> SettingsCaption {
    SettingsCaption(key: key, table: "Habits")
  }
}

/// The search of the settings: a section is found by its name or by the caption of a setting
/// it holds, in Russian or in English whatever the language of the interface — a setting
/// remembered in one language is found while the app speaks the other.
enum SettingsSearch {
  /// What the sidebar shows for a query: each section found, with the captions that matched —
  /// none when the name of the section did.
  struct Found: Equatable {
    let section: SettingsSection
    let captions: [SettingsCaption]
  }

  /// The words of a key in one language: `code` is «ru» or «en».
  typealias Words = (_ caption: SettingsCaption, _ code: String) -> String

  /// The two languages of the interface.
  static let languages = ["ru", "en"]

  /// The sections and settings `query` finds, in the order of the sidebar. An empty query (or
  /// one of spaces) finds every section, with no captions.
  static func find(_ query: String, words: Words) -> [Found] {
    let wanted = fold(query)
    guard !wanted.isEmpty else {
      return SettingsSection.allCases.map { Found(section: $0, captions: []) }
    }
    return SettingsSection.allCases.compactMap { section in
      let title = SettingsCaption.settings(section.titleKey)
      let byName = languages.contains { fold(words(title, $0)).contains(wanted) }
      let captions = section.index.filter { caption in
        languages.contains { fold(words(caption, $0)).contains(wanted) }
      }
      guard byName || !captions.isEmpty else { return nil }
      return Found(section: section, captions: captions)
    }
  }

  /// Text as the search compares it: no case, no accents, «ё» as «е», the guillemets and the
  /// ellipsis of the captions left out, the spaces around trimmed.
  static func fold(_ text: String) -> String {
    text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
      .replacingOccurrences(of: "ё", with: "е")
      .filter { !"«»“”\"…".contains($0) }
      .trimmingCharacters(in: .whitespaces)
  }

  /// The words of the app's catalogs, read from the `.lproj` of each language — not the
  /// language of the interface alone.
  @MainActor
  static func catalogWords() -> Words {
    var bundles: [String: Bundle] = [:]
    for code in languages {
      if let path = Bundle.main.path(forResource: code, ofType: "lproj"),
        let bundle = Bundle(path: path)
      {
        bundles[code] = bundle
      }
    }
    return { caption, code in
      (bundles[code] ?? .main).localizedString(forKey: caption.key, value: "", table: caption.table)
    }
  }
}

/// Which section the settings show, kept while the app runs: the window opens on the section
/// it was left on, and «Справка» or a test can open one.
@MainActor
@Observable
final class SettingsNavigation {
  static let shared = SettingsNavigation()

  var section: SettingsSection = .general
  var query = ""
}
