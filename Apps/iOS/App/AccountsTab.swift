import AppCore
import SwiftUI

/// «Счета»: the list of banks, accounts and groups of the Mac sidebar, and the screen of what
/// is chosen. A phone pushes the screen; a regular-width window shows the cards of the design.
struct AccountsTab<Entry: View>: View {
  let deps: AppDependencies
  /// Where a request for an account or a group, from any screen, lands.
  let router: PhoneRouter
  let actions: OperationActions
  @ViewBuilder let entry: Entry

  @Environment(\.appTheme) private var theme
  @Environment(\.horizontalSizeClass) private var sizeClass
  @State private var model = AccountsSidebarModel()
  @State private var selection: SidebarItem = .allAccounts
  @State private var shown: SidebarItem?

  private var environment: AppEnvironment { deps.environment }

  /// A tap on a card opens that screen, also when it is the one chosen before.
  private var openingSelection: Binding<SidebarItem> {
    Binding(
      get: { selection },
      set: {
        selection = $0; shown = $0
      })
  }

  private var showsDetail: Binding<Bool> {
    Binding(get: { shown != nil }, set: { if !$0 { shown = nil } })
  }

  init(
    deps: AppDependencies, router: PhoneRouter, actions: OperationActions,
    @ViewBuilder entry: () -> Entry
  ) {
    self.deps = deps
    self.router = router
    self.actions = actions
    self.entry = entry()
  }

  var body: some View {
    Group {
      if sizeClass == .regular {
        // The tablet shows the cards of the design (two columns in a wide window, one in a narrow
        // one); a card opens the screen of its account or group, pushed over them. A navigation
        // stack extends under the safe area at the side, so it is held to what the reader sees:
        // the part of the window inside the safe area.
        GeometryReader { proxy in
          NavigationStack {
            PhoneContent(deps: deps, actions: actions) {
              if environment.state == .ready {
                AccountCardsSection(model: model, selection: openingSelection, pad: true)
                  .accountsSidebarPresentations(model, selection: openingSelection)
              }
            } entry: {
              entry
            }
            .navigationTitle(environment.language("accounts.section.accounts", table: "Accounts"))
            .navigationBarTitleDisplayMode(.inline)
            .phoneToolbar(deps: deps, router: router)
            .navigationDestination(isPresented: showsDetail) { accountContent }
          }
          .padding(.trailing, proxy.safeAreaInsets.trailing)
          .frame(width: proxy.size.width, height: proxy.size.height)
        }
      } else {
        NavigationSplitView {
          sidebar
        } detail: {
          accountContent
        }
      }
    }
    .appDependencies(deps)
    .onChange(of: selection) { _, new in shown = new }
    .onChange(of: router.accountsSelection, initial: true) { _, asked in
      guard let asked else { return }
      selection = asked
      shown = asked
      router.accountsSelection = nil
    }
  }

  /// The list of accounts: on a phone under the page header of the design, with the navigation
  /// bar hidden (a screen pushed over it keeps the system bar and its way back); on a tablet
  /// under the system bar.
  @ViewBuilder
  private var sidebar: some View {
    if sizeClass == .compact {
      VStack(spacing: 0) {
        PhoneScreenHeader(
          title: environment.language("accounts.section.accounts", table: "Accounts"),
          deps: deps, router: router)
        Text(verbatim: environment.language("accounts.summary.subtitle", table: "Accounts"))
          .appFont(.system(size: AccountCardsMetrics.captionSize))
          .foregroundStyle(theme.contentSecondary)
          .frame(maxWidth: .infinity, alignment: .leading)
          .padding(.horizontal, PhoneMetrics.screenMargin)
        accountsList
          .listStyle(.plain)
          .listRowSpacing(0)
          // The last cards scroll out from under the round «+», as the pages of the other
          // tabs do (`PhoneContent`).
          .contentMargins(.bottom, PhoneEntryButton.scrollClearance, for: .scrollContent)
      }
      .toolbarVisibility(.hidden, for: .navigationBar)
      // The list is what a phone shows until an account is opened: the line the «+» brings up
      // stands under it then, and under the screen of the account once that is pushed.
      .safeAreaInset(edge: .bottom, spacing: 0) {
        if shown == nil { entry }
      }
      .modifier(PhoneBarRoom())
    } else {
      accountsList
        .navigationTitle(environment.language("accounts.section.accounts", table: "Accounts"))
        .phoneToolbar(deps: deps, router: router)
    }
  }

  private var accountsList: some View {
    List(
      selection: Binding<SidebarItem?>(
        get: { shown },
        set: {
          shown = $0
          if let chosen = $0 { selection = chosen }
        })
    ) {
      if environment.state == .ready {
        if sizeClass == .compact {
          AccountCardsSection(model: model, selection: $selection)
        } else {
          AccountsSidebarSection(model: model, selection: $selection)
        }
      }
    }
    .accountsSidebarPresentations(model, selection: $selection)
  }

  private var accountContent: some View {
    PhoneContent(deps: deps, actions: actions) {
      detail
    } entry: {
      // A phone's list holds the line until an account is pushed (`sidebar`): one line at a time.
      if sizeClass == .regular || shown != nil { entry }
    }
  }

  @ViewBuilder
  private var detail: some View {
    switch shown ?? selection {
    case .account(let id):
      AccountScreen(accountId: id, actions: actions).id(id)
    case .group(let id):
      GroupScreen(scope: .group(id), actions: actions) { shown = .account($0) }.id(id)
    case .bank(let id):
      BankScreen(bankId: id).id(id)
    default:
      GroupScreen(scope: .summary, actions: actions) { shown = .account($0) }
    }
  }
}
