//! Questions about the money, asked in the entry line's question mode: the words they are made
//! of, the periods they name, the parser that reads their shape, the resolver that says what
//! their terms stand for, the rules of when the on-device model may be asked, and the check of
//! what it answers. Every figure of an answer is computed from the ledger; this part only says
//! what to compute.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use core_kit::kit::name_key::NameKey;
use core_kit::kit::relative_period::RelativePeriod;
use core_kit::kit::{character, text};
use core_kit::model::CategoryKind;
use core_kit::{DateOnly, MonthKey, Uuid, string_enum};
use serde::Deserialize;

use crate::text_normalizer::lowercased;

string_enum! {
    /// What a question asks for.
    pub enum QuestionIntent {
        /// «сколько на такси в сентябре»: one figure for a period.
        HowMuch = "howMuch",
        /// «сравни кафе с прошлым годом»: two periods side by side.
        Compare = "compare",
        /// «на что ушло больше обычного»: what grew beyond the usual.
        WhatGrew = "whatGrew",
        /// «на что больше всего»: the largest categories.
        Biggest = "biggest",
    }
}

string_enum! {
    /// Money out or money in.
    pub enum QuestionMeasure {
        Spending = "spending",
        Income = "income",
    }
}

string_enum! {
    /// How a word of the question was introduced: «на такси» is about, «в Пятёрочке» is a
    /// place, «для Маши» is a person. Only a hint for the catalogue lookup.
    pub enum QuestionTermHint {
        About = "about",
        At = "at",
        ForWhom = "forWhom",
    }
}

/// A phrase of the question that names something to narrow the figure to, as typed (folded:
/// lower case, «ё» as «е»).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QuestionTerm {
    pub text: String,
    pub hint: QuestionTermHint,
}

impl QuestionTerm {
    pub fn new(text: &str, hint: QuestionTermHint) -> Self {
        QuestionTerm { text: text.to_string(), hint }
    }

    pub fn about(text: &str) -> Self {
        Self::new(text, QuestionTermHint::About)
    }
}

/// A question read from words, before the catalogue is asked what its terms stand for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParsedQuestion {
    pub intent: QuestionIntent,
    pub measure: QuestionMeasure,
    pub terms: Vec<QuestionTerm>,
    /// The period asked about; this month when the question names none.
    pub period: RelativePeriod,
    /// The period it is compared with: always there for `Compare`, never for the others.
    pub compare_period: Option<RelativePeriod>,
    /// The question named no period, so `period` is the default and the answer offers others.
    pub period_was_defaulted: bool,
}

impl ParsedQuestion {
    pub fn new(intent: QuestionIntent) -> Self {
        ParsedQuestion {
            intent,
            measure: QuestionMeasure::Spending,
            terms: Vec::new(),
            period: RelativePeriod::ThisMonth,
            compare_period: None,
            period_was_defaulted: false,
        }
    }
}

string_enum! {
    /// Why a question was not read. The app turns it into words and a hint with an example.
    pub enum QuestionFailure {
        /// Nothing to read.
        Empty = "empty",
        /// Words, but no question the parser knows.
        NotUnderstood = "notUnderstood",
    }
}

// The words of a question, Russian and English merged into one table. Everything here is
// folded: lower case, «ё» as «е».

pub struct QuestionWords;

/// «последние 30 дней», «last 3 months»: the unit of the count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountUnit {
    Days,
    Weeks,
    Months,
    Years,
}

fn set(words: &[&str]) -> HashSet<String> {
    words.iter().map(|w| w.to_string()).collect()
}

static MONTHS: LazyLock<HashMap<String, i64>> = LazyLock::new(|| {
    let mut table = HashMap::new();
    for (stem, number) in [
        ("январ", 1),
        ("феврал", 2),
        ("апрел", 4),
        ("июн", 6),
        ("июл", 7),
        ("сентябр", 9),
        ("октябр", 10),
        ("ноябр", 11),
        ("декабр", 12),
    ] {
        for ending in ["ь", "я", "е", "ю", "ем"] {
            table.insert(format!("{stem}{ending}"), number);
        }
    }
    for (stem, number) in [("март", 3), ("август", 8)] {
        for ending in ["", "а", "е", "у", "ом"] {
            table.insert(format!("{stem}{ending}"), number);
        }
    }
    for form in ["май", "мая", "мае", "маю", "маем"] {
        table.insert(form.to_string(), 5);
    }
    let english = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    for (index, name) in english.iter().enumerate() {
        let number = index as i64 + 1;
        table.insert(name.to_string(), number);
        if *name != "may" {
            table.insert(name[..3].to_string(), number);
        }
    }
    table.insert("sept".into(), 9);
    table
});

/// Longest first, so «прошлом году» is tried before «году».
static PERIOD_PHRASES: LazyLock<Vec<(Vec<String>, RelativePeriod)>> = LazyLock::new(|| {
    use RelativePeriod::*;
    let groups: Vec<(&[&str], RelativePeriod)> = vec![
        (&["сегодня", "today"], Today),
        (&["вчера", "yesterday"], Yesterday),
        (&["этой неделе", "эта неделя", "эту неделю", "этой неделей", "this week", "текущей неделе"], ThisWeek),
        (
            &[
                "прошлой неделе",
                "прошлая неделя",
                "прошлую неделю",
                "прошлой неделей",
                "last week",
                "previous week",
                "неделю назад",
            ],
            LastWeek,
        ),
        (
            &[
                "этом месяце",
                "этот месяц",
                "этого месяца",
                "этим месяцем",
                "текущем месяце",
                "this month",
                "current month",
            ],
            ThisMonth,
        ),
        (
            &[
                "прошлом месяце",
                "прошлый месяц",
                "прошлого месяца",
                "прошлым месяцем",
                "предыдущем месяце",
                "last month",
                "previous month",
                "месяц назад",
                "month ago",
            ],
            LastMonth,
        ),
        (&["этом квартале", "этот квартал", "этого квартала", "этим кварталом", "this quarter"], ThisQuarter),
        (
            &[
                "прошлом квартале",
                "прошлый квартал",
                "прошлого квартала",
                "прошлым кварталом",
                "last quarter",
                "previous quarter",
            ],
            LastQuarter,
        ),
        (&["этом году", "этот год", "этого года", "этим годом", "текущем году", "this year", "current year"], ThisYear),
        (
            &[
                "прошлом году",
                "прошлый год",
                "прошлого года",
                "прошлым годом",
                "предыдущем году",
                "last year",
                "previous year",
                "год назад",
                "year ago",
                "годом ранее",
            ],
            LastYear,
        ),
        (&["неделю", "week", "past week"], LastDays(7)),
        (&["месяц", "past month"], LastDays(30)),
        (&["год", "past year", "12 months"], LastMonths(12)),
    ];
    let mut all: Vec<(Vec<String>, RelativePeriod)> = groups
        .into_iter()
        .flat_map(|(forms, period)| {
            forms.iter().map(move |f| (f.split(' ').map(String::from).collect::<Vec<_>>(), period))
        })
        .collect();
    all.sort_by_key(|(words, _)| std::cmp::Reverse(words.len()));
    all
});

