import AppCore
import SwiftUI
import UIKit

/// The tabs of the phone: Overview, Operations, Planning, Accounts and More. The same shared
/// screens the Mac window shows, in a `NavigationStack` each; an iPad has no tabs, its sidebar
/// (`PadRoot`) opens the same screens. The entry line opens from the round plus on the sections
/// that accept operations. Secondary screens are destinations in More's stack; shared screens
/// ask for them by notification (`PhoneRouter`).
struct PhoneRoot: View {
  let deps: AppDependencies
  let session: AppSession
  let lock: AppLock

  @State private var router = PhoneRouter()
  @State private var actions = OperationActions()
  @State private var operations = OperationsScreenState()
  @State private var width: CGFloat = 0
  @State private var phoneTabs = PhoneTabsPreference.load()
  @State private var overviewScreen = OverviewScreen()
  /// Whether the entry line is up. By default it is not, and the keyboard with it.
  @State private var entryGate = PhoneEntryGate()
  /// The height of the bar of the sections at the bottom, for the «+» above it.
  @State private var barHeight: CGFloat = 0
  /// The safe area under the bar (the home indicator): the bar's margin is counted from the
  /// edge of the screen.
  @State private var safeBottom: CGFloat = 0
  /// The tablet with the form at the right chosen: the form docked beside the content, or
  /// folded into the «+» and open over it.
  @State private var formPresence = EntryFormPresence()

  private var environment: AppEnvironment { deps.environment }
  private var guide: GuideStore { GuideStore.shared }

  private var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

  private var layout: NavLayout {
    NavLayout.make(width: Double(width), isPad: isPad, phoneTabs: phoneTabs)
  }

  /// The host of the entry line for the route on screen.
  private var entryTab: PhoneTab { isPad ? router.padEntryHost : router.phoneEntryHost }

  private var entryRoute: PhoneRoute {
    PhoneRoute(tab: router.tab, more: router.morePath.last, account: router.accountsSelection)
  }

  private func title(_ item: NavItem) -> String {
    let name = item.phoneBarKey
    return environment.language(name.key, table: name.table)
  }

  var body: some View {
    appContent
      // Undo and redo float over the screen above the bar of the sections, out of the zone of
      // the home indicator; the screen keeps its size. The line, when up, covers that spot.
      .modifier(
        FloatingTouchHistory(
          bottomInset: TouchHistoryPlacement.bottomInset(
            placement: layout.placement, barHeight: barHeight, onPhone: !isPad),
          onPhone: !isPad,
          bar: Group {
            if !entryGate.isShown { TouchHistoryBar(store: deps.store).appDependencies(deps) }
          }))
  }

