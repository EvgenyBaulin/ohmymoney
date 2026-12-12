import AppCore
import SwiftUI

#if canImport(AppKit)
  import AppKit
#endif

/// Settings → «Ввод»: how a new operation is filled in — the line at the bottom of the window,
/// or the form of every field at the right, without a line and without suggestions — and the
/// order of the fields of the ↓ panel. The panel of the entry line, the form and the editor of a
/// saved operation lay their rows in it, and Tab walks them in it. A preference of the owner's,
/// like the theme: kept in `UserDefaults`, carried by the transfer archive, not a step of ⌘Z.
struct EntrySettingsView: View {
  @Dependency(\.environment) private var environment
  /// Read again whenever the app comes back to the front: the owner may have just turned
  /// «Навигация с клавиатуры» on in System Settings.
  @Environment(\.themeSurfaces) private var surfaces
  @Environment(\.scenePhase) private var scenePhase
  @State private var appleModelAvailability = AppleInputHinter().availability
  @State private var fullKeyboardAccess = PanelTabOrder.fullKeyboardAccess

  /// 18 between the blocks on the Mac, as drawn; 10 on a phone and a tablet.
  private static var blockSpacing: CGFloat {
    #if os(macOS)
      SettingsControlMetrics.blockGap
    #else
      10
    #endif
  }

