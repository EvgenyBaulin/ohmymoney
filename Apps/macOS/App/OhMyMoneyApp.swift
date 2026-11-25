import AppCore
import SwiftUI

@main
struct OhMyMoneyApp: App {
  /// Quitting puts the database down in order before the process goes.
  @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate

  @State private var environment = AppEnvironment()
  @State private var store = TransactionsStore()
  @State private var compute = ComputeStore(calendar: .system)

  init() {
    // A word of the command line that AppKit cannot pair with a `-key` is not a document to
    // open. Opened as one, it makes the launch windowless — and the database is opened from
    // a window, so nothing would start (`--measure --data-set bench`, LaunchOptions).
    UserDefaults.standard.register(defaults: ["NSTreatUnknownArgumentsAsOpen": "NO"])
    // Every window is a window of its own: no tabs, and no tab items in the menus, which AppKit
    // adds only while automatic tabbing is allowed when the menus are made (`AppWindows`).
    AppWindows.disallowTabs()
    // Before any window is made: the frames the secondary windows kept from their early
    // placeholders go once, so their present sizes apply (`WindowFrames`).
    if !AppEnvironment.isTestHost { WindowFrames.resetOnce(in: .standard) }
    // The tips on the spot, with the switch of Settings → General.
    GuideTips.configure()
  }

  /// What every window gets, made from the three objects the app owns.
  private var deps: AppDependencies {
    AppDependencies(environment: environment, store: store, compute: compute)
  }

  var body: some Scene {
    WindowGroup(id: "main") {
      AppScenes.root(deps, window: .main) { MainWindow(deps: $0) }
        .measuresWindowWidth()
        .privacyCurtain(environment)
        .onOpenURL { url in
          // A double click on an archive in Finder lands here.
          guard url.pathExtension == ArchiveService.fileExtension else { return }
          ArchiveImportFlow.begin(with: url, environment: environment)
        }
    }
    .defaultSize(width: 1120, height: 760)
    .commands {
      AppCommands(environment: environment, store: store, compute: compute)
      FileCommands(environment: environment, store: store)
      HelpCommands(environment: environment)
      AboutCommands(environment: environment)
      SectionWindowCommands(environment: environment)
      PrintCommands(environment: environment)
      #if DEBUG
        DebugCommands(environment: environment, compute: compute)
      #endif
    }

    Window(environment.language("window.whatIf"), id: "whatif") {
      AppScenes.root(deps, window: .whatIf) { deps in
        SecondaryWindow(
          titleKey: "window.whatIf", scene: "whatif", minWidth: WhatIfWindow.minimumWidth
        ) {
          WhatIfWindow(deps: deps)
        }
      }
      .privacyCurtain(environment)
    }
    .defaultSize(width: 900, height: 600)
    // The item of the Window menu is `AppCommands`' own (MenuTests).
    .commandsRemoved()

    // «Открыть в новом окне»: a section, an account or a bank beside the main window.
    WindowGroup(id: SectionWindow.scene, for: SectionWindowValue.self) { $value in
      AppScenes.root(deps, window: .section) { SectionWindow(deps: $0, value: value) }
        .privacyCurtain(environment)
    }
    .defaultSize(width: 900, height: 640)
    .commandsRemoved()

    Settings {
      // The store and the pipeline too: a new quality of a category is carried over to the
      // past through the store, one step of ⌘Z, after counting over the pipeline's ledger.
      AppScenes.root(deps, window: .settings) { SettingsView(deps: $0) }
        .appWindow(.settings)
        .privacyCurtain(environment)
    }
    // Never smaller than its tabs are laid out for (`SettingsView.minimumSize`). The corner to
    // drag it larger is given from inside the window: the scene itself gives it none
    // (`ResizableSettingsWindow`).
    .windowResizability(.contentMinSize)
  }
}

/// Menu commands and their shortcuts. System shortcuts are left alone, and every caption
/// goes through the interface language like the rest of the app.
struct AppCommands: Commands {
  @Environment(\.openWindow) private var openWindow
  /// «Компактный список операций» of the menu «Вид»: the same choice the list keeps.
  @AppStorage(DensityList.operations.key) private var compactOperations = false
  let environment: AppEnvironment
  let store: TransactionsStore?
  let compute: ComputeStore