  private var appContent: some View {
    HStack(spacing: 0) {
      root
      // The tablet, the form at the right chosen and room for it: a column of its own.
      if padFormPlacement == .docked, showsPadForm {
        Divider()
        padEntryForm
      }
    }
    .environment(\.fadesOverNavBar, layout.placement == .bottom)
    .environment(\.phoneEntryGate, entryGate)
    // The form opened from the «+» of a narrow tablet window: over the dimmed content, which a
    // tap folds it back from.
    .overlay(alignment: .trailing) {
      if padForm.floats, showsPadForm {
        ZStack(alignment: .trailing) {
          Color.black.opacity(EntryPlusMetrics.padDim)
            .ignoresSafeArea()
            .onTapGesture { formPresence.apply(.tappedOutside) }
            .accessibilityHidden(true)
          padEntryForm
        }
        .transition(.opacity)
      }
    }
    // The round «+»: above the bar of a phone, in the corner of a tablet. It brings up the line,
    // or on a tablet with the form chosen the folded form. It is gone while the line or the
    // form is up and on the sections that have no line.
    .overlay(alignment: .bottomTrailing) {
      if showsPlus, environment.state == .ready {
        plusButton.transition(.scale.combined(with: .opacity))
      }
    }
    .animation(.snappy, value: padForm)
    // A section switched to puts the line away with its keyboard; none opens the keyboard.
    .onChange(of: entryRoute, initial: true) { _, _ in
      entryGate.send(.tabChanged(entryTab))
    }
    .onChange(of: padFormPlacement, initial: true) { _, placement in
      formPresence.apply(.placementChanged(placement))
    }
    // ⌘N opens the folded form; once it is there it takes the request itself.
    .onReceive(NotificationCenter.default.publisher(for: .focusEntryLine)) { _ in
      guard formPresence.showsPlus else { return }
      formPresence.apply(.newEntryRequested)
      focusTheFormSoon()
    }
    .onReceive(NotificationCenter.default.publisher(for: .entryFormSaved)) { _ in
      formPresence.apply(.saved)
    }
    // ⌘N on a hardware keyboard: the line comes up with the keyboard, or the form opens.
    .background {
      TouchHistoryShortcuts(store: deps.store)
      Button("") {
        NotificationCenter.default.post(name: .focusEntryLine, object: nil)
      }
      .keyboardShortcut("n", modifiers: .command)
      .opacity(0)
      .accessibilityHidden(true)
    }
    .onChange(of: phoneTabs) { _, tabs in PhoneTabsPreference.save(tabs) }
    .environment(\.windowWidth, width)
    .measuredWidth($width)
    .onGeometryChange(for: CGFloat.self) {
      $0.safeAreaInsets.bottom
    } action: {
      safeBottom = $0
    }
    .modifier(PhoneRequests(router: router))
    .modifier(PhoneSheets(deps: deps, router: router))
    // The palette, the question sheet and the saved views, as on the Mac.
    .questionsHost(deps: deps, operations: operations)
    .modifier(PhoneLaunch(deps: deps, router: router))
    .onChange(of: deps.compute.generation, initial: true) { _, _ in
      if let dataset = deps.compute.snapshot?.dataset { guide.check(dataset) }
      HabitAwards.check(deps.compute.snapshot, environment: deps.environment)
      if let snapshot = deps.compute.snapshot, deps.environment.state == .ready {
        Task { await PhoneEveningReminders.shared.refresh(snapshot, dependencies: deps) }
      }
    }
  }

  /// What the «+» of a tablet opens, as chosen in Settings → «Ввод»: the line at the bottom, or
  /// the form at the right — docked while the window holds it beside the content.
  private var padFormPlacement: EntryFormDock.Placement {
    guard isPad else { return .line }
    return EntryFormDock.placement(
      style: environment.entryStyle,
      contentWidth: CGFloat(PadLayout.contentWidth(forWidth: Double(width))))
  }

  /// The presence of the form, read only on a tablet with the form chosen.
  private var padForm: EntryFormPresence { formPresence }

  private var showsPadForm: Bool {
    isPad && environment.state == .ready && !environment.shield.isReadOnly
      && !router.showsSettingsScreen
  }

  private var showsPlus: Bool {
    switch EntryFormDock.plusOpens(padFormPlacement) {
    case .line: entryGate.showsPlus
    case .form: padForm.showsPlus && showsPadForm
    case nil: false
    }
  }

  @ViewBuilder
  private var plusButton: some View {
    if isPad {
      EntryPlusButton(
        diameter: EntryPlusMetrics.padDiameter,
        label: environment.language("phone.entry.new", table: "Phone")
      ) {
        switch EntryFormDock.plusOpens(padFormPlacement) {
        case .line: entryGate.send(.plusTapped)
        case .form:
          formPresence.apply(.plusTapped)
          focusTheFormSoon()
        case nil: break
        }
      }
      .padding(EntryPlusMetrics.padMargin)
    } else {
      PhoneEntryButton(
        gate: entryGate, title: environment.language("phone.entry.new", table: "Phone")
      )
      .padding(.trailing, PhoneEntryButton.sideMargin)
      .padding(
        .bottom,
        PhoneEntryButton.bottomPadding(placement: layout.placement, barHeight: barHeight)
      )
    }
  }

  /// The form of a new operation at the right of a tablet, 360 pt.
  private var padEntryForm: some View {
    EntryBar(windowWidth: width, detailWidth: 0, style: .form, operations: actions) {
      EmptyView()
    }
    .frame(width: EntryFormDock.width)
    .frame(maxHeight: .infinity)
    .background(.background)
  }

