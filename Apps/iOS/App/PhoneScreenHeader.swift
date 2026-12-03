import SwiftUI

/// The header of a page of the phone (Figma 56:40592, «iPhone · Заголовок»): the large title, 34
/// bold, and what stands at its right edge — one action — 16 from the sides, 12 above and 8
/// below. Every tab takes it instead of the system navigation bar; the screens hide that bar
/// (`.toolbarVisibility(.hidden, for: .navigationBar)`) and put this row at the top.
struct PhoneScreenHeader<Trailing: View>: View {
  let title: String
  @ViewBuilder let trailing: Trailing
  @Environment(\.themeSurfaces) private var surfaces

  init(title: String, @ViewBuilder trailing: () -> Trailing) {
    self.title = title
    self.trailing = trailing()
  }

  var body: some View {
    HStack(spacing: 12) {
      Text(verbatim: title)
        .appFont(Self.titleFont)
        .foregroundStyle(surfaces.primary)
        .lineLimit(1)
        .minimumScaleFactor(0.5)
        .accessibilityAddTraits(.isHeader)
      Spacer(minLength: 8)
      trailing
    }
    .padding(.horizontal, PhoneMetrics.screenMargin)
    .padding(.top, PhoneMetrics.headerTop)
    .padding(.bottom, PhoneMetrics.headerBottom)
  }

  /// The title: 34 bold.
  static var titleFont: AppFont {
    .system(size: PhoneMetrics.headerTitlePoints, weight: .bold)
  }
}

extension PhoneScreenHeader where Trailing == PhoneActionsMenu {
  /// The header with the menu of the phone's actions as its one action.
  init(title: String, deps: AppDependencies, router: PhoneRouter) {
    self.init(title: title) { PhoneActionsMenu(deps: deps, router: router) }
  }
}

/// The text action of a header — «Изменить» — 15 medium in the primary ink (Figma 56:40592),
/// 44 pt to the finger.
struct PhoneHeaderTextButton: View {
  let title: String
  let identifier: String
  let action: () -> Void
  @Environment(\.themeSurfaces) private var surfaces

  var body: some View {
    Button(action: action) {
      Text(verbatim: title)
        .phoneTouchLabel(height: 18, width: 24)
    }
    .buttonStyle(.plain)
    .phoneTouchLayout(height: 18, width: 24)
    .appFont(.system(size: PhoneMetrics.headerActionPoints, weight: .medium))
    .foregroundStyle(surfaces.primary)
    .accessibilityIdentifier(identifier)
  }
}

/// What the Mac's toolbar holds, in one round menu: the questions, undo, the amounts, a new
/// calculation, reconciliation, a trip, Analytics and Reports. The phone's tabs carry it at the
/// right of the page header.
struct PhoneActionsMenu: View {
  let deps: AppDependencies
  let router: PhoneRouter
  @Environment(\.themeSurfaces) private var surfaces

  var body: some View {
    let environment = deps.environment
    Menu {
      Button {
        NotificationCenter.default.post(name: .showQuestionSheet, object: nil)
      } label: {
        Label {
          Text(verbatim: QuestionsText.t("questions.sheet.title", environment))
        } icon: {
          Image(systemName: "questionmark.bubble")
        }
      }
      Divider()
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
      Divider()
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
      // The round button of the design: the card colour, a hairline, 44 pt to touch.
      Image(systemName: "ellipsis")
        .appFont(.body)
        .foregroundStyle(surfaces.primary)
        .frame(width: 44, height: 44)
        .background(surfaces.card, in: .circle)
        .overlay { Circle().strokeBorder(surfaces.cardBorder, lineWidth: 0.5) }
        .accessibilityLabel(
          Text(verbatim: environment.language("phone.tab.more", table: "Phone")))
    }
  }
}
