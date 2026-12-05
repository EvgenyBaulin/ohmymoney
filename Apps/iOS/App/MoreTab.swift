import AppCore
import SwiftUI
import UniformTypeIdentifiers

/// How the folder for copies stands, said in one word each — what the settings print and what
/// a test reads.
enum FolderStatus: Equatable {
  /// The demo writes nothing outside its own folder, so there is nothing to choose.
  case demoWritesNothing
  case notChosen
  /// Chosen, and the bookmark opens: the copies go there.
  case ready(name: String)
  /// Chosen once, but the bookmark no longer opens (renamed, moved, gone): choose it again.
  case lost

  static func of(
    profile: DataProfile, isStored: Bool, mirror: URL?, unavailable: Bool
  ) -> FolderStatus {
    guard profile == .real else { return .demoWritesNothing }
    if let mirror { return .ready(name: mirror.lastPathComponent) }
    if unavailable { return .lost }
    return isStored ? .lost : .notChosen
  }
}

/// Exact phone geometry keeps the menu aligned with the supplied design.
enum MoreTabMetrics {
  static let sideMargin: CGFloat = 16  // Figma 6:116312
  static let blockGap: CGFloat = 12  // Figma 6:116312
  static let searchHeight: CGFloat = 36  // Figma 6:116313
  static let searchRadius: CGFloat = 10  // Figma 6:116313
  static let searchPadding: CGFloat = 12  // Figma 6:116313
  static let searchGap: CGFloat = 8  // Figma 6:116313
  static let iconSize: CGFloat = 18  // Figma 6:116319
  static let searchIconSize: CGFloat = 18  // Figma 6:116313
  static let titleSize: CGFloat = 15  // Figma 6:116319
  static let searchTextSize: CGFloat = 15  // Figma 6:116313
  static let cardRadius: CGFloat = 22  // Figma 6:116318, 6:116409
  static let borderWidth: CGFloat = 1  // Figma 6:116318, 6:116409
  static let rowHeight: CGFloat = 44  // Figma 6:116319
  static let rowPadding: CGFloat = 12  // Figma 6:116319
  static let rowGap: CGFloat = 12  // Figma 6:116319
  static let tileSize: CGFloat = 30  // Figma 6:116319
  static let tileRadius: CGFloat = 8  // Figma 6:116319
  static let stateSize: CGFloat = 13  // Figma 6:116319
  static let badgeHeight: CGFloat = 20  // Figma 6:116405
  static let badgeMinWidth: CGFloat = 22  // Figma 6:116405
  static let badgePadding: CGFloat = 7  // Figma 6:116405
  static let badgeTextSize: CGFloat = 12  // Figma 6:116405
  static let chevronSize: CGFloat = 16  // Figma 6:116319
  static let separatorHeight: CGFloat = 1  // Figma 6:116327
  static let separatorInset: CGFloat = 54  // Figma 6:116327
}

/// «Ещё»: the sections that did not fit into a tab (Debts, Calendar, Capital), the tools the
/// Mac keeps in its toolbar (reconciliation, trip, Analytics, Reports), the guide, the set of
/// data, the folder for copies, privacy, and the settings of the shared screens.
struct MoreTab: View {
  let deps: AppDependencies
  let session: AppSession
  let lock: AppLock
  let router: PhoneRouter
  let actions: OperationActions
  /// The sections the bar carries: «Ещё» lists the rest.
  var layout: NavLayout = NavLayout.make(width: 0, isPad: false)
  /// The four sections of the phone bar, edited here.
  @Binding var phoneTabs: [NavItem]
  var entry: () -> AnyView = { AnyView(EmptyView()) }

  @State private var query = ""
  @State private var editsTabs = false
  @FocusState private var searchFocused: Bool

  private var environment: AppEnvironment { deps.environment }
  private func t(_ key: String) -> String { environment.language(key, table: "Phone") }
  private func n(_ key: String) -> String { environment.language(key, table: "Navigation") }