  /// The form opened from the «+» is made only now: once it is there, it gets the request for
  /// a new operation.
  private func focusTheFormSoon() {
    Task { @MainActor in
      try? await Task.sleep(for: .milliseconds(150))
      guard formPresence.floats else { return }
      NotificationCenter.default.post(name: .focusEntryLine, object: nil)
    }
  }

  /// The iPad's sidebar, or the tabs of a phone with the bar of the sections at the bottom.
  /// Erased on purpose: the concrete type of the whole app nested so deep that resolving its
  /// metadata overflowed the stack on a device at launch (11.11, `decodeMangledType` recursion).
  private var root: AnyView {
    if isPad {
      return AnyView(
        PadRoot(
          deps: deps, session: session, lock: lock, router: router, actions: actions,
          operations: operations, overviewScreen: overviewScreen, width: width,
          besideTheForm: padFormPlacement == .docked && showsPadForm
        ) { entryBar($0) })
    }
    return AnyView(phoneTabsView)
  }

  private var phoneTabsView: some View {
    TabView(selection: $router.tab) {
      overviewPage
      page(
        .operations, titleKey: "section.operations", symbol: "list.bullet.rectangle",
        headerTrailing: AnyView(OperationsSearchButton(state: operations))
      ) {
        OperationsScreen(deps: deps, actions: actions, state: operations)
          // The design's corner of the title is the search; the round menu of actions stands by
          // the month instead.
          .environment(
            \.operationsActionsMenu, AnyView(PhoneActionsMenu(deps: deps, router: router)))
      }
      page(.planning, titleKey: "section.planning", symbol: "calendar", ownHeader: true) {
        PlanningView()
      }
      AccountsTab(deps: deps, router: router, actions: actions, entry: { entryBar(.accounts) })
        .toolbarVisibility(.hidden, for: .tabBar)
        .tabItem {
          Label(
            environment.language("accounts.section.accounts", table: "Accounts"),
            systemImage: "building.columns")
        }
        .tag(PhoneTab.accounts)
      MoreTab(
        deps: deps, session: session, lock: lock, router: router, actions: actions,
        layout: layout, phoneTabs: $phoneTabs,
        entry: { AnyView(entryBar(entryTab, inMore: true)) }
      )
      .toolbarVisibility(.hidden, for: .tabBar)
      .tabItem {
        Label(
          environment.language("phone.tab.more", table: "Phone"), systemImage: "ellipsis.circle")
      }
      .tag(PhoneTab.more)
    }
    // The system bar is hidden on every tab (it must be said on the tab's own content, not on
    // the `TabView`): the bar of the app (`PhoneTabBar`) takes its place. It floats over the
    // tabs; the room it takes at the end of a scroll is kept by each page itself
    // (`PhoneBarRoom`, told the height through the environment, which reaches pushed pages
    // too): a safe-area inset of the `TabView`, or of a tab's navigation stack, never reached
    // the pages, so their last rows stayed under the bar. While the entry line is up the bar is
    // put away: the line stands where the bar was, above the keyboard, and a tap outside the
    // line brings the bar back.
    .environment(\.phoneBarRoom, barRoom)
    .overlay(alignment: .bottom) {
      if showsBar {
        PhoneTabBar(
          layout: layout, router: router, title: title,
          moreTitle: environment.language("phone.tab.more", table: "Phone"),
          safeBottom: safeBottom
        )
        .onGeometryChange(for: CGFloat.self) {
          $0.size.height
        } action: {
          barHeight = $0
        }
        .transition(.move(edge: .bottom).combined(with: .opacity))
      }
    }
  }

  /// The bar of the sections is on screen: at the bottom of a phone, and not while the line is.
  private var showsBar: Bool { layout.placement == .bottom && !entryGate.isShown }

  /// The room each tab keeps at its bottom for the bar floating over it.
  private var barRoom: CGFloat { showsBar ? barHeight : 0 }