static COUNT_LEADERS: LazyLock<HashSet<String>> =
    LazyLock::new(|| set(&["последние", "последних", "последний", "last", "past", "previous", "за"]));
static YEAR_WORDS: LazyLock<HashSet<String>> = LazyLock::new(|| set(&["год", "года", "году", "г", "year"]));
/// A preposition in front of a period belongs to it: «в сентябре», «за 2025», «in May».
static PERIOD_PREPOSITIONS: LazyLock<HashSet<String>> =
    LazyLock::new(|| set(&["в", "во", "за", "на", "in", "for", "during", "over", "within", "of"]));
static COMPARE_WORDS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    set(&["сравни", "сравнить", "сравните", "сравнение", "сравнивай", "compare", "comparison", "vs", "versus"])
});
static HOW_MUCH_WORDS: LazyLock<HashSet<String>> = LazyLock::new(|| set(&["сколько", "total", "итого"]));
/// Phrases (folded, space-joined) that ask what grew beyond the usual.
const GROWTH_PHRASES: &[&str] = &[
    "больше обычного",
    "больше чем обычно",
    "больше нормы",
    "выше обычного",
    "сверх обычного",
    "сверх нормы",
    "выросли",
    "выросло",
    "вырос",
    "выросла",
    "подорожало",
    "more than usual",
    "than usual",
    "above usual",
    "above normal",
    "more than normal",
    "grew",
    "grown",
    "increased",
    "went up",
    "spiked",
    "rose",
    "risen",
    "increase",
    "grow",
    "growing",
];
const BIGGEST_PHRASES: &[&str] = &[
    "больше всего",
    "самые большие",
    "самая большая",
    "самое большое",
    "самые крупные",
    "крупнейшие",
    "топ",
    "most on",
    "most of",
    "biggest",
    "largest",
    "top",
    "the most",
];
const INCOME_WORDS: &[&str] = &[
    "заработал",
    "заработала",
    "заработали",
    "заработок",
    "заработка",
    "доход",
    "дохода",
    "доходы",
    "доходов",
    "получил",
    "получила",
    "поступило",
    "поступления",
    "earned",
    "income",
    "made",
    "received",
    "earn",
    "earnings",
];
static INCOME: LazyLock<HashSet<String>> = LazyLock::new(|| set(INCOME_WORDS));
/// Words that carry no subject.
static NOISE: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let mut noise = set(&[
        "я",
        "мы",
        "мне",
        "мои",
        "моя",
        "мой",
        "моих",
        "мою",
        "мое",
        "нас",
        "у",
        "меня",
        "потратил",
        "потратила",
        "потратили",
        "потрачено",
        "потратить",
        "ушло",
        "ушел",
        "ушла",
        "ушли",
        "трачу",
        "тратил",
        "тратила",
        "тратим",
        "расход",
        "расходы",
        "расходов",
        "траты",
        "трат",
        "затраты",
        "затрат",
        "денег",
        "деньги",
        "всего",
        "было",
        "были",
        "а",
        "и",
        "ли",
        "это",
        "все",
        "всё",
        "что",
        "куда",
        "какие",
        "какой",
        "какая",
        "сколько",
        "please",
        "пожалуйста",
        "how",
        "much",
        "many",
        "did",
        "do",
        "does",
        "i",
        "we",
        "spend",
        "spent",
        "my",
        "our",
        "the",
        "a",
        "an",
        "total",
        "was",
        "were",
        "is",
        "are",
        "what",
        "which",
        "where",
        "me",
        "go",
        "went",
        "money",
        "expenses",
        "spending",
        "cost",
        "costs",
        "итого",
        "сумма",
        "суммарно",
        "общая",
        "общие",
        "рублей",
        "руб",
        "rub",
        "with",
        "с",
        "со",
        "от",
        "и",
        "than",
        "usual",
        "обычного",
        "обычно",
        "больше",
        "more",
        "most",
        "biggest",
        "largest",
        "top",
        "топ",
        "всего",
        "заработал",
        "заработала",
        "заработали",
        "earned",
        "income",
        "доход",
        "доходы",
        "получил",
        "получила",
        "made",
        "received",
        "стало",
        "стоило",
        "стоят",
        "cost",
        "категории",
        "категорий",
        "категория",
        "categories",
        "category",
        "over",
        "within",
        "during",
    ]);
    noise.extend(INCOME.iter().cloned());
    noise
});
/// Markers that open a subject or a place.
static ON_MARKERS: LazyLock<HashSet<String>> = LazyLock::new(|| set(&["на", "за", "по", "on", "for", "про", "about"]));
static AT_MARKERS: LazyLock<HashSet<String>> = LazyLock::new(|| set(&["в", "во", "at", "in", "из"]));
static FOR_WHOM_MARKERS: LazyLock<HashSet<String>> = LazyLock::new(|| set(&["для"]));
static LINK_WORDS: LazyLock<HashSet<String>> =
    LazyLock::new(|| set(&["с", "со", "with", "vs", "versus", "против", "and", "и", "to"]));
static BARE_LAST: LazyLock<HashSet<String>> =
    LazyLock::new(|| set(&["прошлым", "прошлого", "прошлый", "предыдущим", "previous", "last", "prior"]));
static QUESTION_STARTERS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    set(&[
        "сколько",
        "сравни",
        "сравнить",
        "how",
        "compare",
        "what",
        "where",
        "which",
        "куда",
        "что",
        "какие",
        "какой",
        "на",
    ])
});

