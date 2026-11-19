//! The numbers the model is built with, and how much an example still counts for.

/// Written into the model file, so a model trained under other numbers is recognisably a
/// different model and is refused rather than misread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CategoryModelOptions {
    /// The model turns on at 50 labelled parts and 5 per class.
    pub minimum_examples: i64,
    pub minimum_per_class: i64,
    /// Above this the category is filled in; below it, only offered. Basis points.
    pub confidence_threshold_bp: i64,
    /// Below this nothing is offered at all: a chip nobody would press is noise.
    pub suggestion_floor_bp: i64,
    /// Half a year: last winter still counts, the one before it barely does.
    pub half_life_days: i64,
    /// Smoothing of a feature, in thousandths of an example. The vocabulary runs to tens of
    /// thousands of grams; a whole example each would drown a class that has five.
    pub feature_smoothing_milli: i64,
    /// Smoothing of the prior, in thousandths. Classes are few, so one example is right.
    pub prior_smoothing_milli: i64,
    /// One sighting is a coincidence; the second makes a habit.
    pub exact_minimum_observations: i64,
    /// Up to three suggestions are always shown.
    pub top_k: i64,
}

impl CategoryModelOptions {
    pub const STANDARD: CategoryModelOptions = CategoryModelOptions {
        minimum_examples: 50,
        minimum_per_class: 5,
        confidence_threshold_bp: 6500,
        suggestion_floor_bp: 1500,
        half_life_days: 180,
        feature_smoothing_milli: 200,
        prior_smoothing_milli: 1000,
        exact_minimum_observations: 2,
        top_k: 3,
    };
}

impl Default for CategoryModelOptions {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// How much an example still counts for, by how long ago it was.
///
/// `weight = 1000 · 2^((day − anchor) / halfLife)`, in thousandths, worked out with integers and
/// a frozen table. A `pow` would have been shorter, but its last bits are not promised to be the
/// same on every platform — and these numbers go into a file that has to mean the same thing
/// wherever it is read.
pub mod recency {
    use core_kit::DateOnly;

    pub const UNIT: i64 = 1000;
    pub const FLOOR: i64 = 1;
    pub const CEILING: i64 = 64_000;

    /// 2^(i/64), in thousandths.
    pub const DOUBLING_TABLE: [i64; 64] = [
        1000, 1011, 1022, 1033, 1044, 1056, 1067, 1079, 1091, 1102, 1114, 1127, 1139, 1151, 1164, 1176, 1189, 1202,
        1215, 1228, 1242, 1255, 1269, 1283, 1297, 1311, 1325, 1340, 1354, 1369, 1384, 1399, 1414, 1430, 1445, 1461,
        1477, 1493, 1509, 1526, 1542, 1559, 1576, 1593, 1610, 1628, 1646, 1664, 1682, 1700, 1719, 1737, 1756, 1775,
        1795, 1814, 1834, 1854, 1874, 1895, 1915, 1936, 1957, 1978,
    ];

    /// Days between two dates, counted on the proleptic Gregorian calendar and nothing else: a
    /// weight written into the model file must not depend on which time zone the owner was in
    /// when it was trained. Howard Hinnant's `days_from_civil`, exact for every date this
    /// application can hold (the division truncates, as Swift's does).
    pub fn day_number(day: DateOnly) -> i64 {
        let year = if day.month <= 2 { day.year - 1 } else { day.year };
        let era = (if year >= 0 { year } else { year - 399 }) / 400;
        let year_of_era = year - era * 400;
        let day_of_year = (153 * (day.month + if day.month > 2 { -3 } else { 9 }) + 2) / 5 + day.day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    pub fn days(origin: DateOnly, day: DateOnly) -> i64 {
        day_number(day) - day_number(origin)
    }

    pub fn weight(days_from_anchor: i64, half_life: i64) -> i64 {
        if half_life <= 0 {
            return UNIT;
        }
        // Floored division, so a day before the anchor and a day after are treated alike.
        let mut whole = days_from_anchor / half_life;
        let mut remainder = days_from_anchor % half_life;
        if remainder < 0 {
            remainder += half_life;
            whole -= 1;
        }
        let index = (remainder * DOUBLING_TABLE.len() as i64 / half_life) as usize;
        let fraction = DOUBLING_TABLE[index.min(DOUBLING_TABLE.len() - 1)];
        let weight = if whole >= 0 {
            if whole >= 32 {
                return CEILING;
            }
            fraction << whole
        } else {
            if whole <= -32 {
                return FLOOR;
            }
            fraction >> -whole
        };
        weight.clamp(FLOOR, CEILING)
    }
}
