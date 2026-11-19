import AppCore
import SwiftUI

/// Equal shares are previewed before they replace the parts of a purchase.
struct EntrySplitSheet: View {
  @Dependency(\.environment) private var environment
  @Environment(\.dismiss) private var dismiss
  @Bindable var model: EntryDraftModel
  @State private var selected: Set<UUID> = []

  private var people: [Person] { model.people.filter { !$0.archived } }
  private var chosen: [UUID] { people.filter { selected.contains($0.id) }.map(\.id) }
  private var choice: PayingFor {
    chosen.count == 1 ? .half(chosen[0]) : .evenly(chosen)
  }

  private func t(_ key: String) -> String { environment.language(key, table: "SplitEditor") }

  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      Text(verbatim: t("entry.split.sharing.title")).appFont(.headline)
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
          if !chosen.isEmpty {
            let outcome = PayingForRules.outcome(of: choice, total: model.draft.amount)
            Divider()
            LabeledContent(t("entry.split.sharing.mine")) {
              Text(verbatim: environment.money.exact(outcome.mine, currency: model.draft.currency))
                .monospacedDigit()
            }
            ForEach(chosen, id: \.self) { id in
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
          model.choosePayingFor(choice)
          dismiss()
        }
        .disabled(chosen.isEmpty)
        .accessibilityIdentifier("entry.split.apply")
      }
    }
    .padding(20)
    .sheetFrame(width: 440, height: 420)
    .accessibilityIdentifier("entry.split.sharing")
  }
}
