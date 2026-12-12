import AppCore
import SwiftUI

/// The words of the hero card at the top of an account's screen: «Т-Банк Black · карта», the
/// balance big, and when it was counted and what the account is. Built without a view so both
/// languages are checked in a test.
struct AccountHero: Equatable {
  var caption: String
  var figure: String
  var lines: [String]

  /// The words of `AccountText` the card needs, in the language of the interface.
  struct Words {
    var kind: String
    var countedAt: (Date) -> String
    var notCounted: String
    var main: String
    var cushion: String
  }

  /// One currency holds its exact balance — it is compared with the bank —; several show what
  /// they come to in rubles with «≈»; an account never counted shows a dash and says so.
  static func make(
    line: AccountsSnapshot.AccountLine, words: Words, money: MoneyFormatter
  ) -> AccountHero {
    let counted = line.keys.filter { $0.balance != nil }
    var figure = "\u{2014}"
    var lines: [String] = []
    if counted.count == 1, let key = counted.first, let balance = key.balance {
      figure = money.exact(balance, currency: key.key.currency)
      if let at = key.anchorAt { lines.append(words.countedAt(at)) }
    } else if counted.count > 1, let total = line.totalRub {
      figure = "\u{2248}\u{00A0}\(money.rounded(total))"
    }
    if counted.isEmpty { lines.append(words.notCounted) }
    var marks: [String] = []
    if line.account.isDefault { marks.append(words.main) }
    if line.account.cushion { marks.append(words.cushion) }
    if !marks.isEmpty { lines.append(marks.joined(separator: " \u{00B7} ")) }
    return AccountHero(
      caption: "\(line.account.name) \u{00B7} \(words.kind)", figure: figure, lines: lines)
  }
}

/// Two columns of cards on a wide screen, one on a narrow one: `leading` and `trailing` side by
/// side, or `stacked` — the order a narrow screen reads them in, which is not always the two
/// columns one after the other. The break is the one Planning, Capital and a trip use.
struct AccountColumns<Leading: View, Trailing: View, Stacked: View>: View {
  @ViewBuilder var leading: Leading
  @ViewBuilder var trailing: Trailing
  @ViewBuilder var stacked: Stacked
  @State private var width: CGFloat = 0

  var body: some View {
    Group {
      if ScreenColumns.count(forWidth: width) == 2 {
        HStack(alignment: .top, spacing: AccountsMetrics.columnGap) {
          VStack(alignment: .leading, spacing: AccountsMetrics.cardGap) { leading }
            .frame(maxWidth: .infinity, alignment: .topLeading)
          VStack(alignment: .leading, spacing: AccountsMetrics.cardGap) { trailing }
            .frame(maxWidth: .infinity, alignment: .topLeading)
        }
      } else {
        VStack(alignment: .leading, spacing: AccountsMetrics.cardGap) { stacked }
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .measuredWidth($width)
  }
}

/// Intrinsic header buttons keep secondary actions quiet and transfers in the accent colour.
struct AccountActionRow: View {
  struct Action: Identifiable {
    var id: String
    var title: String
    var symbol: String
    var run: () -> Void
  }

  let actions: [Action]

  var body: some View {
    HStack(spacing: StyleMetrics.headerButtonGap) {
      ForEach(actions) { action in
        let button = Button(action: action.run) {
          Label {
            Text(verbatim: action.title)
          } icon: {
            Image(systemName: action.symbol)
          }
          .labelStyle(.titleOnly)
          .lineLimit(1)
        }
        .fixedSize()
        .accessibilityIdentifier(action.id)
        if action.id.hasSuffix("transfer") {
          button.buttonStyle(.primaryAction)
        } else {
          button.buttonStyle(.quietAction)
        }
      }
    }
  }
}

// Figma 5:36393, 5:36534, 5:36698.
struct AccountBalanceHero: View {
  @Environment(\.appTheme) private var theme
  let caption: String
  let figure: String
  var lines: [String] = []
  var figureIdentifier: String

  var body: some View {
    VStack(alignment: .leading, spacing: AccountsMetrics.heroGap) {
      Text(verbatim: caption)
        .appFont(.system(size: 12, weight: .medium))
        .foregroundStyle(theme.contentSecondary)
      Text(verbatim: figure)
        .appFont(.system(size: AccountsMetrics.balanceSize, weight: .semibold))
        .monospacedDigit()
        .accessibilityIdentifier(figureIdentifier)
      ForEach(Array(lines.enumerated()), id: \.offset) { index, line in
        Text(verbatim: line)
          .appFont(.system(size: index == 0 ? 12 : 11))
          .monospacedDigit()
          .foregroundStyle(theme.contentSecondary)
      }
    }
    .foregroundStyle(theme.contentPrimary)
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(AccountsMetrics.heroPadding)
    .background(theme.surfaceCard, in: .rect(cornerRadius: StyleMetrics.cardRadius))
    .overlay { RoundedRectangle(cornerRadius: StyleMetrics.cardRadius).strokeBorder(theme.borderCard, lineWidth: StyleMetrics.cardBorder) }
  }
}

enum AccountsMetrics {
  static let columnGap: CGFloat = 16 // Figma 5:36391.
  static let cardGap: CGFloat = 14 // Figma 5:36392.
  static let heroGap: CGFloat = 5 // Figma 5:36393.
  static let heroPadding: CGFloat = 18 // Figma 5:36393.
  static let balanceSize: CGFloat = 34 // Figma 5:36395.
  static let chartHeight: CGFloat = 90 // Figma 5:36593.
}