  var body: some Commands {
    CommandGroup(replacing: .newItem) {
      Button(environment.language("action.add")) {
        NotificationCenter.default.post(name: .focusEntryLine, object: nil)
      }
      .keyboardShortcut("n", modifiers: .command)
      .disabled(environment.shield.isReadOnly)
      // «Я в поездке»: the trip mode on for a trip to pick or make, or off again. Overview has it
      // in its header; from every other screen it is here.
      Button(TravelText.t("travel.start.menu", environment)) { environment.showsTrip = true }
        .disabled(environment.shield.isReadOnly)
    }

    // ⌘Z belongs to the operation being edited, but not while text is being typed: there
    // it must still undo the typing, and ⌘⇧Z must still redo it. The system shortcuts are
    // not taken away («Системные сочетания не перехватывать»). Whether the items are on
    // is read from `TextEditingWatch`, which SwiftUI observes: the field itself it does not.
    CommandGroup(replacing: .undoRedo) {
      let editing = TextEditingWatch.shared.state
      Button(environment.language("action.undo")) {
        switch TextEditingUndo.undoTarget(storeCanUndo: store?.canUndo == true) {
        case .field: _ = TextEditingUndo.undoInFocusedField()
        case .store: store?.undo()
        case .none: NSSound.beep()
        }
      }
      .keyboardShortcut("z", modifiers: .command)
      .disabled(editing.undoTarget(storeCanUndo: store?.canUndo == true) == .none)

      Button(environment.language("action.redo")) {
        switch TextEditingUndo.redoTarget(storeCanRedo: store?.canRedo == true) {
        case .field: _ = TextEditingUndo.redoInFocusedField()
        case .store: store?.redo()
        case .none: NSSound.beep()
        }
      }
      .keyboardShortcut("z", modifiers: [.command, .shift])
      .disabled(editing.redoTarget(storeCanRedo: store?.canRedo == true) == .none)
    }

    CommandGroup(after: .toolbar) {
      // The filters, the columns and the density of «Операции»: the screen keeps only its own
      // buttons on top (the search and «Новая операция»), the rest is here.
      Button(environment.language("operations.menu.filters", table: "Transactions")) {
        OperationsSheetRequest.ask(.showOperationsFilters, with: openWindow)
      }
      // ⇧⌘F: ⌥⌘F is the system's «Find and Replace…», ⌃⌘F full screen, ⌘F the search.
      .keyboardShortcut("f", modifiers: [.command, .shift])
      Button(environment.language("operations.columns", table: "Transactions")) {
        OperationsSheetRequest.ask(.showOperationsColumns, with: openWindow)
      }
      Toggle(
        environment.language("operations.menu.compact", table: "Transactions"),
        isOn: $compactOperations)
      Divider()

      // A new run replaces the one in progress («Recompute во время расчёта отменяет
      // текущий прогон»).
      Button(environment.language("action.recompute")) { compute.run() }
        .keyboardShortcut("r", modifiers: .command)

      // «Сверка» has no button in the toolbar: the toolbar keeps only what belongs to the
      // screen. ⌥⌘R, since ⌘R recounts and ⇧⌘R opens Reports.
      Button(environment.language("action.reconcile")) { environment.showsReconciliation = true }
        .keyboardShortcut("r", modifiers: [.command, .option])
        .disabled(environment.shield.isReadOnly)

      // «Проверить обновления…» where an update can arrive, «Перезапустить» where it cannot; in
      // the store build the page of the app is where updates come from.
      //
      // No shortcut: ⌘⇧R opens Reports, and restarting the application is not something to
      // put one keystroke away from ⌘R anyway.
      Button(UpdateService.title(environment)) { UpdateService.press() }
      if UpdateService.kind == .restartAndStorePage {
        Button(environment.language("action.openStorePage")) { UpdateService.openStorePage() }
      }

      // ⌃⌘F is the system's shortcut for full screen; the app asks for it itself, so it works
      // whichever window of the app is in front.
      Button(environment.language("action.fullScreen")) { AppWindows.toggleFullScreen() }
        .keyboardShortcut("f", modifiers: [.command, .control])

      // «Скрыть суммы»: ⌃⌘H, since ⌘H hides the app and ⌥⌘H the others; ⇧⌘H is free in the
      // system but is Finder's Home, and a habit of the hand is better left to mean one thing.
      Divider()
      Button(PrivacyCommands.amountsTitle(environment)) { environment.amounts.toggle() }
        .keyboardShortcut("h", modifiers: [.command, .control])
      // No shortcut: ⌃⌘Q locks the whole Mac, and that is the stronger habit to keep.
      if PrivacyCommands.offersLockNow(environment.lock) {
        Button(environment.language("privacy.lockNow")) {
          environment.lock.lock(because: .menu)
        }
        .disabled(environment.lock.isLocked)
      }
      // «Только просмотр» goes on freely and off with Touch ID or the password of the Mac.
      Button(
        environment.language(
          environment.shield.isReadOnly ? "privacy.readOnly.menu.off" : "privacy.readOnly.menu.on",
          table: "PrivacyScreens")
      ) {
        let on = !environment.shield.isReadOnly
        Task { await environment.setReadOnly(on) }
      }
      if environment.shield.hasHiddenAccounts {
        Button(
          environment.language(
            environment.shield.isRevealed ? "privacy.hidden.hide" : "privacy.hidden.show",
            table: "PrivacyScreens")
        ) {
          if environment.shield.isRevealed {
            environment.shield.cover()
          } else {
            Task { await environment.revealHiddenAccounts() }
          }
        }
      }
    }

    CommandGroup(after: .textEditing) {
      Button(environment.language("transactions.search", table: "Transactions")) {
        // The search lives in «Операции» of the main window, so ⌘F opens it. The flag waits
        // for the screen: a notification posted now would reach nobody while the screen is
        // still being made, and the first ⌘F would be lost.
        environment.pendingSearchFocus = true
        OperationsScreenOpening.open(with: openWindow)
      }
      .keyboardShortcut("f", modifiers: .command)
    }

    // «Операции», «Аналитика» and «Отчёты» are screens of the main window; ⌘⇧T, ⌘⇧A and ⌘⇧R,
    // the shortcuts the owner has used since 1.0, bring the main window forward on them.
    // «Что если…» is the one window of its own left.
    CommandGroup(before: .windowList) {
      Button(environment.language("window.transactions")) {
        OperationsScreenOpening.open(with: openWindow)
      }
      .keyboardShortcut("t", modifiers: [.command, .shift])
      Button(environment.language("window.analytics")) {
        OperationsScreenOpening.open(.analytics, with: openWindow)
      }
      .keyboardShortcut("a", modifiers: [.command, .shift])
      Button(environment.language("window.reports")) {
        OperationsScreenOpening.open(.reports, with: openWindow)
      }
      .keyboardShortcut("r", modifiers: [.command, .shift])
      Button(environment.language("window.whatIf")) {
        AppWindows.open("whatif", with: openWindow)
      }
      Divider()
    }

    // ⌘1 … ⌘9 in the order of the sidebar (`MainWindow.Section.shortcutIndex`).
    CommandGroup(after: .sidebar) {
      Divider()
      ForEach(MainWindow.Section.allCases) { section in
        Button(environment.language(section.titleKey)) {
          NotificationCenter.default.post(name: .selectSection, object: section.shortcutIndex)
        }
        .keyboardShortcut(
          KeyEquivalent(Character(String(section.shortcutIndex))), modifiers: .command)
      }
    }

    // «Перейти → Команды…» (⌘K): the palette of commands. Every fixed command of the palette is
    // an item of this menu too, so the owner can give it a shortcut of his own in the system
    // keyboard settings (App Shortcuts match a menu item by its title).
    CommandMenu(QuestionsText.t("questions.menu.go", environment)) {
      Button(QuestionsText.t("questions.menu.palette", environment)) {
        NotificationCenter.default.post(name: .showCommandPalette, object: nil)
      }
      .keyboardShortcut("k", modifiers: .command)
      Divider()
      ForEach(PaletteCatalog.menuCommandIds, id: \.self) { id in
        Button(QuestionsText.t("palette.\(id)", environment)) {
          NotificationCenter.default.post(name: .runPaletteCommand, object: id)
        }
      }
    }

    // «Отчёты»: the Reports window, the saved reports and filters, and saving the filters
    // of «Операции» under a name.
    SavedViewsCommands(environment: environment, compute: compute)
  }
}

