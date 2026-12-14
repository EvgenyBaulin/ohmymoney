import CoreKit
import Foundation

/// Finds the person of the owner's directory a transfer's recipient is. Banks print a name as
/// «Имя Отчество Ф» or «Имя Ф.», the directory holds «Иван Петров» or a nickname as an alias.
/// The match only ever suggests: whether the money was spent for them, lent or given back is the
/// owner's answer (question 560), and an ambiguous name suggests nobody.
public enum StatementPersonMatch {
  /// The one live person the name stands for, or `nil` when none or several fit.
  public static func suggest(name: String?, among people: [Person]) -> UUID? {
    guard let name, !StatementText.collapse(name).isEmpty else { return nil }
    let live = people.filter { !$0.archived }
    let key = StatementIdentity.nameKey(name)

    // A name or alias written out in full.
    let exact = live.filter { person in
      ([person.name] + person.aliases).contains { StatementIdentity.nameKey($0) == key }
    }
    if exact.count == 1 { return exact[0].id }
    if exact.count > 1 { return nil }

    // «Имя … Ф»: the first name as written, the last word a lone initial of the surname.
    let words = key.split(separator: " ").map(String.init)
    guard words.count >= 2, let initial = words.last, initial.count == 1,
      let first = words.first
    else { return nil }
    let initialMatches = live.filter { person in
      let parts = StatementIdentity.nameKey(person.name).split(separator: " ").map(String.init)
      guard parts.contains(first) else { return false }
      // In «Имя Отчество Фамилия» the patronymic is not a surname candidate.
      if parts.count == 3 { return parts[2].hasPrefix(initial) }
      return parts.contains { $0 != first && $0.hasPrefix(initial) }
    }
    return initialMatches.count == 1 ? initialMatches[0].id : nil
  }
}