  /// A tab with a stack of its own, the toolbar of the phone and the entry bar at the bottom.
  ///
  /// The navigation bar is hidden: the page header of the design (`PhoneScreenHeader`) stands at
  /// the top instead, with the round menu of actions. A screen that draws its own header
  /// (`ownHeader`, «Планирование») has no round menu: its own actions stand there instead.
  private func page<Content: View>(
    _ tag: PhoneTab, titleKey: String, symbol: String, ownHeader: Bool = false,
    headerTrailing: AnyView? = nil,
    @ViewBuilder content: () -> Content
  ) -> some View {
    NavigationStack {
      VStack(spacing: 0) {
        if !ownHeader {
          if let headerTrailing {
            PhoneScreenHeader(title: environment.language(titleKey)) { headerTrailing }
          } else {
            PhoneScreenHeader(
              title: environment.language(titleKey), deps: deps, router: router)
          }
        }
        PhoneContent(deps: deps, actions: actions, content: content) { entryBar(tag) }
      }
      .toolbarVisibility(.hidden, for: .navigationBar)
    }
    .toolbarVisibility(.hidden, for: .tabBar)
    .tabItem { Label(environment.language(titleKey), systemImage: symbol) }
    .tag(tag)
  }

  /// Overview has the large title of the design with «Изменить» on its row, scrolling with the
  /// tiles; the navigation bar is hidden.
  private var overviewPage: some View {
    NavigationStack {
      PhoneContent(
        deps: deps, actions: actions,
        content: { OverviewView(actions: actions, screen: overviewScreen) },
        entry: { entryBar(.overview) }
      )
      .environment(\.overviewEditsInChrome, true)
      .environment(
        \.overviewTitleRow,
        OverviewTitleRow(
          title: environment.language("section.overview"),
          trailing: AnyView(
            OverviewTitleActions(deps: deps, screen: overviewScreen, router: router)))
      )
      // The row starts at the top: the navigation bar is hidden.
      .toolbarVisibility(.hidden, for: .navigationBar)
      .navigationBarTitleDisplayMode(.inline)
    }
    .toolbarVisibility(.hidden, for: .tabBar)
    .tabItem {
      Label(environment.language("section.overview"), systemImage: "chart.pie")
    }
    .tag(PhoneTab.overview)
  }

  @ViewBuilder
  private func entryBar(_ tab: PhoneTab, inMore: Bool = false) -> some View {
    if !isPad
      && (!PhoneEntryState.hostsEntry(tab) || inMore != (router.tab == .more) || tab != entryTab)
    {
      EmptyView()
    } else if environment.shield.isReadOnly {
      ReadOnlyStrip()
    } else if padFormPlacement != .line {
      // The tablet with the form at the right chosen: no line at the bottom.
      EmptyView()
    } else {
      EntryBar(
        windowWidth: width, detailWidth: width, operations: actions,
        phone: PhoneEntryAccess(gate: entryGate, tab: tab)
      ) {
        SelectionBar(actions: actions)
      }
    }
  }
}

extension EnvironmentValues {
  /// The height the bar of the sections takes over the bottom of a phone's page; 0 on a tablet,
  /// and while the entry line stands in the bar's place.
  @Entry var phoneBarRoom: CGFloat = 0
}

/// The room a page of the phone keeps at its bottom for the bar of the sections floating over
/// it: its lists scroll under the bar, and their ends stop above it. Put on each page (the
/// content of `PhoneContent`, the lists of «Счета», «Ещё» and the settings), never on two
/// nested in each other: an inset of the `TabView` or of a navigation stack does not reach the
/// pages inside them.
struct PhoneBarRoom: ViewModifier {
  @Environment(\.phoneBarRoom) private var height

  func body(content: Content) -> some View {
    content.safeAreaInset(edge: .bottom, spacing: 0) {
      Color.clear
        .frame(height: height)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
  }
}

/// What the shared screens ask of the window by notification: a section by its number, an item of
/// the sidebar, a window of the Mac. The phone goes where `PhoneNavigation` says.
struct PhoneRequests: ViewModifier {
  let router: PhoneRouter