impl QuestionWords {
    /// Splits a question into folded words. Letters and digits stay; everything else separates,
    /// so «такси?», «кафе,» and «(кофе)» read alike.
    pub fn tokens(written: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut current = String::new();
        for c in text::characters(&NameKey::fold(written)) {
            if character::is_letter(c) || character::is_number(c) {
                current.push_str(c);
            } else if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() {
            words.push(current);
        }
        words
    }

    pub fn month(word: &str) -> Option<i64> {
        MONTHS.get(word).copied()
    }

    pub fn unit(word: &str) -> Option<CountUnit> {
        match word {
            "день" | "дня" | "дней" | "day" | "days" | "сутки" | "суток" => Some(CountUnit::Days),
            "неделя" | "недели" | "недель" | "неделю" | "week" | "weeks" => {
                Some(CountUnit::Weeks)
            }
            "месяц" | "месяца" | "месяцев" | "month" | "months" => Some(CountUnit::Months),
            "год" | "года" | "лет" | "year" | "years" => Some(CountUnit::Years),
            _ => None,
        }
    }

    pub fn ordinal(word: &str) -> Option<i64> {
        match word {
            "1" | "первый" | "первом" | "первого" | "1st" | "first" | "1й" => Some(1),
            "2" | "второй" | "втором" | "второго" | "2nd" | "second" | "2й" => Some(2),
            "3" | "третий" | "третьем" | "третьего" | "3rd" | "third" | "3й" => Some(3),
            "4" | "четвертый" | "четвертом" | "четвертого" | "4th" | "fourth" | "4й" => {
                Some(4)
            }
            _ => None,
        }
    }

    pub fn is_quarter_word(word: &str) -> bool {
        ["квартал", "квартале", "квартала", "кварталом", "quarter"].contains(&word)
    }
}

/// `Int(text)` of Swift: an optional sign, then ASCII digits.
fn swift_int(written: &str) -> Option<i64> {
    let body = written.strip_prefix(['+', '-']).unwrap_or(written);
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    written.parse().ok()
}

/// A period named in a question and the words it took, a preposition in front of it included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundPeriod {
    pub period: RelativePeriod,
    pub span: std::ops::Range<usize>,
}

/// Finds the periods named in a question: «в сентябре», «за прошлый год», «последние 30 дней»,
/// «в третьем квартале», «с 1 по 15 сентября», «in 2025». A month named without a year is the
/// latest such month that has begun; a quarter works the same way.
pub struct QuestionPeriodReader;

impl QuestionPeriodReader {
    pub fn read(words: &[String], today: DateOnly) -> Vec<FoundPeriod> {
        let mut found: Vec<FoundPeriod> = Vec::new();
        let mut index = 0;
        while index < words.len() {
            if let Some((period, length)) = Self::matched(words, index, today) {
                let mut start = index;
                if start > 0
                    && PERIOD_PREPOSITIONS.contains(&words[start - 1])
                    && !found.iter().any(|f| f.span.contains(&(start - 1)))
                {
                    start -= 1;
                }
                found.push(FoundPeriod { period, span: start..index + length });
                index += length;
            } else {
                index += 1;
            }
        }
        found
    }

    fn matched(words: &[String], index: usize, today: DateOnly) -> Option<(RelativePeriod, usize)> {
        Self::match_range(words, index, today)
            .or_else(|| Self::match_date(words, index, today))
            .or_else(|| Self::match_counted(words, index))
            .or_else(|| Self::match_quarter(words, index, today))
            .or_else(|| Self::match_month(words, index, today))
            .or_else(|| Self::match_year(words, index))
            .or_else(|| Self::match_phrase(words, index))
    }

    /// «с 1 по 15 сентября», «from 1 to 15 September».
    fn match_range(words: &[String], index: usize, today: DateOnly) -> Option<(RelativePeriod, usize)> {
        if index + 4 >= words.len() || !["с", "from"].contains(&words[index].as_str()) {
            return None;
        }
        let first = day(&words[index + 1])?;
        if !["по", "to", "until", "till"].contains(&words[index + 2].as_str()) {
            return None;
        }
        let last = day(&words[index + 3])?;
        let month = QuestionWords::month(&words[index + 4])?;
        let mut length = 5;
        let mut year = default_year(month, today);
        if index + 5 < words.len()
            && let Some(explicit) = four_digit_year(&words[index + 5])
        {
            year = explicit;
            length = 6;
            if index + 6 < words.len() && YEAR_WORDS.contains(&words[index + 6]) {
                length = 7;
            }
        }
        let key = MonthKey::new(year, month);
        if first > last || last > RelativePeriod::last_day(key).day {
            return None;
        }
        Some((RelativePeriod::Range(DateOnly::new(year, month, first), DateOnly::new(year, month, last)), length))
    }

    /// «15 сентября», «15 september 2025».
    fn match_date(words: &[String], index: usize, today: DateOnly) -> Option<(RelativePeriod, usize)> {
        if index + 1 >= words.len() {
            return None;
        }
        let day_number = day(&words[index])?;
        let month = QuestionWords::month(&words[index + 1])?;
        let mut year = default_year(month, today);
        let mut length = 2;
        if index + 2 < words.len()
            && let Some(explicit) = four_digit_year(&words[index + 2])
        {
            year = explicit;
            length = 3;
        }
        if day_number > RelativePeriod::last_day(MonthKey::new(year, month)).day {
            return None;
        }
        let date = DateOnly::new(year, month, day_number);
        Some((RelativePeriod::Range(date, date), length))
    }

    /// «последние 30 дней», «last 3 months», «за 30 дней».
    fn match_counted(words: &[String], index: usize) -> Option<(RelativePeriod, usize)> {
        let mut cursor = index;
        if COUNT_LEADERS.contains(&words[cursor]) {
            cursor += 1;
        }
        if cursor >= words.len() {
            return None;
        }
        let count = swift_int(&words[cursor]).filter(|c| *c > 0)?;
        if cursor + 1 >= words.len() {
            return None;
        }
        let unit = QuestionWords::unit(&words[cursor + 1])?;
        // A bare number needs a leader: «30 дней» alone is not a period.
        if cursor == index {
            return None;
        }
        let length = cursor + 2 - index;
        match unit {
            CountUnit::Days => (count <= 3_660).then_some((RelativePeriod::LastDays(count), length)),
            CountUnit::Weeks => (count <= 520).then_some((RelativePeriod::LastDays(count * 7), length)),
            CountUnit::Months => (count <= 120).then_some((RelativePeriod::LastMonths(count), length)),
            CountUnit::Years => (count <= 10).then_some((RelativePeriod::LastMonths(count * 12), length)),
        }
    }