  private var isSearching: Bool {
    !query.trimmingCharacters(in: .whitespaces).isEmpty
  }

  @Environment(\.appTheme) private var theme

  private var searchField: some View {
    HStack(spacing: MoreTabMetrics.searchGap) {
      Image("MoreSearch").renderingMode(.template).resizable()
        .frame(width: MoreTabMetrics.searchIconSize, height: MoreTabMetrics.searchIconSize)
        .accessibilityHidden(true)
      TextField(
        "", text: $query,
        prompt: Text(verbatim: n("nav.more.search")).foregroundStyle(theme.contentSecondary)
      )
      .appFont(.system(size: MoreTabMetrics.searchTextSize))
      .foregroundStyle(theme.contentPrimary)
      .textInputAutocapitalization(.never)
      .autocorrectionDisabled()
      .focused($searchFocused)
      .accessibilityIdentifier("more.search")
    }
    .foregroundStyle(theme.contentSecondary)
    .padding(.horizontal, MoreTabMetrics.searchPadding)
    .frame(height: MoreTabMetrics.searchHeight)
    .background(theme.fillNeutral, in: .rect(cornerRadius: MoreTabMetrics.searchRadius))
    // The visual field stays 36 pt while its control receives a full row hit area.
    .frame(minHeight: MoreTabMetrics.rowHeight)
    .contentShape(Rectangle())
    .onTapGesture { searchFocused = true }
  }

  private func card(_ rows: [MoreRow]) -> some View {
    VStack(spacing: 0) {
      ForEach(rows) { row in
        rowView(row).buttonStyle(.plain)
        if row.id != rows.last?.id {
          theme.borderHairline.frame(height: MoreTabMetrics.separatorHeight)
            .padding(.leading, MoreTabMetrics.separatorInset)
        }
      }
    }
    .background(theme.surfaceCard, in: .rect(cornerRadius: MoreTabMetrics.cardRadius))
    .clipShape(.rect(cornerRadius: MoreTabMetrics.cardRadius))
    .overlay {
      RoundedRectangle(cornerRadius: MoreTabMetrics.cardRadius)
        .strokeBorder(theme.borderHairline, lineWidth: MoreTabMetrics.borderWidth)
    }
  }

  var body: some View {
    @Bindable var router = router
    NavigationStack(path: $router.morePath) {
      VStack(spacing: 0) {
        PhoneScreenHeader(title: t("phone.tab.more")) {
          HStack(spacing: MoreTabMetrics.blockGap) {
            PhoneActionsMenu(deps: deps, router: router)
            if layout.placement == .bottom {
              PhoneHeaderTextButton(
                title: n("nav.more.edit"), identifier: "more.edit"
              ) { editsTabs = true }
            }
          }
        }
        List {
          searchField
            .listRowInsets(
              EdgeInsets(
                top: 0, leading: MoreTabMetrics.sideMargin, bottom: 0,
                trailing: MoreTabMetrics.sideMargin)
            )
            .listRowSeparator(.hidden)
            .listRowBackground(theme.surfaceBackground)
          let rows = visibleRows
          if rows.sections.isEmpty && rows.app.isEmpty && isSearching {
            Text(verbatim: n("nav.more.noResults")).secondaryInk()
          }
          if !rows.sections.isEmpty {
            card(rows.sections)
              .listRowInsets(
                EdgeInsets(
                  top: 0, leading: MoreTabMetrics.sideMargin, bottom: 0,
                  trailing: MoreTabMetrics.sideMargin)
              )
              .listRowSeparator(.hidden)
              .listRowBackground(theme.surfaceBackground)
          }
          if !rows.app.isEmpty {
            card(rows.app)
              .listRowInsets(
                EdgeInsets(
                  top: 0, leading: MoreTabMetrics.sideMargin, bottom: 0,
                  trailing: MoreTabMetrics.sideMargin)
              )
              .listRowSeparator(.hidden)
              .listRowBackground(theme.surfaceBackground)
          }
          if !isSearching {
            MoreExtrasSections(deps: deps, session: session, lock: lock)
          }
        }
        .listStyle(.plain)
        .listRowSpacing(MoreTabMetrics.blockGap)
        // The rows draw the design's chevron themselves; the system one would stand beside it.
        .navigationLinkIndicatorVisibility(.hidden)
        .scrollContentBackground(.hidden)
        .background(theme.surfaceBackground)
      }
      .modifier(PhoneBarRoom())
      .toolbarVisibility(.hidden, for: .navigationBar)
      .sheet(isPresented: $editsTabs) {
        PhoneTabsEditor(deps: deps, tabs: $phoneTabs)
      }
      .navigationDestination(for: MoreDestination.self) { destination in
        MoreDestinationScreen(
          deps: deps, router: router, actions: actions, destination: destination
        ) { entry() }
        .appDependencies(deps)
      }
    }
  }