  func body(content: Content) -> some View {
    content
      .onReceive(NotificationCenter.default.publisher(for: .selectSection)) { note in
        if let index = note.object as? Int { router.open(shortcutIndex: index) }
      }
      .onReceive(NotificationCenter.default.publisher(for: .openSidebarItem)) { note in
        if let item = note.object as? SidebarItem { router.open(item: item) }
      }
      // «Итоги»: the tab «По периодам» of Reports on a tablet, the page «Итоги» of a phone.
      .onReceive(NotificationCenter.default.publisher(for: .openSummaries)) { _ in
        router.openSummaries(isPad: UIDevice.current.userInterfaceIdiom == .pad)
      }
      .onReceive(NotificationCenter.default.publisher(for: .openAppScreen)) { note in
        if let screen = note.object as? AppScreen { router.open(screen: screen) }
      }
      // ↓ in the entry line over a screen without a list: «Операции» takes it.
      .onReceive(NotificationCenter.default.publisher(for: .walkOperationsList)) { _ in
        if router.tab != .operations && router.tab != .accounts && router.tab != .overview {
          router.open(section: .operations)
        }
      }
  }
}

/// The sheets the Mac main window hangs on its root — the reconciliation, «Я в поездке», the
/// report of a problem — and the covers that stand for its secondary windows.
struct PhoneSheets: ViewModifier {
  let deps: AppDependencies
  let router: PhoneRouter

  private var environment: AppEnvironment { deps.environment }

  func body(content: Content) -> some View {
    content
      // Sheets are laid out by hosts of their own: they get the dependencies handed over, and
      // none stays over the cover of the locked app.
      .sheet(
        isPresented: environment.lock.presenting(
          Binding(
            get: { environment.showsReconciliation },
            set: { environment.showsReconciliation = $0 }))
      ) {
        ReconcileSheet().appDependencies(deps)
      }
      .sheet(
        isPresented: environment.lock.presenting(
          Binding(get: { environment.showsTrip }, set: { environment.showsTrip = $0 }))
      ) {
        TripStartSheet().appDependencies(deps)
      }
      .sheet(
        isPresented: environment.lock.presenting(
          Binding(
            get: { environment.showsProblemReport },
            set: { environment.showsProblemReport = $0 }))
      ) {
        ProblemReportSheet(height: 380).appDependencies(deps)
      }
      .receiptSheet(deps)
      .entryImportSheet(deps)
      .fullScreenCover(
        item: environment.lock.presenting(
          Binding(get: { router.cover }, set: { router.cover = $0 }))
      ) { screen in
        PhoneCover(screen: screen, deps: deps) { router.closeCover() }
      }
  }
}

extension AppScreen: Identifiable {
  var id: String { rawValue }
}

/// A secondary window of the Mac, as a cover with its way out.
struct PhoneCover: View {
  let screen: AppScreen
  let deps: AppDependencies
  let close: () -> Void

  var body: some View {
    let environment = deps.environment
    VStack(spacing: 0) {
      HStack {
        Text(verbatim: environment.language(titleKey))
          .appFont(.headline)
        Spacer()
        Button(environment.language("action.close"), action: close)
      }
      .padding(.horizontal, 16)
      .padding(.vertical, 10)
      Divider()
      switch screen {
      case .analytics: AnalyticsWindow(deps: deps)
      case .reports: ReportsWindow(deps: deps)
      case .whatIf: WhatIfWindow(deps: deps)
      case .settings: EmptyView()
      }
    }
    .appDependencies(deps)
  }

  private var titleKey: String {
    switch screen {
    case .analytics: "window.analytics"
    case .reports: "window.reports"
    case .whatIf: "window.whatIf"
    case .settings: "settings.title"
    }
  }
}

/// What a tab shows once the database is there: the screen with the presentations of the
/// operations on it and the entry bar below; the wait or the failure before that. The strip of
/// the tutorial and the one of the trip stand over it, as they stand over the Mac window.
struct PhoneContent<Content: View, Entry: View>: View {
  let deps: AppDependencies
  let actions: OperationActions
  @ViewBuilder let content: Content
  @ViewBuilder let entry: Entry
  @Environment(\.fadesOverNavBar) private var fades
  @Environment(\.phoneEntryGate) private var entryGate