/// The menu «Отчёты» of the menu bar (the owner's choice for where the saved views live).
struct SavedViewsCommands: Commands {
  @Environment(\.openWindow) private var openWindow
  let environment: AppEnvironment
  let compute: ComputeStore

  var body: some Commands {
    let book = compute.snapshot?.dataset.savedViews ?? SavedViewsBook()
    CommandMenu(QuestionsText.t("questions.menu.reports", environment)) {
      Button(environment.language("window.reports")) {
        OperationsScreenOpening.open(.reports, with: openWindow)
      }
      Divider()
      Section(QuestionsText.t("questions.saved.reports", environment)) {
        ForEach(book.reports) { report in
          Button(report.name) {
            NotificationCenter.default.post(name: .openSavedView, object: report.id)
          }
        }
      }
      Section(QuestionsText.t("questions.saved.filters", environment)) {
        ForEach(book.filters) { filter in
          Button(filter.name) {
            NotificationCenter.default.post(name: .openSavedView, object: filter.id)
          }
        }
      }
      Divider()
      Button(QuestionsText.t("questions.saved.save.filter", environment)) {
        NotificationCenter.default.post(name: .saveOperationsFilter, object: nil)
      }
      Button(QuestionsText.t("questions.saved.manage", environment)) {
        NotificationCenter.default.post(name: .manageSavedViews, object: nil)
      }
    }
  }
}

/// Undo and redo of plain text editing, which belongs to the field the cursor is in.
///
/// AppKit's key window, its first responder and their undo managers all belong to the main
/// actor, and so does everything here: the menu commands that call it are on the main actor
/// already.
@MainActor
enum TextEditingUndo {
  private static var editor: NSTextView? {
    NSApp.keyWindow?.firstResponder as? NSTextView
  }

  /// What ⌘Z takes back.
  enum UndoTarget: Equatable {
    /// The typing in the field the cursor is in.
    case field
    /// The last step of the store.
    case store
    case none
  }

  /// What ⌘Z takes back now, in the key window as it is (`State.current()`).
  static func undoTarget(storeCanUndo: Bool) -> UndoTarget {
    State.current().undoTarget(storeCanUndo: storeCanUndo)
  }

  /// The typing in the focused field goes first. With nothing typed to take back, ⌘Z reaches
  /// the store from a window: the entry line keeps the cursor after a save, and ⌘Z there
  /// takes the saved operation back. From a sheet or a popover it never does: they are
  /// opened over what the last step wrote — a reimbursement lists the parts of the purchase
  /// ⌘Z would purge, an edit sheet holds the operation it would take away — and only their
  /// own typing is theirs to take back.
  static func undoTarget(
    isEditingText: Bool, fieldCanUndo: Bool, storeCanUndo: Bool, inSheet: Bool
  ) -> UndoTarget {
    if isEditingText, fieldCanUndo { return .field }
    guard !inSheet else { return .none }
    return storeCanUndo ? .store : .none
  }

  /// What ⇧⌘Z puts back now, in the key window as it is (`State.current()`).
  static func redoTarget(storeCanRedo: Bool) -> UndoTarget {
    State.current().redoTarget(storeCanRedo: storeCanRedo)
  }

  /// The same rule as ⌘Z, the other way: the typing taken back in the focused field comes
  /// first; from a sheet or a popover the store is never reached; otherwise the last write
  /// ⌘Z took back.
  static func redoTarget(
    isEditingText: Bool, fieldCanRedo: Bool, storeCanRedo: Bool, inSheet: Bool
  ) -> UndoTarget {
    if isEditingText, fieldCanRedo { return .field }
    guard !inSheet else { return .none }
    return storeCanRedo ? .store : .none
  }

  /// Returns true when the keystroke was handled by the text field.
  static func undoInFocusedField() -> Bool {
    guard let manager = editor?.undoManager, manager.canUndo else { return false }
    manager.undo()
    return true
  }

  static func redoInFocusedField() -> Bool {
    guard let manager = editor?.undoManager, manager.canRedo else { return false }
    manager.redo()
    return true
  }
}

struct MainWindow: View {
  let deps: AppDependencies