  // MARK: Sections and tools

  private var menu: MoreMenu {
    MoreMenu.make(
      more: layout.more, tripIsOn: environment.tripEntryDefaults != nil,
      hasConflicts: !(environment.sync?.conflicts.isEmpty ?? true)
    )
    .filtered(by: query, title: title(of:))
  }

  private var visibleRows: MoreMenu { menu }

  private func title(of row: MoreRow) -> String {
    switch row {
    case .section(let item):
      environment.language(item.titleKey, table: item.titleTable ?? "Common")
    case .summaries: environment.language("summaries.title", table: "Summaries")
    case .purchases: environment.language("section.purchases")
    case .whatIf: environment.language("window.whatIf")
    case .trip: n("nav.more.trip")
    case .reconcile: environment.language("action.reconcile")
    case .settings: environment.language("settings.title", table: "Settings")
    case .conflicts: environment.language("sync.conflicts.title", table: "Sync")
    case .tour: environment.language("guide.menu.tour", table: "Guide")
    case .whatsNew: environment.language("guide.menu.whatsNew", table: "Guide")
    case .problemReport: environment.language("report.title", table: "Settings")
    }
  }

  private func asset(for row: MoreRow) -> String? {
    switch row {
    case .section(.calendar): "MoreCalendar"
    case .section(.capital): "MoreCapital"
    case .section(.debts): "MoreDebts"
    case .section(.analytics): "MoreChart"
    case .section(.reports): "MoreReport"
    case .section(.goals): "MoreGoal"
    case .trip: "MoreTrip"
    case .whatIf: "MoreWhatIf"
    case .conflicts: "MoreAlert"
    case .settings: "MoreGear"
    case .tour: "MoreGuide"
    case .whatsNew: "MoreNews"
    case .problemReport: "MoreFlag"
    default: nil
    }
  }

  private func rowLabel(_ row: MoreRow) -> some View {
    HStack(spacing: MoreTabMetrics.rowGap) {
      Group {
        if let asset = asset(for: row) {
          Image(asset).renderingMode(.template).resizable()
            .frame(width: MoreTabMetrics.iconSize, height: MoreTabMetrics.iconSize)
        } else {
          Image(systemName: row.symbol).appFont(.system(size: MoreTabMetrics.iconSize))
        }
      }
      .foregroundStyle(theme.accentDefault)
      .frame(width: MoreTabMetrics.tileSize, height: MoreTabMetrics.tileSize)
      .background(theme.accentTint, in: .rect(cornerRadius: MoreTabMetrics.tileRadius))
      .accessibilityHidden(true)
      Text(verbatim: title(of: row))
        .appFont(.system(size: MoreTabMetrics.titleSize))
        .foregroundStyle(theme.contentPrimary)
        .frame(maxWidth: .infinity, alignment: .leading)
      if row == .trip {
        Text(verbatim: n("nav.more.trip.on"))
          .appFont(.system(size: MoreTabMetrics.stateSize))
          .foregroundStyle(theme.contentSecondary)
      }
      if row == .conflicts, let count = environment.sync?.conflicts.count, count > 0 {
        Text(verbatim: String(count))
          .appFont(.system(size: MoreTabMetrics.badgeTextSize, weight: .semibold))
          .foregroundStyle(theme.contentOnAccent)
          .padding(.horizontal, MoreTabMetrics.badgePadding)
          .frame(minWidth: MoreTabMetrics.badgeMinWidth, minHeight: MoreTabMetrics.badgeHeight)
          .background(theme.statusNegative, in: Capsule())
      }
      Image("MoreChevron").renderingMode(.template).resizable()
        .frame(width: MoreTabMetrics.chevronSize, height: MoreTabMetrics.chevronSize)
        .foregroundStyle(theme.contentSecondary).accessibilityHidden(true)
    }
    .padding(.horizontal, MoreTabMetrics.rowPadding)
    .frame(height: MoreTabMetrics.rowHeight)
    .contentShape(Rectangle())
  }