  var body: some View {
    VStack(alignment: .leading, spacing: Self.blockSpacing) {
      let words = EntryStyleWords.of(tablet: EntryStyleWords.isTablet)
      #if os(macOS)
        // The design's card (Figma 61:29927): rows of 16 × 11, name 13 medium, switch at the right.
        SettingsCard {
          SettingsCardRow(title: t(words.label), showsDivider: false, compact: true) {
            FieldMenu(
              selection: Binding(
                get: { environment.entryStyle }, set: { environment.entryStyle = $0 }),
              title: t(environment.entryStyle == .line ? words.line : words.form),
              label: t(words.label), plated: true
            ) {
              choice(words.line, detail: words.lineDetail).tag(EntryStyle.line)
              choice(words.form, detail: words.formDetail).tag(EntryStyle.form)
            }
            .labelsHidden()
            .fixedSize()
            .accessibilityIdentifier("settings.entry.style")
          }

        }
        hint(words.hint)
      #else
        Picker(
          selection: Binding(
            get: { environment.entryStyle }, set: { environment.entryStyle = $0 })
        ) {
          choice(words.line, detail: words.lineDetail).tag(EntryStyle.line)
          choice(words.form, detail: words.formDetail).tag(EntryStyle.form)
        } label: {
          Text(verbatim: t(words.label))
        }
        .pickerStyle(.menu)
        .fixedSizeUnlessLargeText()
        .accessibilityIdentifier("settings.entry.style")
        hint(words.hint)
        Toggle(
          t("settings.entry.chips"),
          isOn: Binding(
            get: { environment.entryChipsShown }, set: { environment.entryChipsShown = $0 })
        )
        .phoneToggleRow()
        .accessibilityIdentifier("settings.entry.chips")
        Toggle(
          t("settings.entry.historyHints"),
          isOn: Binding(
            get: { environment.entryHistoryHintsShown },
            set: { environment.entryHistoryHintsShown = $0 })
        )
        .phoneToggleRow()
        .accessibilityIdentifier("settings.entry.historyHints")
        hint("settings.entry.hintsHint")
      #endif
      SmallPurchaseLimitField()

      #if os(macOS)
        Text(verbatim: t("settings.entry.order"))
          .appFont(AppFont.system(size: 13, weight: .semibold))
      #endif
      List {
        Section {
          ForEach(environment.entryFieldOrder, id: \.self) { field in
            row(field)
          }
          .onMove { source, destination in
            EntrySettingsActions.move(environment, from: source, to: destination)
          }
        } header: {
          #if os(macOS)
            EmptyView()
          #else
            Text(verbatim: t("settings.entry.order")).settingsHeaderStyle()
          #endif
        }
      }
      .frame(minHeight: 200)
      #if os(macOS)
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(surfaces.card, in: .rect(cornerRadius: SettingsCardMetrics.radius))
        .overlay {
          RoundedRectangle(cornerRadius: SettingsCardMetrics.radius)
            .strokeBorder(surfaces.cardBorder, lineWidth: SettingsCardMetrics.hairline)
        }
      #endif

      HStack {
        Button(t("settings.entry.reset")) { EntrySettingsActions.reset(environment) }
          .disabled(EntryFieldOrder.isStandard(environment.entryFieldOrder))
        Spacer()
      }
      #if os(macOS)
        DisclosureGroup(t("settings.entry.additional")) {
          SettingsCard {
            SettingsCardRow(title: t("settings.entry.chips"), compact: true) {
              Toggle(
                "",
                isOn: Binding(
                  get: { environment.entryChipsShown }, set: { environment.entryChipsShown = $0 })
              )
              .labelsHidden().toggleStyle(.switch)
              .accessibilityLabel(Text(verbatim: t("settings.entry.chips")))
              .accessibilityIdentifier("settings.entry.chips")
            }
            SettingsCardRow(
              title: t("settings.entry.historyHints"), showsDivider: false, compact: true
            ) {
              Toggle(
                "",
                isOn: Binding(
                  get: { environment.entryHistoryHintsShown },
                  set: { environment.entryHistoryHintsShown = $0 })
              )
              .labelsHidden().toggleStyle(.switch)
              .accessibilityLabel(Text(verbatim: t("settings.entry.historyHints")))
              .accessibilityIdentifier("settings.entry.historyHints")
            }
          }
          appleHintsSetting
          EntryLinkedSettings()
          hint("settings.entry.hintsHint")
        }
      #else
        appleHintsSetting
        EntryLinkedSettings()
      #endif
      hint("settings.entry.orderHint")
      hint("settings.entry.returnHint")
      if !fullKeyboardAccess {
        Label {
          Text(verbatim: t("settings.entry.keyboardHint"))
        } icon: {
          Image(systemName: "keyboard")
        }
        .appFont(.callout)
        .secondaryInk()
        .fixedSize(horizontal: false, vertical: true)
      }
    }
    .onAppear { appleModelAvailability = AppleInputHinter().availability }
    .onChange(of: scenePhase) { _, phase in
      if phase == .active { appleModelAvailability = AppleInputHinter().availability }
    }
    .accessibilityElement(children: .contain)
    #if os(macOS)
      .padding(.horizontal, SettingsChromeMetrics.contentInset)
      .padding(.vertical, 12)
    #else
      .padding()
    #endif
    #if os(macOS)
      .onReceive(
        NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)
      ) { _ in
        fullKeyboardAccess = PanelTabOrder.fullKeyboardAccess
      }
    #endif
  }

  private var appleHintsSetting: some View {
    let hinter = AppleInputHinter()
    let availability = appleModelAvailability
    let supportsLanguage = hinter.supportsLocale(environment.language.locale)
    let key = Self.appleHintsAvailabilityKey(availability, supportsLanguage: supportsLanguage)
    return VStack(alignment: .leading, spacing: 6) {
      Toggle(
        t("settings.entry.appleHints"),
        isOn: Binding(
          get: { environment.entryAppleHintsEnabled },
          set: { environment.entryAppleHintsEnabled = $0 })
      )
      .disabled(availability != .available)
      .phoneToggleRow()
      .accessibilityIdentifier("settings.entry.appleHints")
      if let key { hint(key) }
    }
  }

  static func appleHintsAvailabilityKey(
    _ availability: QuestionModelAvailability, supportsLanguage: Bool
  ) -> String? {
    switch availability {
    case .available:
      supportsLanguage ? nil : "settings.entry.appleHints.unsupportedLanguage"
    case .notEnabled: "settings.entry.appleHints.enable"
    case .deviceNotEligible: "settings.entry.appleHints.device"
    case .notReady: "settings.entry.appleHints.notReady"
    case .unsupported: "settings.entry.appleHints.unsupported"
    }
  }

  /// A field: the handle to drag it by, its name, and «Выше» / «Ниже» for the keyboard and
  /// VoiceOver, in its menu and as its actions.
  private func row(_ field: EntryField) -> some View {
    let name = Self.name(of: field, environment)
    return HStack(spacing: 8) {
      Image(systemName: "list.bullet")
        .frame(width: 20, height: 20)  // Figma 61:30163
        .secondaryInk()
        .accessibilityHidden(true)
      Text(verbatim: name)
      Spacer()
    }
    .contentShape(Rectangle())
    .contextMenu {
      Button(t("settings.entry.moveUp")) { EntrySettingsActions.move(environment, field, by: -1) }
        .disabled(!EntrySettingsActions.canMove(environment, field, by: -1))
      Button(t("settings.entry.moveDown")) { EntrySettingsActions.move(environment, field, by: 1) }
        .disabled(!EntrySettingsActions.canMove(environment, field, by: 1))
    }
    .accessibilityElement(children: .combine)
    .accessibilityLabel(Text(verbatim: name))
    .accessibilityAction(named: Text(verbatim: t("settings.entry.moveUp"))) {
      EntrySettingsActions.move(environment, field, by: -1)
    }
    .accessibilityAction(named: Text(verbatim: t("settings.entry.moveDown"))) {
      EntrySettingsActions.move(environment, field, by: 1)
    }
  }

  private func hint(_ key: String) -> some View {
    Text(verbatim: t(key))
      .appFont(.callout)
      .secondaryInk()
      .fixedSize(horizontal: false, vertical: true)
  }

  private func t(_ key: String) -> String { environment.language(key, table: "Settings") }

  /// A choice of the menu, with the line under it that says what it is, when there is one.
  @ViewBuilder
  private func choice(_ key: String, detail: String?) -> some View {
    if let detail {
      VStack(alignment: .leading) {
        Text(verbatim: t(key))
        Text(verbatim: t(detail))
      }
    } else {
      Text(verbatim: t(key))
    }
  }

  /// What a field is called in the list.
  static func name(of field: EntryField, _ environment: AppEnvironment) -> String {
    let key: String
    switch field {
    case .amount: key = "settings.entry.field.amount"
    case .category: key = "settings.entry.field.category"
    case .quality: key = "settings.entry.field.quality"
    case .forWhom: key = "settings.entry.field.forWhom"
    case .place: key = "settings.entry.field.place"
    case .event: key = "settings.entry.field.event"
    case .account: key = "settings.entry.field.account"
    case .cashback: key = "settings.entry.field.cashback"
    case .goal: key = "settings.entry.field.goal"
    case .debt: key = "settings.entry.field.debt"
    case .note: key = "settings.entry.field.note"
    case .date: key = "settings.entry.field.date"
    case .incomeMonth: key = "settings.entry.field.incomeMonth"
    case .currency: key = "settings.entry.field.currency"
    }
    return environment.language(key, table: "Settings")
  }
}