    /// «в третьем квартале», «Q3 2026».
    fn match_quarter(words: &[String], index: usize, today: DateOnly) -> Option<(RelativePeriod, usize)> {
        let word = &words[index];
        let mut number: Option<i64> = None;
        let mut length = 0;
        let characters = text::characters(word);
        if characters.len() == 2
            && characters[0] == "q"
            && let Some(value) = swift_int(characters[1]).filter(|v| (1..=4).contains(v))
        {
            number = Some(value);
            length = 1;
        } else if let Some(value) = QuestionWords::ordinal(word) {
            let mut next = index + 1;
            // «3-м квартале» is split into «3», «м».
            if next < words.len() && (words[next] == "м" || words[next] == "й") {
                next += 1;
            }
            if next < words.len() && QuestionWords::is_quarter_word(&words[next]) {
                number = Some(value);
                length = next + 1 - index;
            }
        }
        let number = number?;
        let mut year = today.year;
        if (today.year, (today.month - 1) / 3 + 1) < (year, number) {
            year -= 1;
        }
        let end = index + length;
        if end < words.len()
            && let Some(explicit) = four_digit_year(&words[end])
        {
            return Some((RelativePeriod::Quarter { year: explicit, number }, length + 1));
        }
        Some((RelativePeriod::Quarter { year, number }, length))
    }

    /// «в сентябре», «сентябрь 2025», «in May of last year».
    fn match_month(words: &[String], index: usize, today: DateOnly) -> Option<(RelativePeriod, usize)> {
        let month = QuestionWords::month(&words[index])?;
        let next = index + 1;
        if next < words.len()
            && let Some(year) = four_digit_year(&words[next])
        {
            let mut length = 2;
            if next + 1 < words.len() && YEAR_WORDS.contains(&words[next + 1]) {
                length = 3;
            }
            return Some((RelativePeriod::Month(MonthKey::new(year, month)), length));
        }
        if next + 1 < words.len() {
            let (first, second) = (words[next].as_str(), words[next + 1].as_str());
            let names_year = YEAR_WORDS.contains(second) || second == "году";
            if ["прошлого", "прошлом", "last"].contains(&first) && names_year {
                return Some((RelativePeriod::Month(MonthKey::new(today.year - 1, month)), 3));
            }
            if ["этого", "этом", "this"].contains(&first) && names_year {
                return Some((RelativePeriod::Month(MonthKey::new(today.year, month)), 3));
            }
        }
        Some((RelativePeriod::Month(MonthKey::new(default_year(month, today), month)), 1))
    }

    /// «в 2025», «за 2025 год».
    fn match_year(words: &[String], index: usize) -> Option<(RelativePeriod, usize)> {
        let year = four_digit_year(&words[index])?;
        let length = if index + 1 < words.len() && YEAR_WORDS.contains(&words[index + 1]) { 2 } else { 1 };
        Some((RelativePeriod::Year(year), length))
    }

    /// «в прошлом году», «last month», «today».
    fn match_phrase(words: &[String], index: usize) -> Option<(RelativePeriod, usize)> {
        for (phrase, period) in PERIOD_PHRASES.iter() {
            let end = index + phrase.len();
            if end > words.len() || words[index..end] != phrase[..] {
                continue;
            }
            // The bare «неделю / месяц / год / week» asks for the span only after «за» or
            // «past»: «год» or «week» on its own is more often part of a name.
            if phrase.len() == 1
                && ["неделю", "месяц", "год", "week"].contains(&phrase[0].as_str())
                && !(index > 0 && ["за", "past", "last"].contains(&words[index - 1].as_str()))
            {
                continue;
            }
            return Some((*period, phrase.len()));
        }
        None
    }
}

fn day(word: &str) -> Option<i64> {
    swift_int(word).filter(|v| (1..=31).contains(v))
}

fn default_year(month: i64, today: DateOnly) -> i64 {
    if month > today.month { today.year - 1 } else { today.year }
}

fn four_digit_year(word: &str) -> Option<i64> {
    if text::count(word) != 4 {
        return None;
    }
    swift_int(word).filter(|y| (1990..=2100).contains(y))
}

/// The question parser: a fixed set of shapes, Russian and English at once.
///
/// Shapes: «сколько [на X] [в Y] [за период]», «сравни X [период] с [период]», «на что ушло
/// больше обычного [за период]», «на что больше всего [за период]». Inside the question mode of
/// the entry line a bare «такси сентябрь» is read as «сколько».
pub struct QuestionParser;

impl QuestionParser {
    pub fn parse(written: &str, today: DateOnly) -> Result<ParsedQuestion, QuestionFailure> {
        let words = QuestionWords::tokens(written);
        if words.is_empty() {
            return Err(QuestionFailure::Empty);
        }
        let padded = format!(" {} ", words.join(" "));
        let growth = GROWTH_PHRASES.iter().find(|p| padded.contains(&format!(" {p} "))).copied();
        let biggest = BIGGEST_PHRASES.iter().find(|p| padded.contains(&format!(" {p} "))).copied();
        let explicit = if words.iter().any(|w| COMPARE_WORDS.contains(w)) {
            Some(QuestionIntent::Compare)
        } else if growth.is_some() {
            Some(QuestionIntent::WhatGrew)
        } else if biggest.is_some() {
            Some(QuestionIntent::Biggest)
        } else {
            None
        };
        // Words that belong to the shape of the question are not terms.
        let mut consumed: BTreeSet<usize> = BTreeSet::new();
        for phrase in [growth, biggest].into_iter().flatten() {
            let pieces: Vec<&str> = phrase.split(' ').collect();
            for start in 0..=words.len().saturating_sub(pieces.len()) {
                if start + pieces.len() <= words.len()
                    && words[start..start + pieces.len()].iter().map(String::as_str).eq(pieces.iter().copied())
                {
                    consumed.extend(start..start + pieces.len());
                }
            }
        }
        let found = QuestionPeriodReader::read(&words, today);
        let mut linked: Vec<bool> = Vec::new();
        for entry in &found {
            consumed.extend(entry.span.clone());
            let is_linked = entry.span.start >= 1 && LINK_WORDS.contains(&words[entry.span.start - 1]);
            if is_linked {
                consumed.insert(entry.span.start - 1);
            }
            linked.push(is_linked);
        }
        // «сравни … с прошлым»: the period behind the link is left bare.
        let mut previous_of_base = false;
        if explicit == Some(QuestionIntent::Compare) {
            for index in 0..words.len() {
                if consumed.contains(&index) || !BARE_LAST.contains(&words[index]) {
                    continue;
                }
                // «с прошлым» and «with the previous»: the link, maybe an article, the bare word.
                let mut link = index as isize - 1;
                if link > 0 && ["the", "тем", "тем же"].contains(&words[link as usize].as_str()) {
                    link -= 1;
                }
                if link >= 0 && LINK_WORDS.contains(&words[link as usize]) {
                    previous_of_base = true;
                    consumed.extend(link as usize..=index);
                }
            }
        }
        let terms = Self::read_terms(&words, &consumed);
        let measure =
            if words.iter().any(|w| INCOME.contains(w)) { QuestionMeasure::Income } else { QuestionMeasure::Spending };
        let mut intent = explicit;
        if intent.is_none() {
            let asks_how_much = words.iter().any(|w| HOW_MUCH_WORDS.contains(w))
                || padded.contains(" how many ")
                || padded.contains(" how much ");
            if asks_how_much || !terms.is_empty() || !found.is_empty() {
                intent = Some(QuestionIntent::HowMuch);
            }
        }
        let Some(intent) = intent else { return Err(QuestionFailure::NotUnderstood) };
        let periods: Vec<RelativePeriod> = found.iter().map(|f| f.period).collect();
        if intent == QuestionIntent::Compare {
            let (base, other) = Self::comparison(&periods, &linked, previous_of_base, today);
            return Ok(ParsedQuestion {
                intent,
                measure,
                terms,
                period: base,
                compare_period: Some(other),
                period_was_defaulted: periods.is_empty() && !previous_of_base,
            });
        }
        Ok(ParsedQuestion {
            intent,
            measure,
            terms,
            period: periods.first().copied().unwrap_or(RelativePeriod::ThisMonth),
            compare_period: None,
            period_was_defaulted: periods.is_empty(),
        })
    }

