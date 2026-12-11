import AppCore
import SwiftUI

/// The sheets of the screens of the purchases.
enum PurchasesSheet: Identifiable, Hashable {
  case newWish
  case editWish(Wish)
  case price(Wish)
  case bought(Wish)
  case newThing
  case editThing(OwnedItem)
  case sell(OwnedLine)
  case valuation(OwnedLine)
  case files(OwnedLine)
  case postpone(WaitingRefund)
  case credit(WaitingRefund)

  var id: String {
    switch self {
    case .newWish: "wish.new"
    case .editWish(let wish): "wish.edit.\(wish.id)"
    case .price(let wish): "wish.price.\(wish.id)"
    case .bought(let wish): "wish.bought.\(wish.id)"
    case .newThing: "thing.new"
    case .editThing(let item): "thing.edit.\(item.id)"
    case .sell(let line): "thing.sell.\(line.id)"
    case .valuation(let line): "thing.value.\(line.id)"
    case .files(let line): "thing.files.\(line.id)"
    case .postpone(let refund): "waiting.postpone.\(refund.id)"
    case .credit(let refund): "waiting.credit.\(refund.id)"
    }
  }
}

/// Which page of the purchases is on view. A line of «Стоит посмотреть» sets `page` and then asks
/// for the section (`.selectSection` with `MainWindow.Section.purchases.shortcutIndex`), so the
/// screen opens on the page the line is about even when it was not built yet.
@MainActor
@Observable
final class PurchasesNavigation {
  static let shared = PurchasesNavigation()

  var page: PurchasesText.Page = .wishes
}

