import AppCore
import SwiftUI

/// Equal shares are previewed before they replace the parts of a purchase.
struct EntrySplitSheet: View {
  @Dependency(\.environment) private var environment
  @Environment(\.dismiss) private var dismiss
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
    VStack(alignment: .leading, spacing: 16) {
      Text(verbatim: t("entry.split.sharing.title")).appFont(.headline)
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
      ScrollView {
        VStack(alignment: .leading, spacing: 12) {
          ForEach(people) { person in
            Toggle(
              isOn: Binding(
                get: { selected.contains(person.id) },
                set: { if $0 { selected.insert(person.id) } else { selected.remove(person.id) } })
            ) {
              Text(verbatim: person.name)
            }
          }
          if !chosen.isEmpty || payer != nil {
            let outcome = PayingForRules.outcome(of: choice, total: model.draft.amount)
            let mine =
              payer.map {
                OtherPaidBill.myShare(total: model.draft.amount, payer: $0, participants: chosen)
              } ?? outcome.mine
            Divider()
            // As the sheet «Делёжка» of the design says it: how many share the bill, then my
            // part and who owes what.
            if payer == nil {
              Text(
                verbatim: environment.language.format(
                  "entry.split.sharing.evenlyOn", table: "SplitEditor", chosen.count + 1)
              )
              .appFont(.subheadline.weight(.semibold))
              .accessibilityAddTraits(.isHeader)
              .accessibilityIdentifier("entry.split.sharing.evenlyOn")
            }
            LabeledContent(t("entry.split.sharing.mine")) {
              Text(verbatim: environment.money.exact(mine, currency: model.draft.currency))
                .monospacedDigit()
            }
            if let payer, let person = people.first(where: { $0.id == payer }) {
              Text(
                verbatim: environment.language.format(
                  "entry.split.sharing.iOwe", table: "SplitEditor", person.name,
                  environment.money.exact(mine, currency: model.draft.currency))
              )
              .appFont(.body)
              .monospacedDigit()
            }
            if payer == nil {
              Text(verbatim: t("entry.split.sharing.whoOwes"))
                .appFont(.subheadline.weight(.semibold))
                .accessibilityAddTraits(.isHeader)
            }
            ForEach(payer == nil ? chosen : [], id: \.self) { id in
              if let person = people.first(where: { $0.id == id }),
                let owed = outcome.owed.first(where: { $0.person == id })
              {
                LabeledContent(person.name) {
                  Text(
                    verbatim: environment.money.exact(owed.amount, currency: model.draft.currency)
                  )
                  .monospacedDigit()
                }
              }
            }
          }
        }
      }
      Button(t("entry.split.sharing.byCategory")) {
        model.addPart()
        dismiss()
      }
      .accessibilityIdentifier("entry.split.byCategory")
      HStack {
        Button(environment.language("action.cancel"), role: .cancel) { dismiss() }
        Spacer()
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
    }
    .onAppear {
      payer = model.billPayerId
      selected = Set(model.billPayerId == nil ? model.payingForPeople : model.billParticipants)
    }
    .padding(20)
    .sheetFrame(width: 440, height: 420)
    .accessibilityIdentifier("entry.split.sharing")
  }
}