    /// Does a line read like a question? A hint for a nudge toward the question mode; the mode,
    /// never the text, decides whether Enter writes an operation.
    pub fn looks_like_question(written: &str) -> bool {
        let trimmed = text::trimmed_spaces(written);
        if trimmed.starts_with('?') || trimmed.starts_with('¿') {
            return true;
        }
        QuestionWords::tokens(trimmed).first().is_some_and(|first| QUESTION_STARTERS.contains(first))
    }

    /// The terms: runs of words between the markers, noise left out.
    fn read_terms(words: &[String], consumed: &BTreeSet<usize>) -> Vec<QuestionTerm> {
        let mut terms = Vec::new();
        let mut run: Vec<&str> = Vec::new();
        let mut hint = QuestionTermHint::About;
        let flush = |run: &mut Vec<&str>, hint: QuestionTermHint, terms: &mut Vec<QuestionTerm>| {
            if !run.is_empty() {
                terms.push(QuestionTerm::new(&run.join(" "), hint));
            }
            run.clear();
        };
        for (index, word) in words.iter().enumerate() {
            if consumed.contains(&index) {
                continue;
            }
            if FOR_WHOM_MARKERS.contains(word) {
                flush(&mut run, hint, &mut terms);
                hint = QuestionTermHint::ForWhom;
            } else if AT_MARKERS.contains(word) {
                flush(&mut run, hint, &mut terms);
                hint = QuestionTermHint::At;
            } else if ON_MARKERS.contains(word) {
                flush(&mut run, hint, &mut terms);
                hint = QuestionTermHint::About;
            } else if NOISE.contains(word) || COMPARE_WORDS.contains(word) || LINK_WORDS.contains(word) {
                continue;
            } else {
                run.push(word);
            }
        }
        flush(&mut run, hint, &mut terms);
        terms.truncate(3);
        terms
    }

    /// The base and the other period of a comparison.
    fn comparison(
        periods: &[RelativePeriod],
        linked: &[bool],
        previous_of_base: bool,
        today: DateOnly,
    ) -> (RelativePeriod, RelativePeriod) {
        if previous_of_base {
            let base = periods.first().copied().unwrap_or(RelativePeriod::ThisMonth);
            return (base, base.previous(today));
        }
        match periods.len() {
            0 => (RelativePeriod::ThisMonth, RelativePeriod::LastMonth),
            1 => {
                let period = periods[0];
                if !linked[0] {
                    return (period, period.previous(today));
                }
                (Self::counterpart(&period), period)
            }
            _ => (periods[0], periods[1]),
        }
    }

    /// What the other side of «с прошлым годом» is: this year, this month, this quarter; for a
    /// named month the month now, for a span of days the same span ending today.
    fn counterpart(period: &RelativePeriod) -> RelativePeriod {
        if let Some(current) = period.current_counterpart() {
            return current;
        }
        match period {
            RelativePeriod::Year(_) => RelativePeriod::ThisYear,
            RelativePeriod::Quarter { .. } => RelativePeriod::ThisQuarter,
            _ => RelativePeriod::ThisMonth,
        }
    }
}

/// One name of the owner's catalogue the question may refer to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QuestionName {
    pub id: Uuid,
    pub name: String,
    /// The parent category of a subcategory.
    pub parent_id: Option<Uuid>,
    /// Income or expense, for categories.
    pub kind: Option<CategoryKind>,
}

impl QuestionName {
    pub fn new(id: Uuid, name: &str) -> Self {
        QuestionName { id, name: name.to_string(), parent_id: None, kind: None }
    }
}

/// The names a question is read against. Nothing but names and ids: this is also all a
/// language model is ever shown of the owner's data.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct QuestionCatalog {
    pub categories: Vec<QuestionName>,
    pub places: Vec<QuestionName>,
    pub people: Vec<QuestionName>,
    pub events: Vec<QuestionName>,
    pub payment_methods: Vec<QuestionName>,
}

/// What a phrase of the question stands for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum QuestionSubject {
    Category {
        id: Uuid,
        name: String,
    },
    Subcategory {
        id: Uuid,
        name: String,
        parent_id: Uuid,
    },
    Place {
        id: Uuid,
        name: String,
    },
    Person {
        id: Uuid,
        name: String,
    },
    Event {
        id: Uuid,
        name: String,
    },
    PaymentMethod {
        id: Uuid,
        name: String,
    },
    /// Not a name of the catalogue: a word to find in the descriptions of operations.
    Text(String),
}

impl QuestionSubject {
    fn of_category(name: &QuestionName) -> Self {
        match name.parent_id {
            Some(parent_id) => QuestionSubject::Subcategory { id: name.id, name: name.name.clone(), parent_id },
            None => QuestionSubject::Category { id: name.id, name: name.name.clone() },
        }
    }

    fn sort_name(&self) -> String {
        match self {
            QuestionSubject::Category { id, name }
            | QuestionSubject::Place { id, name }
            | QuestionSubject::Person { id, name }
            | QuestionSubject::Event { id, name }
            | QuestionSubject::PaymentMethod { id, name }
            | QuestionSubject::Subcategory { id, name, .. } => NameKey::fold(name) + &id.uuid_string(),
            QuestionSubject::Text(text) => text.clone(),
        }
    }
}

/// A term with what it was understood as and what else it could have been.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResolvedTerm {
    pub term: QuestionTerm,
    pub chosen: QuestionSubject,
    pub alternatives: Vec<QuestionSubject>,
}