  @ViewBuilder
  private func rowView(_ row: MoreRow) -> some View {
    let label = rowLabel(row)
    switch row {
    case .section(let item):
      if let destination = item.moreDestination {
        NavigationLink(value: destination) {
          label.beginnerQuiet(BeginnerModeOnMac.section(of: item))
        }
      } else {
        Button {
          router.open(nav: item)
        } label: {
          label.beginnerQuiet(BeginnerModeOnMac.section(of: item))
        }
      }
    case .settings:
      NavigationLink(value: MoreDestination.settings) { label }
    case .conflicts:
      NavigationLink(value: MoreDestination.conflicts) { label }
    case .summaries:
      NavigationLink(value: MoreDestination.summaries) { label }
    case .purchases:
      NavigationLink(value: MoreDestination.purchases) { label }
    case .whatIf:
      NavigationLink(value: MoreDestination.whatIf) { label }
    case .trip:
      Button {
        environment.showsTrip = true
      } label: {
        label
      }
    case .reconcile:
      Button {
        environment.showsReconciliation = true
      } label: {
        label
      }
    case .tour:
      Button {
        GuideStore.shared.show(GuideCatalog.firstLaunch)
      } label: {
        label
      }
    case .whatsNew:
      Button {
        if let latest = GuideCatalog.whatsNew.last { GuideStore.shared.show(latest) }
      } label: {
        label
      }
    case .problemReport:
      Button {
        environment.showsProblemReport = true
      } label: {
        label
      }
    }
  }
}

/// What each page of «Ещё» shows. The sections of the Mac sidebar keep their entry bar below;
/// on an iPad the sidebar opens the same pages.
struct MoreDestinationScreen<Entry: View>: View {
  let deps: AppDependencies
  let router: PhoneRouter
  let actions: OperationActions
  let destination: MoreDestination
  @ViewBuilder let entry: Entry

  init(
    deps: AppDependencies, router: PhoneRouter, actions: OperationActions,
    destination: MoreDestination, @ViewBuilder entry: () -> Entry
  ) {
    self.deps = deps
    self.router = router
    self.actions = actions
    self.destination = destination
    self.entry = entry()
  }

  private var environment: AppEnvironment { deps.environment }

