import AppCore
import AppDatabase
import SwiftUI

/// One line of «Сохранённые правки»: a row another device deleted while an edit of it, made here,
/// had not been sent yet. The edit is kept with the deleted row; «Вернуть» brings the row back as
/// the edit left it.
struct KeptEditRow: Equatable, Identifiable {
  let edit: SyncKeptEdit
  /// `sync.table.<table>` of the kind of row, as «Конфликты» names it.
  let tableKey: String
  /// The words of the row itself (its note or name), when it has any.
  let title: String?

  var id: String { edit.key.table + "/" + edit.key.uuid }

  /// The list as the section shows it: in the order given, nothing for an empty list.
  static func rows(_ edits: [SyncKeptEdit]) -> [KeptEditRow] {
    edits.map { edit in
      let title = ["note", "name"].lazy.compactMap { column -> String? in
        if case .string(let text)? = edit.fields[column], !text.isEmpty { return text }
        return nil
      }.first
      return KeptEditRow(
        edit: edit, tableKey: ConflictComparison.tableKey(edit.key.table), title: title)
    }
  }
}

/// «Сохранённые правки» of «Настройки → Обмен»: shown only while an edit is kept.
struct KeptEditsSection: View {
  @Dependency(\.environment) private var environment
  let coordinator: SyncCoordinator

  var body: some View {
    let rows = KeptEditRow.rows(coordinator.keptEdits)
    if !rows.isEmpty {
      Section {
        ForEach(rows) { row in
          HStack {
            VStack(alignment: .leading, spacing: 2) {
              Text(verbatim: row.title ?? ConflictText.t(row.tableKey, environment))
                .appFont(.headline)
              Text(
                verbatim: String(
                  format: ConflictText.t("sync.kept.caption", environment),
                  locale: environment.language.locale, ConflictText.t(row.tableKey, environment))
              )
              .appFont(.caption)
              .secondaryInk()
            }
            Spacer()
            Button(ConflictText.t("sync.kept.restore", environment)) {
              Task { await coordinator.restoreKept(row.edit) }
            }
            .accessibilityIdentifier("sync.kept.restore")
          }
          .accessibilityElement(children: .combine)
          .accessibilityIdentifier("sync.kept.row")
        }
      } header: {
        Text(verbatim: ConflictText.t("sync.kept.title", environment)).settingsHeaderStyle()
      } footer: {
        Text(verbatim: ConflictText.t("sync.kept.hint", environment))
      }
    }
  }
}