  /// The window makes its own `OperationActions`; a test hands in the one it holds, so it can
  /// show the selection bar the way a selection does (`MainWindowLayoutTests`). `opensDetails`
  /// is the same idea for the ↓ panel, which a key press cannot reach without a key window,
  /// `selection` for the screen the window opens on, which a click in the sidebar chooses, and
  /// `operations` for what «Операции» holds — the operation in its editor, say.
  init(
    deps: AppDependencies, actions: OperationActions = OperationActions(),
    opensDetails: Bool = false, selection: SidebarItem = .section(.overview),
    operations: OperationsScreenState = OperationsScreenState(), showsBuildBadge: Bool = true
  ) {
    self.deps = deps
    self.opensDetails = opensDetails
    self.showsBuildBadge = showsBuildBadge
    _overviewActions = State(initialValue: actions)
    _selection = State(initialValue: selection)
    _operations = State(initialValue: operations)
  }

  private let opensDetails: Bool
  /// The «DEBUG» badge of the title; the App Store pictures, taken in a Debug test host, drop it.
  private let showsBuildBadge: Bool

  private var environment: AppEnvironment { deps.environment }
  private var store: TransactionsStore { deps.store }
  private var compute: ComputeStore { deps.compute }
  @Environment(\.openWindow) private var openWindow
  @Environment(\.windowWidth) private var windowWidth
  /// What the sidebar has chosen: a section, an account or a group.
  @State private var selection: SidebarItem = .section(.overview)
  @State private var sidebar = MainSidebarVisibility()
  /// The account this window last gave the entry line; `nil` for none.
  @State private var focusGiven: UUID?
  /// Whether this is the window the owner works in.
  @Environment(\.appearsActive) private var appearsActive
  /// The selection of the Overview list and everything opened from it. It lives here
  /// because its bar floats in the entry bar and its sheets hang on the window's root.
  @State private var overviewActions: OperationActions
  /// The filters, the search and the editor of «Операции», kept while another screen is shown.
  @State private var operations: OperationsScreenState
  /// The reminders of the day, shown once, and the due dates passed and unpaid, asked about
  /// once a launch.
  @State private var remindersShown: RemindersShown?
  /// The list of conflicts of the exchange with the other devices, over the window.
  @State private var showsConflicts = false
  /// The form of a new operation folded into the round «+» of a narrow window, and open over
  /// the content or not.
  @State private var formPresence = EntryFormPresence()

  struct RemindersShown: Identifiable {
    let reminders: [Reminder]
    /// The sheet opens with the overdue due dates on top.
    var asksOverdue = false
    var id: Int {
      var hasher = Hasher()
      hasher.combine(reminders)
      hasher.combine(asksOverdue)
      return hasher.finalize()
    }
  }

  /// The day the reminders were last shown, per data set: the owner's are never spent on a
  /// set of synthetic data.
  private static var remindersShownKey: String {
    "reminders.shownOn" + (AppPaths.dataSet.map { ".\($0.rawValue)" } ?? "")
  }

  /// Changes when the reminders of the pipeline are counted.
  private var remindersDay: Date? {
    if case .ready(_, let at) = compute.states.reminders { return at }
    return nil
  }

  /// The entry line of the app puts a new operation on the account this window shows.
  private func pointEntryLine(at chosen: SidebarItem) {
    focusGiven = chosen.focusedAccountId
    environment.focusedAccountId = chosen.focusedAccountId
  }

  /// The reminders of the day once a day, and the due dates passed and unpaid at every launch
  /// (`RemindersPresentation`).
  private func showRemindersOnce() {
    guard case .ready(let reminders, _) = compute.states.reminders,
      !AppEnvironment.isTestHost, remindersShown == nil,
      // One question at a time: the setup of the accounts is answered first, then the offer
      // of a report after a crash, then the currencies the bank does not publish, and the
      // reminders follow.
      !asksSetup, !environment.offersProblemReport, environment.currenciesMissingAtBank.isEmpty
    else { return }
    let today = environment.today.iso
    let defaults = UserDefaults.standard
    let overdue = compute.snapshot?.planning.overdue ?? []
    guard
      let shown = RemindersPresentation.decide(
        daily: reminders, overdue: overdue,
        shownToday: defaults.string(forKey: Self.remindersShownKey) == today,
        askedThisLaunch: environment.overdueAskedThisLaunch,
        suppressed: LaunchOptions.current.suppressesReminders, locked: environment.lock.isLocked)
    else { return }
    if shown.marksDailyShown { defaults.set(today, forKey: Self.remindersShownKey) }
    if shown.asksOverdue {
      environment.overdueAskedThisLaunch = true
      AppLog.info(
        "reminders.overdue.asked", .ui, "the overdue due dates were asked about",
        [
          LogPair("scheduled", .count(overdue.filter { !$0.isDebt }.count)),
          LogPair("debts", .count(overdue.filter(\.isDebt).count)),
        ])
    }
    remindersShown = RemindersShown(reminders: shown.daily, asksOverdue: shown.asksOverdue)
  }

  /// «Разобрать…» of the free sum: the overdue section alone, whatever was asked at launch.
  private func showOverdue() {
    guard environment.showsOverdue else { return }
    environment.showsOverdue = false
    guard remindersShown == nil else { return }
    remindersShown = RemindersShown(reminders: [], asksOverdue: true)
  }