  init(
    deps: AppDependencies, actions: OperationActions,
    @ViewBuilder content: () -> Content, @ViewBuilder entry: () -> Entry
  ) {
    self.deps = deps
    self.actions = actions
    self.content = content()
    self.entry = entry()
  }

  /// The room the scrolled content keeps at its bottom so its last tiles can be moved out from
  /// under the round «+»: the phone's button, or the corner button of a tablet.
  static func scrollClearance(onPhone: Bool) -> CGFloat {
    onPhone ? PhoneEntryButton.scrollClearance : EntryPlusMetrics.padScrollClearance
  }

  var body: some View {
    switch deps.environment.state {
    case .starting:
      ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
    case .failed(let failure):
      DatabaseFailureView(failure: failure, deps: deps)
    case .ready:
      content
        .contentMargins(
          .bottom,
          Self.scrollClearance(onPhone: UIDevice.current.userInterfaceIdiom == .phone),
          for: .scrollContent
        )
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        // Over the bar of the phone the page fades out instead of ending in a hard edge.
        .overlay(alignment: .bottom) { if fades { NavBarFade() } }
        // A tap on the screen outside the line puts the line away, with its keyboard.
        .overlay {
          if entryGate?.isShown == true {
            Color.clear
              .contentShape(Rectangle())
              .onTapGesture { entryGate?.send(.tappedOutside) }
              .accessibilityHidden(true)
          }
        }
        .safeAreaInset(edge: .top, spacing: 0) {
          VStack(spacing: 0) {
            if GuideStore.shared.isTutorial { TutorialBar(guide: GuideStore.shared) }
            TripBanner()
          }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) { entry }
        .modifier(PhoneBarRoom())
        .coordinateSpace(.named(OperationActions.coordinateSpace))
        .operationPresentations(actions)
    }
  }
}

extension View {
  /// Undo, the eye that hides the amounts, a new calculation, and a menu of what the Mac's toolbar
  /// holds: the buttons of the phone.
  func phoneToolbar(deps: AppDependencies, router: PhoneRouter) -> some View {
    modifier(PhoneToolbar(deps: deps, router: router))
  }
}

/// The one action of Overview's title row: «Изменить» or «Готово» (Figma 5:8097).
struct OverviewTitleActions: View {
  let deps: AppDependencies
  let screen: OverviewScreen
  let router: PhoneRouter
  @Environment(\.themeSurfaces) private var surfaces

  var body: some View {
    let environment = deps.environment
    if screen.isEditing {
      Button {
        screen.done()
      } label: {
        Text(verbatim: environment.language("overview.edit.done", table: "Overview"))
          .phoneTouchLabel(height: 18, width: 24)
      }
      .buttonStyle(.plain)
      .phoneTouchLayout(height: 18, width: 24)
      .appFont(OverviewTitleType.phoneDone)
      .foregroundStyle(surfaces.primary)
      .accessibilityIdentifier("overview.edit.done")
    } else {
      Button {
        screen.edit()
      } label: {
        Text(verbatim: environment.language("overview.edit", table: "Overview"))
          .phoneTouchLabel(height: 18, width: 24)
      }
      .buttonStyle(.plain)
      .phoneTouchLayout(height: 18, width: 24)
      .appFont(OverviewTitleType.phoneAction)
      .foregroundStyle(surfaces.primary)
      .accessibilityIdentifier("overview.edit")
      .contextMenu {
        PhoneActionsMenu(deps: deps, router: router).items
      }
    }
  }
}

/// The buttons of the title row of the tablet's Overview (5:76205), as the Mac's header draws
/// them: the grey «Изменить» (while editing the orange «Готово») and the one orange «Новая
/// операция», which does what ⌘N does. The phone uses `OverviewTitleActions`.
struct PadOverviewTitleActions: View {
  let deps: AppDependencies
  let screen: OverviewScreen

  var body: some View {
    // A window too narrow for both (Slide Over) keeps «Изменить»: the round «+» writes there.
    ViewThatFits(in: .horizontal) {
      buttons(writes: !deps.environment.shield.isReadOnly)
      buttons(writes: false)
    }
  }