/// What the tab of the order does, apart from the view so a test reads it without a window.
/// Every change is written at once (`AppEnvironment.entryFieldOrder`), and an open panel lays
/// its rows again.
@MainActor
enum EntrySettingsActions {
  /// A drag of the list (`onMove`).
  static func move(_ environment: AppEnvironment, from source: IndexSet, to destination: Int) {
    environment.entryFieldOrder = EntryFieldOrder.moving(
      environment.entryFieldOrder, from: source, to: destination)
  }

  /// «Выше» (`by: -1`) or «Ниже» (`by: 1`).
  static func move(_ environment: AppEnvironment, _ field: EntryField, by step: Int) {
    guard canMove(environment, field, by: step),
      let index = environment.entryFieldOrder.firstIndex(of: field)
    else { return }
    move(
      environment, from: IndexSet(integer: index), to: step < 0 ? index - 1 : index + 2)
  }

  static func canMove(_ environment: AppEnvironment, _ field: EntryField, by step: Int) -> Bool {
    guard let index = environment.entryFieldOrder.firstIndex(of: field) else { return false }
    return environment.entryFieldOrder.indices.contains(index + step)
  }

  /// «Сбросить»: the order of 1.1.
  static func reset(_ environment: AppEnvironment) {
    environment.entryFieldOrder = EntryFieldOrder.standard
  }
}

/// The words of the choice between the line and the form. On the Mac the choice is how a new
/// operation is filled in; on a tablet the line hides behind the round «+», so it is what the
/// «+» opens: «Строку снизу» or «Форму справа», each with what it is under it.
struct EntryStyleWords: Equatable {
  let label: String
  let line: String
  let lineDetail: String?
  let form: String
  let formDetail: String?
  let hint: String

  static func of(tablet: Bool) -> EntryStyleWords {
    tablet
      ? EntryStyleWords(
        label: "settings.entry.plusOpens", line: "settings.entry.plusOpens.line",
        lineDetail: "settings.entry.plusOpens.lineDetail", form: "settings.entry.plusOpens.form",
        formDetail: "settings.entry.plusOpens.formDetail", hint: "settings.entry.plusOpensHint")
      : EntryStyleWords(
        label: "settings.entry.style", line: "settings.entry.style.line", lineDetail: nil,
        form: "settings.entry.style.form", formDetail: nil, hint: "settings.entry.styleHint")
  }

  /// The settings are on a tablet.
  static var isTablet: Bool {
    #if os(iOS)
      UIDevice.current.userInterfaceIdiom == .pad
    #else
      false
    #endif
  }
}

extension View {
  /// A switch row on a phone keeps the 44 pt touch height the plain stack would not give it. The
  /// frame alone leaves the switch itself — what a finger and VoiceOver hit — 28 pt tall, so the
  /// row is made one element of the frame's height, the switch's action and value with it.
  @ViewBuilder
  fileprivate func phoneToggleRow() -> some View {
    #if os(iOS)
      frame(minHeight: 44)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    #else
      self
    #endif
  }
}