  var body: some View {
    NavigationSplitView(
      columnVisibility: Binding(get: { sidebar.visibility }, set: { sidebar.choose($0) })
    ) {
      MainSidebar(selection: $selection)
        .navigationSplitViewColumnWidth(min: 190, ideal: SidebarMetrics.width, max: 280)
        // Every column of a split view is laid out in a host of its own, and on macOS 26 a
        // host of its own does not always get the environment of the scene — the crash of
        // 19.09 in the inspector, and the journal line `dependencies.missing … DayList.swift`
        // of 21.09 in this window. The window holds the dependencies as a value, so it hands
        // them over again here; below the root nothing has to trust the environment.
        .appDependencies(deps, account: selectedAccountAccent)
    } detail: {
      HStack(spacing: 0) {
        // The entry bar takes its width from the whole window, and the detail column it
        // floats over only keeps it clear of its sides.
        GeometryReader { proxy in
          content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .environment(\.overviewRoom, proxy.size.width)
            .themedWindowBackground()
            // The tutorial's strip: «Учебный режим · 3 из 10», the tasks, the way out.
            .safeAreaInset(edge: .top, spacing: 0) {
              if guide.isTutorial, environment.state == .ready { TutorialBar(guide: guide) }
            }
            // The training data are on: nothing below is the owner's, and the way back is here.
            .safeAreaInset(edge: .top, spacing: 0) {
              if DemoDataMode.isOn(), environment.state == .ready { DemoDataBanner() }
            }
            // The trip that is on, its day's allowance, and the card of the return.
            .safeAreaInset(edge: .top, spacing: 0) {
              if environment.state == .ready { TripBanner() }
            }
            // Records another device changed apart from this one, waiting for the owner.
            .safeAreaInset(edge: .top, spacing: 0) {
              if environment.state == .ready { SyncConflictsStrip(showsList: $showsConflicts) }
            }
            // The bar floats over the last rows and keeps them clear of it. The room it needs
            // is left to the safe area and never measured back into `@State`: a height handed
            // back into the layout of its own branch is what kept the window of Transactions
            // asking for another Update Constraints pass until AppKit threw.
            .safeAreaInset(edge: .bottom, spacing: 0) {
              entryDock(detailWidth: proxy.size.width)
            }
            // The root of the screen: the selection bar reports its frame in this space, and
            // the sheets, popovers and confirmations of the list hang here, not on its rows.
            .coordinateSpace(.named(OperationActions.coordinateSpace))
            .operationPresentations(overviewActions)
            .guideOverlay(guide, toolbar: true)
        }
        // The form of a new operation, when the owner chose it in Settings → «Ввод»: a column
        // of its own at the right, always there, in place of the line (`EntryStyle.form`) — as
        // long as the window holds the content beside it (`EntryFormDock`).
        if formPlacement == .docked, showsTheForm {
          Divider()
          entryForm
        }
      }
      // In a narrower window the form folds into a round «+» in the corner; the «+» or ⌘N
      // opens it over the content, which stays as it was laid out under it.
      .overlay(alignment: .bottomTrailing) { foldedFormPlus }
      .overlay(alignment: .trailing) { floatingForm }
      .animation(.snappy, value: formPresence)
      // The other column of the same split, for the same reason.
      .appDependencies(deps, account: selectedAccountAccent)
    }
    // On an account's screen the window — toolbar included — takes the account's colour.
    .accountWindowTint(selectedAccountAccent)
    .navigationTitle(windowTitle)
    .mainContentAccessibility(windowTitle)
    .onChange(of: windowWidth, initial: true) { _, width in sidebar.resize(to: width) }
    // The menu remains usable while the native sidebar has no visible host. The sidebar
    // also accepts this notification when hosted independently of the main window.
    .onReceive(NotificationCenter.default.publisher(for: .selectSection)) { note in
      guard let index = note.object as? Int,
        let chosen = MainWindow.Section.allCases.first(where: { $0.shortcutIndex == index })
      else { return }
      selection = .section(chosen)
    }
    .modifier(EntryFormFolding(presence: $formPresence, placement: formPlacement))
    // Closing it quits the app; the secondary windows stand over it in full screen
    // (`AppWindows`).
    .appWindow(.main)
    // Notifications, Spotlight and «Открыть в новом окне» follow what this window shows.
    .macFeatures(deps)
    .focusedSceneValue(\.sidebarSelection, selection)
    // ⌘K, the question sheet, filters set by an answer or a saved view, and the saved views.
    .questionsHost(deps: deps, operations: operations)
    .navigationSubtitle(RecomputeText.subtitle(compute: compute, environment: environment))
    .journalsSection(selection.journalToken, in: .main)
    // The cards of the first launch, of «Что нового» or of the Help menu.
    // Like every question the app raises by itself, never over the cover of the locked app.
    .sheet(item: environment.lock.presenting(Bindable(guide).cards)) { scenario in
      GuideCardsView(scenario: scenario) { skipped in
        guide.cardsDone(version: Self.version, skipped: skipped)
      }
      .appDependencies(deps)
    }
    .modifier(GuideWhereToClickKeys(guide: guide))
    .onChange(of: environment.state, initial: true) { _, state in
      guard state == .ready else { return }
      guide.begin(
        databaseInUse: environment.accountSetup != nil, version: Self.version,
        dataSet: FirstRunMemory.questionsDataSet)
    }
    // The tutorial's tasks are found done by what the data holds after every change.
    .onChange(of: compute.generation, initial: true) { _, _ in
      if let dataset = compute.snapshot?.dataset { guide.check(dataset) }
      // The badges earned are written, the reminder of the evening is routed.
      HabitAwards.check(compute.snapshot, environment: environment)
    }
    // ↓ in the entry line over a screen without a list: «Операции» opens and takes it.
    .onReceive(NotificationCenter.default.publisher(for: .walkOperationsList)) { _ in
      guard environment.state == .ready, !selection.listsOperations else { return }
      selection = .section(.operations)
      Task { @MainActor in
        try? await Task.sleep(for: .milliseconds(150))
        NotificationCenter.default.post(name: .walkOperationsList, object: nil)
      }
    }
    .task {
      LaunchWindows.open(with: openWindow, today: environment.today)
      // `--open transactions` opened a window of its own once; it is a screen of this one now.
      if LaunchOptions.current.windows.contains(.transactions) {
        selection = .section(.operations)
      }
      // `--open analytics,reports` opened windows of their own once; they are sections now.
      if LaunchOptions.current.windows.contains(.analytics) { selection = .section(.analytics) }
      if LaunchOptions.current.windows.contains(.reports) { selection = .section(.reports) }
      if let name = LaunchOptions.current.section, let chosen = Section.named(name) {
        selection = .section(chosen)
      }
    }
    // The entry line puts a new operation on the account whose screen is open, in the window
    // the owner works in: a choice made here, or this window coming to the front, gives it the
    // account; a window closed takes back only the account it gave, never another window's.
    .onChange(of: selection, initial: true) { _, chosen in pointEntryLine(at: chosen) }
    .onChange(of: appearsActive) { _, active in
      if active { pointEntryLine(at: selection) }
    }
    .onDisappear {
      if environment.focusedAccountId == focusGiven { environment.focusedAccountId = nil }
    }
    // An account or a group archived, merged away or deleted — here, in the settings or by
    // ⌘Z — takes its screen along, and the window goes back to Overview.
    .onChange(of: compute.generation) { _, _ in leaveWhatIsGone() }
    // Sheets are laid out by hosts of their own: they get the dependencies handed over.
    .sheet(
      isPresented: Binding(
        get: { environment.showsReconciliation },
        set: { environment.showsReconciliation = $0 })
    ) {
      ReconcileSheet().appDependencies(deps)
    }
    // Statements: from the File menu, or files dropped on the window.
    .statementImportSheet(deps)
    .migrationSheet(deps)
    .receiptSheet(deps)
    .privacySheets(deps)
    .sheet(isPresented: environment.lock.presenting($showsConflicts)) {
      if let sync = environment.sync {
        ConflictsSheet(coordinator: sync).appDependencies(deps)
      }
    }
    .sheet(
      isPresented: Binding(
        get: { environment.showsTrip },
        set: { environment.showsTrip = $0 })
    ) {
      TripStartSheet().appDependencies(deps)
    }
    .sheet(item: environment.lock.presenting($remindersShown)) { shown in
      RemindersSheet(reminders: shown.reminders, asksOverdue: shown.asksOverdue) {
        selection = .section($0)
      }
      .appDependencies(deps)
    }
    // After the reminders, one at a time: the debts made before 1.9, the offer of
    // self-employment.
    .launchQuestions(
      deps,
      waits: remindersShown != nil || compute.states.reminders.phase == .calculating || asksSetup
        || environment.offersProblemReport || !environment.currenciesMissingAtBank.isEmpty
    )
    .onChange(of: environment.showsOverdue) { _, _ in showOverdue() }
    // A restore or an import this launch could not put in place: said once, with the way on,
    // instead of tried again in silence at every launch. This alert and the two after it wait
    // for the setup of the accounts, the first question of the window.
    .alert(
      environment.language("replacement.notApplied.title"),
      isPresented: Binding(
        get: {
          environment.lock.lets(
            AccountSetupOffer.lets(
              environment.replacementProblem == .notApplied, asksSetup: asksSetup))
        },
        set: { if !$0, !environment.lock.isLocked { environment.replacementProblem = nil } })
    ) {
      Button(environment.language("action.retry")) { AppRestart.relaunch() }
      Button(environment.language("replacement.giveUp"), role: .destructive) {
        AppPaths.discardPendingReplacement()
      }
    } message: {
      Text(verbatim: environment.language("replacement.notApplied.message"))
    }
    // A restore or an import whose database this build would not open: it was not put in
    // place, and the data there was is open.
    .alert(
      environment.language("replacement.refused.title"),
      isPresented: Binding(
        get: {
          environment.lock.lets(
            AccountSetupOffer.lets(environment.replacementProblem == .refused, asksSetup: asksSetup)
          )
        },
        set: { if !$0, !environment.lock.isLocked { environment.replacementProblem = nil } })
    ) {
      Button(environment.language("action.ok")) {}
    } message: {
      Text(verbatim: environment.language("replacement.refused.message"))
    }
    // «После импорта приложение просит заново выбрать папку для копий бэкапов».
    .alert(
      environment.language("backups.afterImport.title", table: "Settings"),
      isPresented: Binding(
        get: {
          environment.lock.lets(
            AccountSetupOffer.lets(environment.asksForMirrorFolder, asksSetup: asksSetup))
        },
        set: { if !$0, !environment.lock.isLocked { environment.asksForMirrorFolder = false } })
    ) {
      Button(environment.language("settings.backups.choose", table: "Settings")) {
        // After the alert is gone: the panel is modal of its own.
        Task { @MainActor in BackupSettingsView.chooseAfterImport(in: environment) }
      }
      Button(environment.language("backups.afterImport.later", table: "Settings"), role: .cancel) {}
    } message: {
      Text(verbatim: environment.language("backups.afterImport.message", table: "Settings"))
    }
    .onChange(of: remindersDay) { _, _ in showRemindersOnce() }
    // What waited for the unlock is asked now: the reminders, and an archive from Finder.
    .onChange(of: environment.lock.isLocked) { _, locked in
      guard !locked else { return }
      showRemindersOnce()
      Task { @MainActor in ArchiveImportFlow.resumeDeferred(in: environment) }
    }
    // An archive double-clicked in Finder before the database opened waits for the start to be
    // over. After this update: its questions are modal alerts of their own.
    .onChange(of: environment.state, initial: true) { _, _ in
      Task { @MainActor in ArchiveImportFlow.resumeDeferred(in: environment) }
    }
    // The first question of the window: the setup of the accounts, while it is due.
    .modifier(AccountSetupOffer(deps: deps))
    .onChange(of: asksSetup) { _, asks in
      if !asks { showRemindersOnce() }
    }
    // The offer of a report waits for the start, for an archive from Finder and for the
    // setup: raised before the window knows whether the setup comes, it would be taken down
    // by the sheet with the report it led to. It hangs on a view of its own behind the
    // window, so the window's content keeps its identity when the offer comes.
    .background {
      if AccountSetupOffer.letsReportOffer(environment, setupIsUp: asksSetup) {
        Color.clear.modifier(ProblemReportOffer(deps: deps))
      }
    }
    .onChange(of: environment.offersProblemReport) { _, offers in
      if !offers { showRemindersOnce() }
    }
    .modifier(CurrencyNotice(deps: deps, waits: remindersShown != nil || asksSetup))
    .onChange(of: environment.currenciesMissingAtBank) { _, missing in
      if missing.isEmpty { showRemindersOnce() }
    }
  }