/// A question with every term settled: ready to be answered, and to be shown as «Понял так: …»
/// with the means to correct each part.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResolvedQuestion {
    pub parsed: ParsedQuestion,
    pub terms: Vec<ResolvedTerm>,
}

impl ResolvedQuestion {
    pub fn intent(&self) -> QuestionIntent {
        self.parsed.intent
    }

    pub fn measure(&self) -> QuestionMeasure {
        self.parsed.measure
    }

    pub fn period(&self) -> RelativePeriod {
        self.parsed.period
    }

    pub fn compare_period(&self) -> Option<RelativePeriod> {
        self.parsed.compare_period
    }

    /// The owner picked another reading of a term: it becomes the chosen one and the old choice
    /// joins the alternatives.
    pub fn choosing(&self, subject: &QuestionSubject, index: usize) -> ResolvedQuestion {
        let Some(term) = self.terms.get(index) else { return self.clone() };
        if term.chosen == *subject {
            return self.clone();
        }
        let mut copy = self.clone();
        let mut alternatives = vec![term.chosen.clone()];
        alternatives.extend(term.alternatives.iter().cloned());
        copy.terms[index].alternatives = alternatives.into_iter().filter(|a| a != subject).collect();
        copy.terms[index].chosen = subject.clone();
        copy
    }

    /// The owner picked another period («прошлый месяц» under the answer).
    pub fn with_period(&self, period: RelativePeriod) -> ResolvedQuestion {
        let mut copy = self.clone();
        copy.parsed.period = period;
        copy.parsed.period_was_defaulted = false;
        copy
    }

    /// The periods offered under an answer to a question that named none: last month, last
    /// year and the last 30 days — those not already shown.
    pub fn period_links(&self) -> Vec<RelativePeriod> {
        if !self.parsed.period_was_defaulted {
            return Vec::new();
        }
        [RelativePeriod::LastMonth, RelativePeriod::LastYear, RelativePeriod::LastDays(30)]
            .into_iter()
            .filter(|p| *p != self.parsed.period)
            .collect()
    }
}

pub struct QuestionResolver;

impl QuestionResolver {
    /// Names that match a phrase no better than this are not a match.
    pub const THRESHOLD: i64 = 55;

    pub fn resolve(parsed: &ParsedQuestion, catalog: &QuestionCatalog) -> ResolvedQuestion {
        ResolvedQuestion {
            parsed: parsed.clone(),
            terms: parsed.terms.iter().map(|t| Self::resolve_term(t, parsed.measure, catalog)).collect(),
        }
    }

    pub fn resolve_term(term: &QuestionTerm, measure: QuestionMeasure, catalog: &QuestionCatalog) -> ResolvedTerm {
        let phrase = QuestionWords::tokens(&term.text);
        if phrase.is_empty() {
            return ResolvedTerm {
                term: term.clone(),
                chosen: QuestionSubject::Text(term.text.clone()),
                alternatives: Vec::new(),
            };
        }
        let mut ranked: Vec<(i64, QuestionSubject)> = Vec::new();
        let mut consider =
            |names: &[QuestionName], weight: i64, bonus: bool, make: &dyn Fn(&QuestionName) -> QuestionSubject| {
                for name in names {
                    let score = Self::match_score(&phrase, &name.name);
                    if score < Self::THRESHOLD {
                        continue;
                    }
                    let mut rank = score * 100 + weight * 10;
                    if bonus {
                        rank += 15;
                    }
                    // A category of the other kind is a reading of last resort, though its name
                    // is the same.
                    if let Some(kind) = name.kind
                        && (kind == CategoryKind::Income) != (measure == QuestionMeasure::Income)
                    {
                        rank -= 30;
                    }
                    ranked.push((rank, make(name)));
                }
            };
        if term.hint != QuestionTermHint::ForWhom {
            consider(&catalog.categories, 3, false, &QuestionSubject::of_category);
            consider(&catalog.places, 2, term.hint == QuestionTermHint::At, &|n| QuestionSubject::Place {
                id: n.id,
                name: n.name.clone(),
            });
            consider(&catalog.events, 1, false, &|n| QuestionSubject::Event { id: n.id, name: n.name.clone() });
            consider(&catalog.payment_methods, 1, term.hint == QuestionTermHint::At, &|n| {
                QuestionSubject::PaymentMethod { id: n.id, name: n.name.clone() }
            });
        }
        consider(&catalog.people, 2, term.hint == QuestionTermHint::ForWhom, &|n| QuestionSubject::Person {
            id: n.id,
            name: n.name.clone(),
        });
        // Equal ranks fall back to the name, so the choice never depends on the order of the
        // catalogue.
        ranked.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.sort_name().cmp(&right.1.sort_name())));
        let written = QuestionSubject::Text(phrase.join(" "));
        let Some((_, best)) = ranked.first().cloned() else {
            return ResolvedTerm { term: term.clone(), chosen: written, alternatives: Vec::new() };
        };
        let mut alternatives: Vec<QuestionSubject> =
            ranked.iter().skip(1).map(|(_, s)| s.clone()).filter(|s| *s != best).take(3).collect();
        alternatives.push(written);
        ResolvedTerm { term: term.clone(), chosen: best, alternatives }
    }

    /// 100 for the same words, 90 for the same words in another case, 55–70 when the phrase is
    /// part of a longer name («кофе» in «Кофе и чай»), 0 otherwise.
    pub fn match_score(phrase: &[String], name: &str) -> i64 {
        let name_words = QuestionWords::tokens(name);
        if name_words.is_empty() {
            return 0;
        }
        if phrase == name_words.as_slice() {
            return 100;
        }
        let mut free = name_words;
        for word in phrase {
            match free.iter().position(|w| Self::words_match(word, w)) {
                Some(position) => {
                    free.remove(position);
                }
                None => return 0,
            }
        }
        if free.is_empty() {
            return 90;
        }
        (70 - 5 * free.len() as i64).max(55)
    }

    /// The same word in another case or number: a common beginning that leaves at most a short
    /// ending apart («пятёрочке» / «пятёрочка», «продуктах» / «продукты»).
    pub fn words_match(left: &str, right: &str) -> bool {
        if left == right {
            return true;
        }
        let a = text::characters(left);
        let b = text::characters(right);
        let shortest = a.len().min(b.len());
        if shortest < 3 || a.len().abs_diff(b.len()) > 3 {
            return false;
        }
        let mut common = 0;
        while common < shortest && a[common] == b[common] {
            common += 1;
        }
        let vowels = ["а", "е", "и", "о", "у", "ы", "э", "ю", "я"];
        match shortest {
            // «еда» / «еде»: only the vowel of an ending changes.
            3 => common == 2 && a.len() == b.len() && vowels.contains(&a[2]) && vowels.contains(&b[2]),
            4 => common >= 3 && a.len().abs_diff(b.len()) <= 1,
            _ => common >= 4.max(shortest - 2),
        }
    }
}

