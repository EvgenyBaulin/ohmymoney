import AppCore
import SwiftUI

/// The numbers of the sheet «Делёжка» (Figma 281:112851): 600 wide, a head of the title 17 bold
/// and a close mark, a body 20 inside with 12 between its blocks, and a foot with the buttons.
enum SplitSheetMetrics {
  static let width: CGFloat = 600
  static let height: CGFloat = 640
  static let headHorizontal: CGFloat = 20
  static let headVertical: CGFloat = 16
  static let body: CGFloat = 20
  static let bodyGap: CGFloat = 12
  static let footHorizontal: CGFloat = 20
  static let footVertical: CGFloat = 14
  static let footGap: CGFloat = 10
  static let cardRadius: CGFloat = 12
  /// A row of the summary, Figma 281:113166: 16 × 10 inside, the label 220 wide.
  static let rowHorizontal: CGFloat = 16
  static let rowVertical: CGFloat = 10
  static let rowLabel: CGFloat = 220
  /// The card of the shares, Figma 281:113182: 16 inside, 10 between its rows.
  static let sharesPadding: CGFloat = 16
  static let sharesGap: CGFloat = 10
  /// The round mark of a share, Figma 281:113184: 32 with a 16 pt symbol.
  static let avatar: CGFloat = 32
  static let avatarSymbol: CGFloat = 16
  static let nameGap: CGFloat = 2
  static let title = AppFont.system(size: 17, weight: .bold)
  static let row = AppFont.system(size: 13)
  static let heading = AppFont.system(size: 12, weight: .medium)
  static let name = AppFont.system(size: 13, weight: .medium)
  static let note = AppFont.system(size: 11)
  static let figure = AppFont.system(size: 13, weight: .semibold).monospacedDigit()
}

/// Equal shares are previewed before they replace the parts of a purchase.
struct EntrySplitSheet: View {
  @Dependency(\.environment) private var environment
  @Environment(\.dismiss) private var dismiss
  @Environment(\.appTheme) private var theme
  @Bindable var model: EntryDraftModel
  @State private var selected: Set<UUID> = []
  @State private var payer: UUID?

  private var people: [Person] { model.people.filter { !$0.archived } }
  private var chosen: [UUID] { people.filter { selected.contains($0.id) }.map(\.id) }
  private var choice: PayingFor {
    chosen.count == 1 ? .half(chosen[0]) : .evenly(chosen)
  }

  private func t(_ key: String) -> String { environment.language(key, table: "SplitEditor") }

