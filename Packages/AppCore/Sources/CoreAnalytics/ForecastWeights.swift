import Foundation

extension MonthForecast {
  public enum HalfLife: Int, Hashable, Sendable, CaseIterable {
    case unweighted = 0
    case days14 = 14
    case days30 = 30
    case days60 = 60
  }

  public struct Configuration: Hashable, Sendable {
    public let method: Method
    public let halfLife: HalfLife

    public init(method: Method, halfLife: HalfLife = .unweighted) {
      self.method = method
      self.halfLife = method == .rate ? .unweighted : halfLife
    }

    /// Stable order breaks ties without depending on dictionary traversal.
    public static let candidates: [Configuration] =
      [Configuration(method: .rate)]
      + [Method.window, .weekday].flatMap { method in
        HalfLife.allCases.map { Configuration(method: method, halfLife: $0) }
      }
  }
}

enum ForecastWeights {
  /// Decimal approximations of 2^(-1 / halfLife), rounded to 28 significant digits.
  /// Repeated multiplication keeps money and weighting out of binary floating point.
  private static let decay: [MonthForecast.HalfLife: Decimal] = [
    .days14: Decimal(string: "0.9516951530106196096056267096") ?? 1,
    .days30: Decimal(string: "0.9771599684342459548351542199") ?? 1,
    .days60: Decimal(string: "0.9885140203528961353574041729") ?? 1,
  ]

  private static let tables: [MonthForecast.HalfLife: [Decimal]] = Dictionary(
    uniqueKeysWithValues: MonthForecast.HalfLife.allCases.map { halfLife in
      var values = [Decimal(1)]
      for _ in 1..<MonthForecast.windowLength {
        values.append((values.last ?? 1) * (decay[halfLife] ?? 1))
      }
      return (halfLife, values)
    })

  /// Oldest to newest; yesterday has weight one.
  static func days(count: Int, halfLife: MonthForecast.HalfLife) -> [Decimal] {
    guard count > 0, let table = tables[halfLife] else { return [] }
    return Array(table.prefix(min(count, MonthForecast.windowLength)).reversed())
  }

  /// The inverse weighted empirical CDF. At an exact boundary the lower value wins.
  static func quantile(
    sorted: [(value: Decimal, weight: Decimal)], at probability: Decimal
  ) -> Decimal? {
    quantiles(sorted: sorted, probabilities: [probability]).first
  }

  /// Sorted probabilities are answered in one pass over the cumulative weights.
  static func quantiles(
    sorted: [(value: Decimal, weight: Decimal)], probabilities: [Decimal]
  ) -> [Decimal] {
    let total = sorted.reduce(Decimal(0)) { $0 + max(0, $1.weight) }
    guard total > 0 else { return [] }
    let thresholds = probabilities.map { max(0, min(1, $0)) * total }
    var answers: [Decimal] = []
    var cumulative = Decimal(0)
    for sample in sorted where sample.weight > 0 {
      cumulative += sample.weight
      while answers.count < thresholds.count && cumulative >= thresholds[answers.count] {
        answers.append(sample.value)
      }
    }
    return answers
  }
}