  var body: some View {
    switch destination {
    case .debts:
      sectionScreen(titleKey: "section.debts") { DebtsView() }
    case .calendar:
      sectionScreen(titleKey: "section.calendar") { CalendarView(actions: actions) }
    case .capital:
      sectionScreen(titleKey: "section.capital") {
        CapitalView { router.open(item: .account($0)) }
      }
    case .analytics:
      sectionScreen(titleKey: "window.analytics") { AnalyticsWindow(deps: deps) }
    case .reports:
      sectionScreen(titleKey: "window.reports") { ReportsWindow(deps: deps) }
    case .purchases:
      sectionScreen(titleKey: "section.purchases") { PurchasesScreen() }
    case .summaries:
      PhoneContent(deps: deps, actions: actions) {
        SummariesPage(deps: deps)
      } entry: {
        entry
      }
      .navigationTitle(environment.language("summaries.title", table: "Summaries"))
      .navigationBarTitleDisplayMode(.inline)
      .toolbar(removing: .title)
    case .whatIf:
      sectionScreen(titleKey: "window.whatIf") { WhatIfWindow(deps: deps) }
    case .settings:
      PhoneSettingsList(deps: deps)
    case .conflicts:
      if let sync = environment.sync {
        ConflictsList(coordinator: sync).modifier(PhoneBarRoom())
      } else {
        EmptyView()
      }
    }
  }

  private func sectionScreen<Content: View>(
    titleKey: String, @ViewBuilder content: () -> Content
  ) -> some View {
    PhoneContent(deps: deps, actions: actions, content: content) { entry }
      .navigationTitle(environment.language(titleKey))
      .navigationBarTitleDisplayMode(.inline)
  }
}

/// The part of «Ещё» that is no list of sections: the receipt by QR, the lessons, the set of
/// data, backup copies and privacy. The phone shows it in the page; an iPad in the
/// sheet of the tools.
struct MoreExtrasSections: View {
  let deps: AppDependencies
  let session: AppSession
  let lock: AppLock

  @State private var picking = false
  @State private var failure: String?
  @State private var starterSet = SettingsStarterSet.shared

  private var environment: AppEnvironment { deps.environment }
  private func t(_ key: String) -> String { environment.language(key, table: "Phone") }

  var body: some View {
    Group {
      Section {
        Button {
          environment.receiptRequest = ReceiptRequest(urls: [])
        } label: {
          Label(
            environment.language("receipt.menu", table: "Receipt"),
            systemImage: "qrcode.viewfinder")
        }
        .accessibilityIdentifier("more.receipt")
      }
      placesSection
      LessonsSection(environment: environment)
      if session.profile == .real, let sync = environment.sync,
        SyncSettingsView.isVisible(sync)
      {
        SyncSettingsView(coordinator: sync)
      }
      folderSection
      privacySection
    }
    .fileImporter(isPresented: $picking, allowedContentTypes: [.folder]) { result in
      take(result)
    }
    // «Выбрать стартовый набор…» of «Основные»: the set, on a sheet over the settings.
    .sheet(
      isPresented: deps.environment.lock.presenting(
        Binding(get: { starterSet.isUp }, set: { if !$0 { starterSet.isUp = false } }))
    ) {
      StarterSetSheet().appDependencies(deps)
    }
  }

  // MARK: Places

  private var placesSection: some View {
    Section {
      NavigationLink {
        PlaceMarksScreen(deps: deps).appDependencies(deps)
      } label: {
        Label(
          environment.language("places.title", table: PlaceHintText.table),
          systemImage: "mappin.and.ellipse")
      }
      .accessibilityIdentifier("more.places")
    }
  }

  // MARK: Folder

  private var status: FolderStatus {
    FolderStatus.of(
      profile: session.profile, isStored: environment.backupFolder.isStored,
      mirror: environment.mirrorFolder, unavailable: environment.mirrorFolderUnavailable)
  }

  private var folderSection: some View {
    Section {
      switch status {
      case .demoWritesNothing:
        Text(verbatim: t("phone.folder.demo")).secondaryInk()
      case .notChosen:
        Text(verbatim: t("phone.folder.none")).secondaryInk()
        Button(t("phone.folder.choose")) { picking = true }
      case .ready(let name):
        Label {
          Text(verbatim: name)
        } icon: {
          Image(systemName: "folder")
        }
        Button(t("phone.folder.change")) { picking = true }
      case .lost:
        Label {
          Text(verbatim: t("phone.folder.lost"))
        } icon: {
          Image(systemName: "exclamationmark.triangle")
        }
        Button(t("phone.folder.chooseAgain")) { picking = true }
      }
      if let failure {
        Text(verbatim: environment.language(failure, table: "Settings"))
          .secondaryInk()
      }
    } header: {
      Text(verbatim: t("phone.folder.title"))
    } footer: {
      Text(verbatim: t("phone.folder.footer"))
    }
  }