  var body: some View {
    VStack(spacing: 0) {
      head
      hairline
      ScrollView {
        VStack(alignment: .leading, spacing: SplitSheetMetrics.bodyGap) {
          chooser
          if !chosen.isEmpty || payer != nil { outcomeBlocks }
          Button(t("entry.split.sharing.byCategory")) {
            model.addPart()
            dismiss()
          }
          .accessibilityIdentifier("entry.split.byCategory")
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(SplitSheetMetrics.body)
      }
      hairline
      foot
    }
    .onAppear {
      payer = model.billPayerId
      selected = Set(model.billPayerId == nil ? model.payingForPeople : model.billParticipants)
    }
    .sheetFrame(width: SplitSheetMetrics.width, height: SplitSheetMetrics.height)
    .accessibilityIdentifier("entry.split.sharing")
  }

  private var hairline: some View {
    Rectangle().fill(theme.borderHairline).frame(height: 1)
  }

  private var head: some View {
    HStack(alignment: .top, spacing: 10) {
      Text(
        verbatim: t(
          model.editsSavedOperation ? "entry.split.sharing.title" : "entry.split.sharing.newExpense"
        )
      )
      .appFont(SplitSheetMetrics.title)
      .foregroundStyle(theme.contentPrimary)
      .accessibilityAddTraits(.isHeader)
      Spacer(minLength: 0)
      Button {
        dismiss()
      } label: {
        // Figma 281:855: the close mark is 10 pt.
        Image(systemName: "xmark")
          .appFont(AppFont.system(size: 10, weight: .semibold))
          .foregroundStyle(theme.contentSecondary)
          .frame(width: 20, height: 20)
          .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .accessibilityLabel(Text(verbatim: environment.language("action.close")))
      .accessibilityIdentifier("entry.split.close")
    }
    .padding(.horizontal, SplitSheetMetrics.headHorizontal)
    .padding(.vertical, SplitSheetMetrics.headVertical)
  }

  /// Who shares the bill and who paid it: the choices behind the summary below.
  private var chooser: some View {
    VStack(alignment: .leading, spacing: SplitSheetMetrics.sharesGap) {
      Toggle(
        t("entry.split.sharing.paidByOther"),
        isOn: Binding(
          get: { payer != nil }, set: { payer = $0 ? people.first?.id : nil })
      )
      .disabled(people.isEmpty || model.editsSavedOperation || model.isOnCredit)
      Picker(t("entry.split.sharing.payer"), selection: $payer) {
        Text(verbatim: t("entry.split.sharing.paidByMe")).tag(UUID?.none)
        ForEach(people) { person in
          Text(verbatim: person.name).tag(UUID?.some(person.id))
        }
      }
      .accessibilityLabel(Text(verbatim: t("entry.split.sharing.payer")))
      .disabled(model.editsSavedOperation || model.isOnCredit)
      ForEach(people) { person in
        Toggle(
          isOn: Binding(
            get: { selected.contains(person.id) },
            set: { if $0 { selected.insert(person.id) } else { selected.remove(person.id) } })
        ) {
          Text(verbatim: person.name)
        }
      }
    }
    .appFont(SplitSheetMetrics.row)
    .padding(SplitSheetMetrics.sharesPadding)
    .frame(maxWidth: .infinity, alignment: .leading)
    .background(card)
  }

  private var card: some View {
    RoundedRectangle(cornerRadius: SplitSheetMetrics.cardRadius)
      .fill(theme.surfaceCard)
      .overlay {
        RoundedRectangle(cornerRadius: SplitSheetMetrics.cardRadius)
          .strokeBorder(theme.borderCard, lineWidth: 1)
      }
  }

  /// The summary of what is divided, then my part and who owes what (Figma 281:113165,
  /// 281:113181, 281:113182).
  @ViewBuilder
  private var outcomeBlocks: some View {
    let outcome = PayingForRules.outcome(of: choice, total: model.draft.amount)
    let mine =
      payer.map {
        OtherPaidBill.myShare(total: model.draft.amount, payer: $0, participants: chosen)
      } ?? outcome.mine
    let currency = model.draft.currency
    summary(payerName: payer.flatMap { id in people.first { $0.id == id }?.name })
    if let payer, let person = people.first(where: { $0.id == payer }) {
      Text(
        verbatim: environment.language.format(
          "entry.split.sharing.iOwe", table: "SplitEditor", person.name,
          environment.money.exact(mine, currency: currency))
      )
      .appFont(SplitSheetMetrics.row)
      .monospacedDigit()
      .foregroundStyle(theme.contentPrimary)
    } else {
      Text(verbatim: t("entry.split.sharing.whoOwes"))
        .appFont(SplitSheetMetrics.heading)
        .foregroundStyle(theme.contentSecondary)
        .accessibilityAddTraits(.isHeader)
      VStack(alignment: .leading, spacing: SplitSheetMetrics.sharesGap) {
        shareRow(
          name: t("entry.split.sharing.me"), note: t("entry.split.sharing.myShareNote"),
          amount: environment.money.exact(mine, currency: currency))
        ForEach(chosen, id: \.self) { id in
          if let person = people.first(where: { $0.id == id }),
            let owed = outcome.owed.first(where: { $0.person == id })
          {
            shareRow(
              name: person.name, note: t("entry.split.sharing.owesMeNote"),
              amount: environment.money.exact(owed.amount, currency: currency))
          }
        }
      }
      .padding(SplitSheetMetrics.sharesPadding)
      .frame(maxWidth: .infinity, alignment: .leading)
      .background(card)
    }
  }

  private func summary(payerName: String?) -> some View {
    let draft = model.draft
    let sign = draft.kind == .expense ? "−" : ""
    let categoryName = model.categoryOfPart(model.part(at: 0)).flatMap { id in
      model.categories.first { $0.id == id }?.name
    }
    var rows: [(String, String)] = [
      (
        environment.language("entry.amount", table: "Entry"),
        sign + environment.money.exact(draft.amount, currency: draft.currency)
      )
    ]
    if let categoryName {
      rows.append((environment.language("entry.category", table: "Entry"), categoryName))
    }
    if payerName == nil {
      rows.append(
        (
          t("entry.split.sharing.rowDivide"),
          environment.language.format(
            "entry.split.sharing.rowEvenly", table: "SplitEditor", chosen.count + 1)
        ))
    }
    rows.append((t("entry.split.sharing.rowPaid"), payerName ?? t("entry.split.sharing.rowPaidMe")))
    return VStack(spacing: 0) {
      ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
        if index > 0 { hairline }
        HStack(spacing: 0) {
          Text(verbatim: row.0)
            .frame(width: SplitSheetMetrics.rowLabel, alignment: .leading)
          Text(verbatim: row.1)
            .monospacedDigit()
            .frame(maxWidth: .infinity, alignment: .trailing)
        }
        .appFont(SplitSheetMetrics.row)
        .foregroundStyle(theme.contentPrimary)
        .padding(.horizontal, SplitSheetMetrics.rowHorizontal)
        .padding(.vertical, SplitSheetMetrics.rowVertical)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier(
          payerName == nil && index == rows.count - 2
            ? "entry.split.sharing.evenlyOn" : "entry.split.sharing.row.\(index)")
      }
    }
    .background(card)
    .clipShape(RoundedRectangle(cornerRadius: SplitSheetMetrics.cardRadius))
  }

  private func shareRow(name: String, note: String, amount: String) -> some View {
    HStack(spacing: 10) {
      Image(systemName: "person.crop.circle.badge.checkmark")
        .appFont(AppFont.system(size: SplitSheetMetrics.avatarSymbol))
        .foregroundStyle(theme.accentContent)
        .frame(width: SplitSheetMetrics.avatar, height: SplitSheetMetrics.avatar)
        .background(theme.accentTint, in: .circle)
        .accessibilityHidden(true)
      VStack(alignment: .leading, spacing: SplitSheetMetrics.nameGap) {
        Text(verbatim: name)
          .appFont(SplitSheetMetrics.name)
          .foregroundStyle(theme.contentPrimary)
        Text(verbatim: note)
          .appFont(SplitSheetMetrics.note)
          .foregroundStyle(theme.contentSecondary)
      }
      .frame(maxWidth: .infinity, alignment: .leading)
      Text(verbatim: amount)
        .appFont(SplitSheetMetrics.figure)
        .foregroundStyle(theme.contentPrimary)
    }
    .accessibilityElement(children: .combine)
  }

  private var foot: some View {
    HStack(spacing: SplitSheetMetrics.footGap) {
      Spacer(minLength: 0)
      Button(environment.language("action.cancel"), role: .cancel) { dismiss() }
      Button(t("entry.split.sharing.apply")) {
        if let payer {
          model.chooseBillPayer(payer, participants: chosen)
        } else {
          model.choosePayingFor(choice)
        }
        dismiss()
      }
      .disabled(chosen.isEmpty && payer == nil)
      .accessibilityIdentifier("entry.split.apply")
    }
    .padding(.horizontal, SplitSheetMetrics.footHorizontal)
    .padding(.vertical, SplitSheetMetrics.footVertical)
  }
}