  /// The width of the form of a new operation at the right of the window.
  static let entryFormWidth: CGFloat = EntryFormDock.width

  /// Where the form stands in this window now: docked, folded into the «+», or not at all.
  private var formPlacement: EntryFormDock.Placement {
    EntryFormDock.placement(style: environment.entryStyle, windowWidth: windowWidth)
  }

  /// The form can be shown at all: the data is open and the app is not read-only.
  private var showsTheForm: Bool {
    environment.state == .ready && !environment.shield.isReadOnly
  }

  /// The form of a new operation, in its column or over the content.
  private var entryForm: some View {
    EntryBar(
      windowWidth: windowWidth, detailWidth: 0, style: .form, operations: overviewActions
    ) { EmptyView() }
    .frame(width: Self.entryFormWidth)
    .frame(maxHeight: .infinity)
    .background(.background)
    // A root of the guide of its own: the quick line of the form is cut out of its shade.
    .guideOverlay(guide)
  }

  /// The round «+» of the folded form, 20 from the corner.
  @ViewBuilder
  private var foldedFormPlus: some View {
    if formPresence.showsPlus, showsTheForm {
      EntryPlusButton(
        diameter: EntryPlusMetrics.macDiameter,
        label: environment.language("entry.form.plus", table: "Entry"),
        help: environment.language("entry.form.plus.help", table: "Entry")
      ) {
        formPresence.apply(.plusTapped)
        EntryFormFolding.focusTheFormSoon($formPresence)
      }
      .padding(EntryPlusMetrics.macMargin)
      .transition(.scale.combined(with: .opacity))
    }
  }