  /// The folder the owner picked: access is opened for it first (without it the bookmark
  /// cannot be made) and kept open while the copies go there — the environment gives it back
  /// when it closes. Only a refusal gives it back at once.
  private func take(_ result: Result<URL, any Error>) {
    guard session.profile == .real, case .success(let url) = result else { return }
    guard url.startAccessingSecurityScopedResource() else {
      failure = BackupSettingsView.folderNotRememberedKey
      return
    }
    failure = BackupSettingsView.choose(url, in: environment)
    if failure != nil { url.stopAccessingSecurityScopedResource() }
  }

  // MARK: Privacy

  private var privacySection: some View {
    Section {
      Toggle(
        isOn: Binding(
          get: { environment.amounts.hidesAmounts },
          set: { environment.amounts.hidesAmounts = $0 })
      ) {
        Text(verbatim: environment.language("settings.privacy.hideAmounts", table: "Settings"))
      }
      Toggle(
        isOn: Binding(
          get: { lock.isEnabled },
          set: { on in
            if on {
              Task { await lock.enable(reason: t("phone.lock.reason")) }
            } else {
              lock.disable()
            }
          })
      ) {
        Text(verbatim: t("phone.lock.enable"))
      }
      if lock.isEnabled {
        Picker(
          selection: Binding(get: { lock.minutes }, set: { lock.minutes = $0 })
        ) {
          ForEach(AppLock.minuteChoices, id: \.self) { minutes in
            Text(
              verbatim: environment.format("phone.lock.minutes", table: "Phone", counts: minutes)
            )
            .tag(minutes)
          }
        } label: {
          Text(verbatim: t("phone.lock.after"))
        }
      }
      if let refusal = lock.lastRefusal, let key = LockScreen.refusalKey(refusal) {
        Text(verbatim: t(key)).secondaryInk()
      }
    } header: {
      Text(verbatim: environment.language("settings.privacy", table: "Settings"))
    }
  }
}

/// The sections of the Mac settings as the design draws the phone's list (iPhone «Настройки»):
/// a search over the names and the captions, then three groups of rows — each the section's tile,
/// its name and, where it says something at a glance, a count — and the shared form pushed.
struct PhoneSettingsList: View {
  let deps: AppDependencies
  @State private var query = ""
  @State private var words = SettingsSearch.catalogWords()

  private var environment: AppEnvironment { deps.environment }

  static var groups: [[SettingsSection]] { SettingsSection.phoneGroups }

  var body: some View {
    let found = Set(SettingsSearch.find(query, words: words).map(\.section))
    Form {
      ForEach(Self.groups.indices, id: \.self) { index in
        let sections = Self.groups[index].filter(found.contains)
        if !sections.isEmpty {
          Section {
            ForEach(sections, id: \.self) { section in
              NavigationLink {
                content(of: section)
                  .navigationTitle(environment.language(section.titleKey, table: "Settings"))
                  .modifier(PhoneBarRoom())
                  .appDependencies(deps)
              } label: {
                HStack {
                  SettingsSectionLabel(
                    section: section,
                    title: environment.language(section.titleKey, table: "Settings"))
                  Spacer(minLength: 8)
                  if let value = value(of: section) {
                    Text(verbatim: value).secondaryInk()
                  }
                }
              }
            }
          }
        }
      }
    }
    .searchable(
      text: $query,
      prompt: Text(verbatim: environment.language("settings.search.prompt", table: "Settings"))
    )
    .navigationTitle(environment.language("settings.title", table: "Settings"))
    .navigationBarTitleDisplayMode(.large)
    .modifier(PhoneBarRoom())
  }