/// «Покупки»: what the owner wants to buy and what the price of it does, the shopping list, the
/// things kept and what they cost to keep, the refunds still waited for, and what the discounts
/// saved. One screen, five pages behind a switch; the figures are the core's (`PurchasesPage`,
/// built off the main thread from the snapshot), the writes are `PurchaseActions`.
struct PurchasesScreen: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  @Environment(\.dependencies) private var dependencies
  @Environment(\.themeSurfaces) private var surfaces
  @State private var page: PurchasesPage?
  @State private var selected: PurchasesText.Page
  @State private var sheet: PurchasesSheet?
  /// Why the last action did not land, in words.
  @State private var refusal: String?

  init() {
    _selected = State(initialValue: PurchasesNavigation.shared.page)
  }

  private func t(_ key: String) -> String { PurchasesText.t(key, environment) }

  @Environment(\.horizontalSizeClass) private var sizeClass
  @Environment(\.layoutIdiom) private var idiom

  private var design: LayoutIdiom {
    #if os(iOS)
      if sizeClass == .compact { return .phone }
    #endif
    return LayoutIdiom.resolved(idiom)
  }

  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: PurchasesMetrics.stackGap(design)) {
        header
        tabs(design)
        // A phone has no header button: «Добавить желание» stands under the tabs, as its frame.
        if design != .mac, let primary = headerButton, !environment.shield.isReadOnly {
          Button(primary.title, action: primary.action)
            .buttonStyle(PhoneQuietButtonStyle())
            .accessibilityIdentifier(primary.identifier)
        }
        if let refusal {
          Label {
            Text(verbatim: refusal).fixedSize(horizontal: false, vertical: true)
          } icon: {
            Image(systemName: "exclamationmark.triangle")
          }
          .appFont(.callout)
          .sectionCard()
          .accessibilityIdentifier("purchases.refusal")
        }
        content
          .listDensity(.purchases)
      }
      .frame(maxWidth: .infinity, alignment: .topLeading)
      .padding(.horizontal, PurchasesMetrics.pageSide(design))
      .padding(.top, PurchasesMetrics.pageTop(design))
      .padding(.bottom, PurchasesMetrics.pageBottom(design))
    }
    .environment(\.layoutIdiom, design)
    .task(id: compute.generation) { await load() }
    .onChange(of: PurchasesNavigation.shared.page) { _, page in selected = page }
    .onChange(of: selected) { _, page in PurchasesNavigation.shared.page = page }
    .sheet(item: $sheet) { sheet in
      sheetView(sheet).handingOver(dependencies)
    }
    .accessibilityIdentifier("purchases.screen")
  }

  /// The five pages in the order of the frame: Хочу купить · Список покупок · Вещи · Ждут
  /// зачисления · Скидки. A phone scrolls them sideways in their track.
  @ViewBuilder
  private func tabs(_ design: LayoutIdiom) -> some View {
    if design == .phone {
      ScrollView(.horizontal, showsIndicators: false) { tabTrack(design) }
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
    } else {
      tabTrack(design)
    }
  }

  private func tabTrack(_ design: LayoutIdiom) -> some View {
    HStack(spacing: 2) {
      ForEach(PurchasesText.Page.allCases, id: \.self) { page in
        Button {
          selected = page
        } label: {
          Text(verbatim: t(page.titleKey))
            .appFont(
              .system(
                size: PurchasesMetrics.tabSize(design),
                weight: design == .phone
                  ? .medium : (selected == page ? .semibold : (design == .pad ? .medium : .regular))
              )
            )
            .foregroundStyle(
              selected == page || design == .phone ? theme.contentPrimary : theme.contentSecondary
            )
            .padding(.horizontal, design == .pad ? 4 : 12)
            .padding(.vertical, PurchasesMetrics.tabVertical(design))
            .frame(maxWidth: design == .pad ? .infinity : nil)
            .background(
              selected == page ? theme.surfaceCard : .clear,
              in: .rect(cornerRadius: PurchasesMetrics.tabRadius(design)))
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("purchases.page.\(page.rawValue)")
        .accessibilityAddTraits(selected == page ? .isSelected : [])
      }
    }
    .padding(design == .pad ? 2 : 3)
    .background(
      theme.surfaceSegmented,
      in: .rect(cornerRadius: design == .phone ? 999 : (design == .pad ? 9 : 10))
    )
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier("purchases.pages")
  }

  @Environment(\.appTheme) private var theme

  private var header: some View {
    VStack(alignment: .leading, spacing: SectionMetrics.subtitleGap) {
      HStack {
        Text(verbatim: t("purchases.title"))
          .appFont(.system(size: design == .phone ? 30 : 22, weight: .bold))  // Figma 61:77805
          .accessibilityAddTraits(.isHeader)
          .accessibilityIdentifier("purchases.title")
        Spacer(minLength: 8)
        if let densityToggle { densityToggle }
        if design != .phone, let primary = headerButton, !environment.shield.isReadOnly {
          Button(primary.title, action: primary.action)
            .buttonStyle(.primaryAction)
            .accessibilityIdentifier(primary.identifier)
        }
      }
      .frame(minHeight: design == .phone ? nil : 34)
      if design == .pad, selected == .wishes {
        Text(verbatim: t("purchases.subtitle"))
          .appFont(SectionType.subtitle(design))
          .secondaryInk()
      }
    }
  }

  /// The orange button of the header: «Добавить желание» on the wishes, «Добавить вещь» on the
  /// things; the other three pages have none, as their frames.
  private var headerButton: (title: String, identifier: String, action: () -> Void)? {
    switch selected {
    case .wishes: (t("purchases.wishes.add"), "purchases.wishes.add", { sheet = .newWish })
    case .things: (t("purchases.things.add"), "purchases.things.add", { sheet = .newThing })
    case .shopping, .waiting, .savings: nil
    }
  }

  /// «Компактно» / «Подробно»: this list's own choice, on this Mac.
  private var densityToggle: AnyView? {
    #if os(macOS)
      AnyView(
        ListDensityToggle(
          list: .purchases,
          compactTitle: environment.language("mac.density.compact", table: "MacFeatures"),
          detailedTitle: environment.language("mac.density.detailed", table: "MacFeatures")
        )
        .labelStyle(.iconOnly))
    #else
      nil
    #endif
  }

  @ViewBuilder
  private var content: some View {
    if let page, let snapshot = compute.snapshot {
      switch selected {
      case .wishes:
        WishesPage(page: page, open: { sheet = $0 }, report: report)
      case .shopping:
        ShoppingPage(page: page, report: report)
      case .things:
        ThingsPage(page: page, open: { sheet = $0 }, report: report)
      case .waiting:
        WaitingPage(page: page, today: snapshot.today, open: { sheet = $0 }, report: report)
      case .savings:
        SavingsPage(page: page)
      }
    } else {
      ComputedBlock(
        waiting: compute.states.data.flatMap { _, _ -> BlockState<Never> in .calculating },
        retry: { compute.retry(ComputeStep.data) })
    }
  }

  /// Tells the owner why an action wrote nothing; a good outcome clears the word.
  private func report(_ outcome: PurchaseOutcome) {
    switch outcome {
    case .done: refusal = nil
    case .refused(let why): refusal = PurchasesText.refusal(why, environment)
    case .failed: refusal = t("purchases.refusal.failed")
    }
  }

  private func load() async {
    guard compute.states.data.phase == .ready, let snapshot = compute.snapshot else { return }
    let canSave = compute.states.forecast.value.map {
      snapshot.planning.canSave(remainder: $0)
    }
    let calendar = environment.calendar
    let built = await Task.detached(priority: .userInitiated) {
      PurchasesPage.build(
        dataset: snapshot.dataset, canSave: canSave, rubPerUnit: snapshot.context.rubPerUnit,
        today: snapshot.today, calendar: calendar, waiting: snapshot.planning.waitingRefunds,
        freeRubE4: TimeToAfford.availableForPurchase(snapshot.planning.freeMoney))
    }.value
    guard !Task.isCancelled else { return }
    page = built
  }

  @ViewBuilder
  private func sheetView(_ sheet: PurchasesSheet) -> some View {
    switch sheet {
    case .newWish: WishEditor(original: nil)
    case .editWish(let wish): WishEditor(original: wish)
    case .price(let wish): WishPriceSheet(wish: wish)
    case .bought(let wish): WishBoughtSheet(wish: wish)
    case .newThing: ThingEditor(original: nil)
    case .editThing(let item): ThingEditor(original: item)
    case .sell(let line): ThingSaleSheet(line: line)
    case .valuation(let line): ThingValuationSheet(line: line)
    case .files(let line): ThingFilesSheet(line: line)
    case .postpone(let refund): WaitingPostponeSheet(refund: refund)
    case .credit(let refund): WaitingCreditSheet(refund: refund)
    }
  }
}