// When the entry line asks and when it records.

string_enum! {
    /// What the entry line is for at the moment. A question is asked in its own mode, switched by
    /// a button, so a line that happens to read like a question is never taken for one.
    pub enum EntryLineMode {
        Entry = "entry",
        Question = "question",
    }
}

/// What Enter does with the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryLineAction {
    /// Parse the line as an operation and write it (after the usual questions).
    RecordEntry,
    /// Answer the line. No operation is ever written.
    AskQuestion,
}

pub struct QuestionLineGuard;

impl QuestionLineGuard {
    /// The mode alone decides. The text never does: that is the whole point of the mode.
    pub fn action(mode: EntryLineMode) -> EntryLineAction {
        if mode == EntryLineMode::Question { EntryLineAction::AskQuestion } else { EntryLineAction::RecordEntry }
    }

    /// In the entry mode, should the line offer to switch to the question mode? A nudge that
    /// changes nothing by itself.
    pub fn offers_question_mode(written: &str, mode: EntryLineMode) -> bool {
        mode == EntryLineMode::Entry && QuestionParser::looks_like_question(written)
    }
}

string_enum! {
    /// What the system says about the on-device language model.
    pub enum QuestionModelAvailability {
        Available = "available",
        /// Apple Intelligence is switched off in the system settings.
        NotEnabled = "notEnabled",
        /// This device cannot run it.
        DeviceNotEligible = "deviceNotEligible",
        /// The model is still being downloaded.
        NotReady = "notReady",
        /// The region or the language is not supported.
        Unsupported = "unsupported",
    }
}

string_enum! {
    pub enum QuestionLanguage {
        Russian = "russian",
        English = "english",
        Other = "other",
    }
}

impl QuestionLanguage {
    /// The script the question is mostly written in.
    pub fn detect(written: &str) -> QuestionLanguage {
        let mut cyrillic = 0;
        let mut latin = 0;
        for c in written.chars() {
            match c as u32 {
                0x0400..=0x04FF => cyrillic += 1,
                0x41..=0x5A | 0x61..=0x7A => latin += 1,
                _ => {}
            }
        }
        if cyrillic == 0 && latin == 0 {
            return QuestionLanguage::Other;
        }
        if cyrillic >= latin { QuestionLanguage::Russian } else { QuestionLanguage::English }
    }
}

pub struct QuestionModelPolicy;

impl QuestionModelPolicy {
    /// The model is asked only when the own parser did not understand, the model is available,
    /// and the question is in English: it does not read Russian well enough to be trusted with
    /// a figure, and the templates cover Russian.
    pub fn should_ask_model(written: &str, failure: QuestionFailure, availability: QuestionModelAvailability) -> bool {
        failure == QuestionFailure::NotUnderstood
            && availability == QuestionModelAvailability::Available
            && QuestionLanguage::detect(written) == QuestionLanguage::English
    }
}

/// Why the app could not answer and what to try, as keys of the string catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QuestionFallback {
    /// «Не понял вопрос.»
    pub message_key: String,
    /// Shapes that work: «сколько на … в …», «сравни … с …».
    pub example_keys: Vec<String>,
    /// How to turn the model on, or why it is not there; `None` when it needs no word.
    pub hint_key: Option<String>,
}

impl QuestionFallback {
    pub const EXAMPLES: [&'static str; 3] =
        ["question.example.howMuch", "question.example.compare", "question.example.whatGrew"];

    pub fn make(failure: QuestionFailure, availability: QuestionModelAvailability) -> QuestionFallback {
        let examples: Vec<String> = Self::EXAMPLES.iter().map(|e| e.to_string()).collect();
        match failure {
            QuestionFailure::Empty => QuestionFallback {
                message_key: "question.fallback.empty".into(),
                example_keys: examples,
                hint_key: None,
            },
            QuestionFailure::NotUnderstood => {
                let hint = match availability {
                    QuestionModelAvailability::Available => None,
                    QuestionModelAvailability::NotEnabled => Some("question.hint.enableAppleIntelligence"),
                    QuestionModelAvailability::DeviceNotEligible => Some("question.hint.deviceNotEligible"),
                    QuestionModelAvailability::NotReady => Some("question.hint.modelNotReady"),
                    QuestionModelAvailability::Unsupported => Some("question.hint.modelUnsupported"),
                };
                QuestionFallback {
                    message_key: "question.fallback.notUnderstood".into(),
                    example_keys: examples,
                    hint_key: hint.map(String::from),
                }
            }
        }
    }
}

// The on-device model: what it is given, what it returns, and the check of it.

/// What the on-device language model is given: the text of the question and the names of
/// categories, places, people, events and payment accounts. Never an amount, a date of an
/// operation or a description.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelQueryInput {
    pub question: String,
    pub categories: Vec<String>,
    pub places: Vec<String>,
    pub people: Vec<String>,
    pub events: Vec<String>,
    pub payment_methods: Vec<String>,
    /// Today, so «last month» can be told from «September».
    pub today: String,
}

impl ModelQueryInput {
    /// Names beyond these are left out: the prompt stays small.
    pub const NAME_LIMIT: usize = 150;
    pub const NAME_LENGTH: usize = 40;

    pub fn new(question: &str, catalog: &QuestionCatalog, today: DateOnly) -> Self {
        let names = |list: &[QuestionName]| -> Vec<String> {
            let mut seen = HashSet::new();
            let mut result = Vec::new();
            for item in list {
                let name = text::prefix(&item.name.replace('\n', " "), Self::NAME_LENGTH);
                if seen.insert(NameKey::fold(&name)) {
                    result.push(name);
                }
                if result.len() == Self::NAME_LIMIT {
                    break;
                }
            }
            result
        };
        ModelQueryInput {
            question: question.to_string(),
            categories: names(&catalog.categories),
            places: names(&catalog.places),
            people: names(&catalog.people),
            events: names(&catalog.events),
            payment_methods: names(&catalog.payment_methods),
            today: today.iso(),
        }
    }