  /// The folded form opened over the right of the content, with its shadow to the left; Esc
  /// folds it.
  @ViewBuilder
  private var floatingForm: some View {
    if formPresence.floats, showsTheForm {
      entryForm
        .shadow(
          color: .black.opacity(EntryPlusMetrics.formShadowOpacity),
          radius: EntryPlusMetrics.formShadowRadius / 2, x: EntryPlusMetrics.formShadowX
        )
        .onExitCommand { formPresence.apply(.escaped) }
        .transition(.move(edge: .trailing))
    }
  }

  /// The guide of this Mac: the cards, the tutorial and «Показать, куда нажимать».
  private var guide: GuideStore { GuideStore.shared }

  /// The version of the app, as «Что нового» counts them.
  static var version: String {
    Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0"
  }

  /// What stands at the bottom of the list: the entry line with the selection bar in its glass
  /// container, or — with the form at the side, which has no line to carry it — the selection bar
  /// alone.
  @ViewBuilder
  private func entryDock(detailWidth: CGFloat) -> some View {
    switch environment.entryStyle {
    case .line where environment.shield.isReadOnly:
      // Nothing can be typed, so the line is not there; the strip says why and how to leave.
      ReadOnlyStrip()
    case .line where selection.section?.showsEntryLine == false:
      EmptyView()
    case .line:
      EntryBar(
        windowWidth: windowWidth, detailWidth: detailWidth, opensDetails: opensDetails
      ) {
        if showsOperations {
          SelectionBar(actions: overviewActions)
        }
      }
      // The selection bar morphs out of the capsule and back only inside an animated
      // change, and the selection changes in many places — the native list, ×, Esc, a
      // popover, a deletion — besides a large write that holds the bar with nothing
      // selected. Animating by its visibility here covers them all, moves the chips
      // above it smoothly, and leaves a selection that merely grows alone.
      .animation(.snappy, value: showsSelectionBar)
    case .form:
      if showsSelectionBar, !environment.shield.isReadOnly {
        SelectionDock(actions: overviewActions)
          .transition(.opacity.combined(with: .move(edge: .bottom)))
      }
    }
  }

  @ViewBuilder
  private var content: some View {
    switch environment.state {
    case .starting:
      ProgressView()
    case .failed(let failure):
      DatabaseFailureView(failure: failure, deps: deps)
    case .ready:
      switch selection {
      case .section(.overview): OverviewView(actions: overviewActions)
      case .section(.operations):
        OperationsScreen(deps: deps, actions: overviewActions, state: operations)
      case .section(.planning): PlanningView()
      case .section(.debts): DebtsView()
      case .section(.calendar): CalendarView(actions: overviewActions)
      case .section(.capital): CapitalView { selection = .account($0) }
      case .section(.purchases): PurchasesScreen()
      // Handed the dependencies explicitly: a column of the split view is a host of its own.
      case .section(.analytics): AnalyticsWindow(deps: deps, embedded: true)
      case .section(.reports): ReportsWindow(deps: deps, embedded: true)
      case .account(let id):
        AccountScreen(accountId: id, actions: overviewActions)
          .id(id)
      case .group(let id):
        GroupScreen(scope: .group(id), actions: overviewActions) { selection = .account($0) }
          .id(id)
      case .bank(let id):
        BankScreen(bankId: id)
          .id(id)
      case .allAccounts:
        GroupScreen(scope: .summary, actions: overviewActions) { selection = .account($0) }
      }
    }
  }

  /// The colour of the account on screen, if it has one: the window tints itself with it.
  private var selectedAccountAccent: AccountAccent? {
    WindowTint.accent(of: selection, in: compute.snapshot?.planning.accounts)
  }