  /// What a row says at a glance: how many currencies, accounts and templates there are.
  private func value(of section: SettingsSection) -> String? {
    switch section {
    case .currencies:
      return (try? environment.settings?.enabledCurrencies()).map { String($0.count) }
    case .accounts:
      return (try? environment.accounts?.accounts(includeArchived: false)).map { String($0.count) }
    case .templates:
      return (try? environment.references?.templates(includeArchived: false)).map {
        String($0.count)
      }
    default:
      return nil
    }
  }

  func content(of section: SettingsSection) -> some View { Self.section(section) }

  /// The form of a section, the one the Mac shows beside its sidebar.
  @ViewBuilder
  static func section(_ section: SettingsSection) -> some View {
    switch section {
    case .general: GeneralSettingsView()
    case .appearance: AppearanceSettingsView()
    case .currencies: CurrenciesSettingsView()
    case .accounts: AccountsSettingsView()
    case .categories: CategoriesSettingsView()
    case .references: ReferenceBooksView()
    case .entry: EntrySettingsView()
    case .templates: TemplatesSettingsView()
    case .planning: PlanningSettingsView()
    case .rules: RulesSettingsView()
    case .attachments: AttachmentsSettingsView()
    case .purchases: PurchasesSettingsView()
    case .privacy: PrivacySettingsView()
    case .categoryHints: CategoryHintsSettingsView()
    case .backups: BackupSettingsView()
    }
  }
}

/// «Ещё → Изменить»: which four sections the bar of the phone carries, and in what order. The
/// chosen ones come first and move; the rest are added one by one. Only four are kept.
struct PhoneTabsEditor: View {
  let deps: AppDependencies
  @Binding var tabs: [NavItem]

  @State private var draft: [NavItem] = []
  @Environment(\.dismiss) private var dismiss

  private var environment: AppEnvironment { deps.environment }
  private func n(_ key: String) -> String { environment.language(key, table: "Navigation") }
  private func title(_ item: NavItem) -> String {
    environment.language(item.titleKey, table: item.titleTable ?? "Common")
  }

  private var rest: [NavItem] { NavItem.allCases.filter { !draft.contains($0) } }
  private var isFull: Bool { draft.count == NavLayout.phoneSlots }

  var body: some View {
    NavigationStack {
      List {
        Section {
          ForEach(draft) { item in
            HStack {
              Label {
                Text(verbatim: title(item))
              } icon: {
                Image(systemName: item.symbol)
              }
              Spacer()
              Button {
                draft.removeAll { $0 == item }
              } label: {
                Image(systemName: "minus.circle")
              }
              .accessibilityLabel(Text(verbatim: n("nav.edit.remove")))
            }
          }
          .onMove { draft.move(fromOffsets: $0, toOffset: $1) }
        } header: {
          Text(
            verbatim: environment.format(
              "nav.edit.chosen", table: "Navigation", draft.count, NavLayout.phoneSlots))
        } footer: {
          Text(verbatim: n("nav.edit.footer"))
        }
        Section {
          ForEach(rest) { item in
            Button {
              if !isFull { draft.append(item) }
            } label: {
              Label {
                Text(verbatim: title(item))
              } icon: {
                Image(systemName: item.symbol)
              }
            }
            .disabled(isFull)
          }
        }
      }
      .environment(\.editMode, .constant(.active))
      .navigationTitle(n("nav.edit.title"))
      .navigationBarTitleDisplayMode(.inline)
      .toolbar {
        ToolbarItem(placement: .cancellationAction) {
          Button(environment.language("action.cancel")) { dismiss() }
        }
        ToolbarItem(placement: .confirmationAction) {
          Button(n("nav.edit.done")) {
            if PhoneTabsPreference.validated(draft) != nil { tabs = draft }
            dismiss()
          }
          .disabled(!isFull)
        }
      }
    }
    .onAppear { draft = tabs }
  }
}