    /// The instructions and the data, as one prompt in English. The model is told to answer
    /// with the query only and to use the names exactly as listed.
    pub fn prompt(&self) -> String {
        let mut lines: Vec<String> = [
            "You turn a question about personal finances into a query. You never compute amounts.",
            "Reply with a JSON object: intent (how_much | compare | what_grew | biggest | unknown),",
            "measure (spending | income), terms (a list of {name, kind}), period, compare_period.",
            "kind is category, place, person, event, payment_method or text (a word to find in",
            "descriptions). For the first five, name must be copied exactly from the lists below.",
            "period and compare_period use: today, yesterday, this_week, last_week, this_month,",
            "last_month, this_quarter, last_quarter, this_year, last_year, last_days:N,",
            "last_months:N, month:YYYY-MM, quarter:YYYY-Qn, year:YYYY, range:YYYY-MM-DD..YYYY-MM-DD.",
        ]
        .iter()
        .map(|l| l.to_string())
        .collect();
        lines.push(format!("Leave period out when the question names none. Today is {}.", self.today));
        for (title, items) in [
            ("Categories", &self.categories),
            ("Places", &self.places),
            ("People", &self.people),
            ("Events", &self.events),
            ("Payment accounts", &self.payment_methods),
        ] {
            if !items.is_empty() {
                lines.push(format!("{title}: {}", items.join("; ")));
            }
        }
        lines.push(format!("Question: {}", self.question));
        lines.join("\n")
    }
}

/// One term of the query the model returns.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct ModelQueryTerm {
    pub name: String,
    pub kind: String,
}

/// The query the model returns.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct ModelQueryOutput {
    pub intent: String,
    #[serde(default)]
    pub measure: Option<String>,
    #[serde(default)]
    pub terms: Option<Vec<ModelQueryTerm>>,
    #[serde(default)]
    pub period: Option<String>,
    #[serde(default, rename = "compare_period")]
    pub compare_period: Option<String>,
}

impl ModelQueryOutput {
    pub fn new(intent: &str) -> Self {
        ModelQueryOutput { intent: intent.to_string(), measure: None, terms: None, period: None, compare_period: None }
    }

    /// Reads the first JSON object of the reply; models wrap it in words and fences.
    pub fn decode(reply: &str) -> Option<ModelQueryOutput> {
        let open = reply.find('{')?;
        let close = reply.rfind('}')?;
        if open >= close {
            return None;
        }
        serde_json::from_str(&reply[open..=close]).ok()
    }
}

/// Why a reply of the model is not used.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ModelQueryRejection {
    UnknownIntent,
    /// A name the catalogue does not have: the model made it up.
    UnknownName(String),
    BadPeriod(String),
}

pub struct ModelQueryValidator;

impl ModelQueryValidator {
    /// Checks a reply against the catalogue and turns it into a question ready to answer.
    /// Nothing the model says reaches a figure unchecked.
    pub fn validate(
        output: &ModelQueryOutput,
        catalog: &QuestionCatalog,
        today: DateOnly,
    ) -> Result<ResolvedQuestion, ModelQueryRejection> {
        let intent = match lowercased(&output.intent).as_str() {
            "how_much" => QuestionIntent::HowMuch,
            "compare" => QuestionIntent::Compare,
            "what_grew" => QuestionIntent::WhatGrew,
            "biggest" => QuestionIntent::Biggest,
            _ => return Err(ModelQueryRejection::UnknownIntent),
        };
        let measure = if output.measure.as_deref().map(lowercased).as_deref() == Some("income") {
            QuestionMeasure::Income
        } else {
            QuestionMeasure::Spending
        };
        let read = |token: &Option<String>| -> Result<Option<RelativePeriod>, ModelQueryRejection> {
            match token.as_deref().filter(|t| !t.is_empty()) {
                None => Ok(None),
                Some(token) => RelativePeriod::from_token(token)
                    .map(Some)
                    .ok_or_else(|| ModelQueryRejection::BadPeriod(token.to_string())),
            }
        };
        let period = read(&output.period)?;
        let other = read(&output.compare_period)?;
        let mut resolved = Vec::new();
        let mut terms = Vec::new();
        for term in output.terms.iter().flatten() {
            let phrase = QuestionWords::tokens(&term.name);
            if phrase.is_empty() {
                continue;
            }
            let subject = match lowercased(&term.kind).as_str() {
                "text" => Some(QuestionSubject::Text(phrase.join(" "))),
                "category" => Self::lookup(&phrase, &catalog.categories, QuestionSubject::of_category),
                "place" => Self::lookup(&phrase, &catalog.places, |n| QuestionSubject::Place {
                    id: n.id,
                    name: n.name.clone(),
                }),
                "person" => Self::lookup(&phrase, &catalog.people, |n| QuestionSubject::Person {
                    id: n.id,
                    name: n.name.clone(),
                }),
                "event" => Self::lookup(&phrase, &catalog.events, |n| QuestionSubject::Event {
                    id: n.id,
                    name: n.name.clone(),
                }),
                "payment_method" => Self::lookup(&phrase, &catalog.payment_methods, |n| {
                    QuestionSubject::PaymentMethod { id: n.id, name: n.name.clone() }
                }),
                _ => return Err(ModelQueryRejection::UnknownName(term.name.clone())),
            };
            let Some(subject) = subject else { return Err(ModelQueryRejection::UnknownName(term.name.clone())) };
            let hint = match subject {
                QuestionSubject::Place { .. } | QuestionSubject::PaymentMethod { .. } => QuestionTermHint::At,
                QuestionSubject::Person { .. } => QuestionTermHint::ForWhom,
                _ => QuestionTermHint::About,
            };
            let asked = QuestionTerm::new(&phrase.join(" "), hint);
            terms.push(asked.clone());
            resolved.push(ResolvedTerm { term: asked, chosen: subject, alternatives: Vec::new() });
        }
        let mut base = period.unwrap_or(RelativePeriod::ThisMonth);
        let mut compared = None;
        if intent == QuestionIntent::Compare {
            if let Some(other) = other
                && period.is_none()
                && let Some(counterpart) = other.current_counterpart()
            {
                base = counterpart;
            }
            compared = Some(other.unwrap_or_else(|| base.previous(today)));
        }
        let parsed = ParsedQuestion {
            intent,
            measure,
            terms,
            period: base,
            compare_period: compared,
            period_was_defaulted: period.is_none() && other.is_none(),
        };
        Ok(ResolvedQuestion { parsed, terms: resolved })
    }

    fn lookup(
        phrase: &[String],
        names: &[QuestionName],
        make: impl Fn(&QuestionName) -> QuestionSubject,
    ) -> Option<QuestionSubject> {
        // The model must copy a name; a spelling that is only close is a name it made up.
        names.iter().find(|n| QuestionResolver::match_score(phrase, &n.name) >= 90).map(make)
    }
}