  /// Back to Overview when the account or the group on screen is no longer among the live ones
  /// the sidebar lists. Judged by the data once it is there, never before.
  private func leaveWhatIsGone() {
    guard let accounts = compute.snapshot?.planning.accounts else { return }
    let live = Set(accounts.sections.flatMap(\.accounts).map(\.account.id))
    let groups = Set(accounts.sections.compactMap(\.group?.id))
    if let fallback = selection.fallback(liveAccounts: live, liveGroups: groups) {
      selection = fallback
    }
  }

  /// The setup of the accounts is on screen — asked by the window or opened from the card of
  /// Overview: every other question of the window waits.
  private var asksSetup: Bool { AccountSetupOffer.isUp(environment) }

  /// Overview, or the screen of an account or of a group: operations are listed and selected
  /// there, and the selection bar floats in the entry bar.
  private var showsOperations: Bool {
    environment.state == .ready && selection.listsOperations
  }

  /// A selection, or a large write landing with nothing selected (`SelectionBar.Form`).
  private var showsSelectionBar: Bool {
    showsOperations
      && SelectionBar.form(
        selection: overviewActions.selection, writing: store.isWritingInBackground) != .hidden
  }

  // The toolbar holds no button of its own: what stands at the top of a screen are its own
  // buttons, in its header («Изменить», «Поездка», «Новая операция» on Overview). Sections are
  // in the sidebar; «Добавить» (⌘N), the palette (⌘K), «Я в поездке», «Сверка» (⌥⌘R),
  // «Экспорт», «Пересчитать» (⌘R), «Скрыть суммы» (⌃⌘H), «Обновления» and «Настройки» (⌘,) are
  // items of the menu bar.

  /// «OhMyMoney — DEBUG», and the data set when one is open: «OhMyMoney — DEBUG · SAMPLE», or
  /// «OhMyMoney — BENCH» in Release. Synthetic data is never taken for the real one.
  private var windowTitle: String {
    var badges: [String] = []
    #if DEBUG
      if showsBuildBadge { badges.append(environment.language("common.debugBadge")) }
    #endif
    if let dataSet = AppPaths.dataSet {
      badges.append(
        dataSet == .learn
          ? environment.language("guide.tutorial.badge", table: "Guide") : dataSet.badge)
    }
    let name = environment.language("app.name")
    return badges.isEmpty ? name : "\(name) — \(badges.joined(separator: " · "))"
  }
}

/// The form of a new operation follows the window: it docks, folds or goes with the width and
/// the choice in Settings; ⌘N, «Новая операция» or the palette open it when folded, and a save
/// folds it back.
private struct EntryFormFolding: ViewModifier {
  @Binding var presence: EntryFormPresence
  let placement: EntryFormDock.Placement

  func body(content: Content) -> some View {
    content
      .onChange(of: placement, initial: true) { _, placement in
        presence.apply(.placementChanged(placement))
      }
      // The form, made just now, then takes the request itself.
      .onReceive(NotificationCenter.default.publisher(for: .focusEntryLine)) { _ in
        guard presence.showsPlus else { return }
        presence.apply(.newEntryRequested)
        Self.focusTheFormSoon($presence)
      }
      .onReceive(NotificationCenter.default.publisher(for: .entryFormSaved)) { _ in
        presence.apply(.saved)
      }
  }

  /// The form opened from the «+» is made only now: once it is there, it gets the request for
  /// a new operation and puts the keyboard in its quick line.
  static func focusTheFormSoon(_ presence: Binding<EntryFormPresence>) {
    Task { @MainActor in
      try? await Task.sleep(for: .milliseconds(150))
      guard presence.wrappedValue.floats else { return }
      NotificationCenter.default.post(name: .focusEntryLine, object: nil)
    }
  }
}

/// Measures the window once, at the root of the scene, and hands the width down.
private struct WindowWidthReader: ViewModifier {
  @State private var width: CGFloat = 0

  func body(content: Content) -> some View {
    content
      .environment(\.windowWidth, width)
      .measuredWidth($width)
  }
}

extension View {
  fileprivate func measuresWindowWidth() -> some View {
    modifier(WindowWidthReader())
  }
}

struct SecondaryWindow<Content: View>: View {
  @Dependency(\.environment) private var environment
  let titleKey: String
  /// The id of the scene; with one, the window is marked as a secondary window of the app
  /// (`AppWindows`). A test hosting the content in a window of its own gives none.
  var scene: String?
  /// The narrowest the window may be (`contentMinSize`). It is never below what the content
  /// asks for: a window narrower than its content lays the content out wider than itself and
  /// cuts it off at both edges. And AppKit shows a sidebar inside the window only while the
  /// window, less the sidebar, stays at least this wide — narrower, showing the sidebar widens
  /// the window by its width for good.
  var minWidth: CGFloat
  @ViewBuilder let content: Content

  init(
    titleKey: String, scene: String? = nil, minWidth: CGFloat = 720,
    @ViewBuilder content: () -> Content
  ) {
    self.titleKey = titleKey
    self.scene = scene
    self.minWidth = minWidth
    self.content = content()
  }

  var body: some View {
    content
      .frame(minWidth: minWidth, minHeight: 480)
      .navigationTitle(environment.language(titleKey))
      .background {
        if let scene { Color.clear.appWindow(.secondary(scene: scene)) }
      }
  }
}

extension View {
  /// The content of the main window as one named container for VoiceOver and UI tests.
  /// A function of its own: in the long chain of the window these three are too much for the
  /// type checker.
  fileprivate func mainContentAccessibility(_ title: String) -> some View {
    accessibilityElement(children: .contain)
      .accessibilityLabel(Text(verbatim: title))
      .accessibilityIdentifier("main.content")
  }
}