  private func buttons(writes: Bool) -> some View {
    let environment = deps.environment
    return HStack(spacing: StyleMetrics.headerButtonGap) {
      if screen.isEditing {
        Button(environment.language("overview.edit.done", table: "Overview")) { screen.done() }
          .buttonStyle(.primaryAction)
          .accessibilityIdentifier("overview.edit.done")
      } else {
        Button(environment.language("overview.edit", table: "Overview")) { screen.edit() }
          .buttonStyle(.quietAction)
          .accessibilityIdentifier("overview.edit")
        if writes {
          Button(environment.language("overview.newOperation", table: "Overview")) {
            NotificationCenter.default.post(name: .focusEntryLine, object: nil)
          }
          .buttonStyle(.primaryAction)
          .accessibilityIdentifier("overview.newOperation")
        }
      }
    }
    .fixedSize()
  }
}

struct PhoneToolbar: ViewModifier {
  let deps: AppDependencies
  let router: PhoneRouter
  @Environment(\.horizontalSizeClass) private var sizeClass
  @Environment(\.layoutIdiom) private var idiom

  /// A tablet window as narrow as a phone (Split View, Slide Over): the eye and «recompute»
  /// stand in the menu, or the toolbar overflows and its last button ends past the window.
  private var foldsIntoMenu: Bool {
    (idiom ?? .current) == .pad && sizeClass == .compact
  }

  func body(content: Content) -> some View {
    let environment = deps.environment
    content.toolbar {
      ToolbarItem(placement: .topBarLeading) {
        Button {
          deps.store.undo()
        } label: {
          Label {
            Text(verbatim: environment.language("action.undo"))
          } icon: {
            Image(systemName: "arrow.uturn.backward")
          }
        }
        .disabled(!deps.store.canUndo)
      }
      ToolbarItemGroup(placement: .topBarTrailing) {
        // No palette of commands here: it is the list of keyboard shortcuts, and a phone has
        // no keyboard to press them on.
        if !foldsIntoMenu {
          Button {
            environment.amounts.toggle()
          } label: {
            Label {
              Text(verbatim: PrivacyCommands.amountsTitle(environment))
            } icon: {
              Image(systemName: environment.amounts.hidesAmounts ? "eye" : "eye.slash")
            }
          }
          Button {
            deps.compute.run()
          } label: {
            Label {
              Text(verbatim: environment.language("action.recompute"))
            } icon: {
              Image(systemName: "arrow.clockwise")
            }
          }
        }
        Menu {
          if foldsIntoMenu {
            Button {
              environment.amounts.toggle()
            } label: {
              Label {
                Text(verbatim: PrivacyCommands.amountsTitle(environment))
              } icon: {
                Image(systemName: environment.amounts.hidesAmounts ? "eye" : "eye.slash")
              }
            }
            Button {
              deps.compute.run()
            } label: {
              Label {
                Text(verbatim: environment.language("action.recompute"))
              } icon: {
                Image(systemName: "arrow.clockwise")
              }
            }
          }
          Button {
            environment.showsReconciliation = true
          } label: {
            Label {
              Text(verbatim: environment.language("action.reconcile"))
            } icon: {
              Image(systemName: "checkmark.seal")
            }
          }
          Button {
            environment.showsTrip = true
          } label: {
            Label {
              Text(verbatim: TravelText.t("travel.start.button", environment))
            } icon: {
              Image(systemName: "airplane")
            }
          }
          Button {
            router.open(screen: .analytics)
          } label: {
            Label {
              Text(verbatim: environment.language("window.analytics"))
            } icon: {
              Image(systemName: "chart.xyaxis.line")
            }
          }
          Button {
            router.open(screen: .reports)
          } label: {
            Label {
              Text(verbatim: environment.language("window.reports"))
            } icon: {
              Image(systemName: "tablecells")
            }
          }
        } label: {
          Label {
            Text(verbatim: environment.language("phone.tab.more", table: "Phone"))
          } icon: {
            Image(systemName: "ellipsis.circle")
          }
        }
      }
    }
  }
}
