//! Words the entry line understands. English and Russian are merged into one table on purpose:
//! both languages are recognised at the same time, whatever the interface language is.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use core_kit::model::{ForWhom, TransactionKind};

use crate::reading::TermUnit;

/// A phrase stored already normalised and split into words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase<M> {
    pub words: Vec<String>,
    pub meaning: M,
}

impl<M> Phrase<M> {
    pub fn new(written: &str, meaning: M) -> Self {
        Phrase { words: written.split(' ').filter(|w| !w.is_empty()).map(String::from).collect(), meaning }
    }
}

/// Longest phrases first, keeping the order of equal ones, so "возврат денег" is tried before
/// "возврат".
fn sorted<M: Clone>(phrases: Vec<Phrase<M>>) -> Vec<Phrase<M>> {
    let mut phrases = phrases;
    phrases.sort_by_key(|p| std::cmp::Reverse(p.words.len()));
    phrases
}

fn set(words: &[&[&str]]) -> HashSet<String> {
    words.iter().flat_map(|w| w.iter()).map(|w| w.to_string()).collect()
}

/// Two tables joined, the first one winning a key both have.
fn merged<V: Copy>(first: &[(&str, V)], second: &[(&str, V)]) -> HashMap<String, V> {
    let mut map: HashMap<String, V> = second.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    for (k, v) in first {
        map.insert(k.to_string(), *v);
    }
    map
}

fn phrases(lists: &[&[&str]]) -> Vec<Vec<String>> {
    lists.iter().map(|p| p.iter().map(|w| w.to_string()).collect()).collect()
}

use ForWhom::{Family, Friends, Me, Partner};
use TransactionKind::{Income, Refund, Reimbursement};

const ENGLISH_KIND_PHRASES: &[(&str, TransactionKind)] = &[
    ("money back", Reimbursement),
    ("paid me back", Reimbursement),
    ("reimbursement", Reimbursement),
    ("reimbursed", Reimbursement),
    ("refund", Refund),
    ("refunded", Refund),
    ("income", Income),
    ("salary", Income),
    ("paycheck", Income),
];

const RUSSIAN_KIND_PHRASES: &[(&str, TransactionKind)] = &[
    ("возврат денег", Reimbursement),
    ("возврат средств", Reimbursement),
    ("вернули долг", Reimbursement),
    ("возврат", Refund),
    ("возврата", Refund),
    ("вернул покупку", Refund),
    ("доход", Income),
    ("доходы", Income),
    ("зарплата", Income),
    ("зп", Income),
    ("аванс", Income),
];

const ENGLISH_DATE_PHRASES: &[(&str, i64)] = &[("day before yesterday", -2), ("today", 0), ("yesterday", -1)];
const RUSSIAN_DATE_PHRASES: &[(&str, i64)] = &[("сегодня", 0), ("вчера", -1), ("позавчера", -2)];

const ENGLISH_FOR_WHOM: &[(&str, ForWhom)] = &[
    ("me", Me),
    ("myself", Me),
    ("self", Me),
    ("partner", Partner),
    ("girlfriend", Partner),
    ("boyfriend", Partner),
    ("wife", Partner),
    ("husband", Partner),
    ("spouse", Partner),
    ("friend", Friends),
    ("friends", Friends),
    ("family", Family),
    ("parents", Family),
    ("mom", Family),
    ("dad", Family),
    ("kids", Family),
];

const RUSSIAN_FOR_WHOM: &[(&str, ForWhom)] = &[
    ("себе", Me),
    ("мне", Me),
    ("девушке", Partner),
    ("партнеру", Partner),
    ("жене", Partner),
    ("мужу", Partner),
    ("парню", Partner),
    ("другу", Friends),
    ("друзьям", Friends),
    ("семье", Family),
    ("родителям", Family),
    ("маме", Family),
    ("папе", Family),
    ("детям", Family),
];

const RUSSIAN_DECLINED_FOR_WHOM: &[(&str, ForWhom)] = &[
    ("себя", Me),
    ("друзей", Friends),
    ("девушки", Partner),
    ("партнера", Partner),
    ("партнерши", Partner),
    ("жены", Partner),
    ("мужа", Partner),
    ("парня", Partner),
    ("друга", Friends),
    ("семьи", Family),
    ("родителей", Family),
    ("мамы", Family),
    ("папы", Family),
    ("детей", Family),
];

const ENGLISH_CURRENCY_WORDS: &[(&str, &str)] = &[
    ("rub", "RUB"),
    ("ruble", "RUB"),
    ("rubles", "RUB"),
    ("rouble", "RUB"),
    ("roubles", "RUB"),
    ("usd", "USD"),
    ("dollar", "USD"),
    ("dollars", "USD"),
    ("buck", "USD"),
    ("bucks", "USD"),
    ("eur", "EUR"),
    ("euro", "EUR"),
    ("euros", "EUR"),
    ("kzt", "KZT"),
    ("tenge", "KZT"),
    ("cny", "CNY"),
    ("yuan", "CNY"),
    ("yuans", "CNY"),
    ("rmb", "CNY"),
    ("try", "TRY"),
    ("lira", "TRY"),
    ("liras", "TRY"),
    ("aed", "AED"),
    ("dirham", "AED"),
    ("dirhams", "AED"),
    ("gel", "GEL"),
    ("lari", "GEL"),
    ("amd", "AMD"),
    ("dram", "AMD"),
    ("drams", "AMD"),
    ("thb", "THB"),
    ("baht", "THB"),
    ("bahts", "THB"),
];

const RUSSIAN_CURRENCY_WORDS: &[(&str, &str)] = &[
    ("р", "RUB"),
    ("руб", "RUB"),
    ("рубль", "RUB"),
    ("рубля", "RUB"),
    ("рублей", "RUB"),
    ("рублях", "RUB"),
    ("рубли", "RUB"),
    ("доллар", "USD"),
    ("доллара", "USD"),
    ("долларов", "USD"),
    ("долларах", "USD"),
    ("бакс", "USD"),
    ("баксов", "USD"),
    ("евро", "EUR"),
    ("тенге", "KZT"),
    ("юань", "CNY"),
    ("юаня", "CNY"),
    ("юаней", "CNY"),
    ("лира", "TRY"),
    ("лиры", "TRY"),
    ("лир", "TRY"),
    ("дирхам", "AED"),
    ("дирхама", "AED"),
    ("дирхамов", "AED"),
    ("лари", "GEL"),
    ("драм", "AMD"),
    ("драма", "AMD"),
    ("драмов", "AMD"),
    ("бат", "THB"),
    ("бата", "THB"),
    ("батов", "THB"),
];

const MONTHS: &[&str] = &[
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

const ENGLISH_TERM_UNITS: &[(&str, TermUnit)] = &[
    ("d", TermUnit::Day),
    ("day", TermUnit::Day),
    ("days", TermUnit::Day),
    ("w", TermUnit::Week),
    ("wk", TermUnit::Week),
    ("week", TermUnit::Week),
    ("weeks", TermUnit::Week),
    ("m", TermUnit::Month),
    ("mo", TermUnit::Month),
    ("mos", TermUnit::Month),
    ("month", TermUnit::Month),
    ("months", TermUnit::Month),
    ("y", TermUnit::Year),
    ("yr", TermUnit::Year),
    ("yrs", TermUnit::Year),
    ("year", TermUnit::Year),
    ("years", TermUnit::Year),
];

const RUSSIAN_TERM_UNITS: &[(&str, TermUnit)] = &[
    ("д", TermUnit::Day),
    ("дн", TermUnit::Day),
    ("день", TermUnit::Day),
    ("дня", TermUnit::Day),
    ("дней", TermUnit::Day),
    ("н", TermUnit::Week),
    ("нед", TermUnit::Week),
    ("неделя", TermUnit::Week),
    ("недели", TermUnit::Week),
    ("неделю", TermUnit::Week),
    ("недель", TermUnit::Week),
    ("м", TermUnit::Month),
    ("мес", TermUnit::Month),
    ("месяц", TermUnit::Month),
    ("месяца", TermUnit::Month),
    ("месяцев", TermUnit::Month),
    ("г", TermUnit::Year),
    ("год", TermUnit::Year),
    ("года", TermUnit::Year),
    ("лет", TermUnit::Year),
];

const RUSSIAN_DETERMINERS: &[&str] = &[
    "мой",
    "моя",
    "мое",
    "мои",
    "моего",
    "моей",
    "моему",
    "моим",
    "моих",
    "мою",
    "моими",
    "твой",
    "твоя",
    "твое",
    "твои",
    "твоего",
    "твоей",
    "твоему",
    "твоим",
    "твоих",
    "твою",
    "твоими",
    "свой",
    "своя",
    "свое",
    "свои",
    "своего",
    "своей",
    "своему",
    "своим",
    "своих",
    "свою",
    "своими",
    "наш",
    "наша",
    "наше",
    "наши",
    "нашего",
    "нашей",
    "нашему",
    "нашим",
    "наших",
    "нашу",
    "нашими",
    "ваш",
    "ваша",
    "ваше",
    "ваши",
    "вашего",
    "вашей",
    "вашему",
    "вашим",
    "ваших",
    "вашу",
    "вашими",
    "его",
    "ее",
    "их",
    "этот",
    "эта",
    "это",
    "эти",
    "этого",
    "этой",
    "этому",
    "этим",
    "этих",
    "эту",
    "этими",
];

/// The joined tables.
pub struct Lexicon {
    pub kind_phrases: Vec<Phrase<TransactionKind>>,
    pub date_phrases: Vec<Phrase<i64>>,
    pub for_whom_words: HashMap<String, ForWhom>,
    /// Declined forms read only right after «для» / «for». English words do not decline.
    pub declined_for_whom_words: HashMap<String, ForWhom>,
    pub currency_words: HashMap<String, String>,
    pub wordlike_currency_codes: HashSet<String>,
    pub wordlike_currency_names: HashSet<String>,
    /// Read as part of the marker in front of them, never as a name of their own.
    pub determiners: HashSet<String>,
    pub time_words: HashSet<String>,
    /// A count or a day is not the amount while another number is there.
    pub words_after_a_count: HashSet<String>,
    pub months_before_a_day: HashSet<String>,
    pub person_markers: HashSet<String>,
    pub from_markers: HashSet<String>,
    pub place_markers: HashSet<String>,
    pub half_words: HashSet<String>,
    pub with_words: HashSet<String>,
    pub evenly_words: HashSet<String>,
    pub and_words: HashSet<String>,
    pub gift_words: HashSet<String>,
    pub paid_for_markers: HashSet<String>,
    pub transfer_words: HashSet<String>,
    pub transfer_from_markers: HashSet<String>,
    pub transfer_to_markers: HashSet<String>,
    pub cashback_words: HashSet<String>,
    pub discount_words: HashSet<String>,
    pub cashback_phrases: Vec<Vec<String>>,
    pub percent_words: HashSet<String>,
    pub time_markers: HashSet<String>,
    /// Longest first, so «со своего счёта» is tried before «со счёта».
    pub without_card_phrases: Vec<Vec<String>>,
    pub warranty_words: HashSet<String>,
    pub return_words: HashSet<String>,
    pub term_prepositions: HashSet<String>,
    pub term_units: HashMap<String, TermUnit>,
    pub self_employed_words: HashSet<String>,
    pub goal_markers: HashSet<String>,
    pub debt_markers: HashSet<String>,
    pub russian_advance_words: HashSet<String>,
    pub russian_advance_marker: &'static str,
    pub russian_salary_periods: HashSet<String>,
}

/// Symbols of the currencies enabled out of the box. The dirham has no single-rune symbol, so
/// only its code and name are recognised.
pub fn currency_symbol(c: &str) -> Option<&'static str> {
    match c {
        "\u{20BD}" => Some("RUB"),
        "$" => Some("USD"),
        "\u{20AC}" => Some("EUR"),
        "\u{20B8}" => Some("KZT"),
        "\u{00A5}" => Some("CNY"),
        "\u{20BA}" => Some("TRY"),
        "\u{20BE}" => Some("GEL"),
        "\u{058F}" => Some("AMD"),
        "\u{0E3F}" => Some("THB"),
        _ => None,
    }
}

pub static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    let kind = |list: &[(&str, TransactionKind)]| list.iter().map(|(w, k)| Phrase::new(w, *k)).collect::<Vec<_>>();
    let date = |list: &[(&str, i64)]| list.iter().map(|(w, d)| Phrase::new(w, *d)).collect::<Vec<_>>();
    let mut without_card = phrases(&[
        &["from", "account"],
        &["from", "the", "account"],
        &["by", "account"],
        &["со", "счета"],
        &["с", "счета"],
        &["со", "своего", "счета"],
        &["счетом"],
    ]);
    without_card.sort_by_key(|p| std::cmp::Reverse(p.len()));
    let currency_words: HashMap<String, String> = {
        let mut map: HashMap<String, String> =
            RUSSIAN_CURRENCY_WORDS.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        for (k, v) in ENGLISH_CURRENCY_WORDS {
            map.insert(k.to_string(), v.to_string());
        }
        map
    };
    Lexicon {
        kind_phrases: sorted([kind(ENGLISH_KIND_PHRASES), kind(RUSSIAN_KIND_PHRASES)].concat()),
        date_phrases: sorted([date(ENGLISH_DATE_PHRASES), date(RUSSIAN_DATE_PHRASES)].concat()),
        for_whom_words: merged(ENGLISH_FOR_WHOM, RUSSIAN_FOR_WHOM),
        declined_for_whom_words: merged(RUSSIAN_DECLINED_FOR_WHOM, &[]),
        currency_words,
        wordlike_currency_codes: set(&[&["try", "gel", "amd"]]),
        wordlike_currency_names: set(&[&["rub", "dram", "drams", "buck"], &["драма", "драм", "лира", "лиры", "лир"]]),
        determiners: set(&[
            &["my", "our", "your", "his", "her", "their", "the", "a", "an", "this", "that", "these", "those"],
            RUSSIAN_DETERMINERS,
        ]),
        time_words: set(&[
            &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "weekend"],
            MONTHS,
            &["morning", "afternoon", "evening", "night", "noon", "midnight", "breakfast", "lunch", "dinner"],
            &[
                "понедельник",
                "вторник",
                "среда",
                "среду",
                "четверг",
                "пятница",
                "пятницу",
                "суббота",
                "субботу",
                "воскресенье",
                "выходные",
                "выходной",
            ],
            &[
                "январе",
                "феврале",
                "марте",
                "апреле",
                "мае",
                "июне",
                "июле",
                "августе",
                "сентябре",
                "октябре",
                "ноябре",
                "декабре",
            ],
            &["обед", "полдень", "полночь", "ночь"],
        ]),
        words_after_a_count: set(&[
            &[
                "pcs", "pc", "piece", "pieces", "pack", "packs", "bottles", "kg", "g", "lb", "lbs", "oz", "l", "ml",
                "liter", "liters", "litre", "litres", "hour", "hours", "min", "mins", "minutes", "days", "nights",
                "weeks", "months",
            ],
            MONTHS,
            &[
                "шт",
                "штук",
                "штуки",
                "штука",
                "уп",
                "упак",
                "упаковки",
                "упаковок",
                "пачки",
                "пачек",
                "бутылки",
                "бутылок",
                "кг",
                "г",
                "гр",
                "грамм",
                "граммов",
                "л",
                "литр",
                "литра",
                "литров",
                "мл",
                "час",
                "часа",
                "часов",
                "мин",
                "минут",
                "минуты",
                "дня",
                "дней",
                "ночи",
                "ночей",
                "недели",
                "недель",
                "месяца",
                "месяцев",
                "января",
                "февраля",
                "марта",
                "апреля",
                "мая",
                "июня",
                "июля",
                "августа",
                "сентября",
                "октября",
                "ноября",
                "декабря",
            ],
        ]),
        months_before_a_day: set(&[MONTHS]),
        person_markers: set(&[&["for"], &["для"]]),
        from_markers: set(&[&["from"], &["от"]]),
        place_markers: set(&[&["at", "in"], &["в", "во"]]),
        half_words: set(&[&["split", "halves"], &["пополам"]]),
        with_words: set(&[&["with"], &["с", "со"]]),
        evenly_words: set(&[&["evenly", "equally"], &["поровну"]]),
        and_words: set(&[&["and"], &["и"]]),
        gift_words: set(&[&["treated"], &["угостил", "угостила", "угостили", "угощаю", "подарил", "подарила"]]),
        paid_for_markers: set(&[&["за"]]),
        transfer_words: set(&[
            &["transfer", "transferred", "moved"],
            &["перевод", "перевел", "перевела", "перевели", "перевести", "перевожу", "перекинул", "перекинула"],
        ]),
        transfer_from_markers: set(&[&["from"], &["с", "со"]]),
        transfer_to_markers: set(&[&["to", "into"], &["на", "в", "во"]]),
        cashback_words: set(&[
            &["cashback", "cash-back"],
            &[
                "кэшбэк",
                "кэшбек",
                "кешбэк",
                "кешбек",
                "кэшбэка",
                "кэшбека",
                "кешбэка",
                "кешбека",
                "кэшбэком",
                "кэшбеком",
                "кешбэком",
                "кешбеком",
            ],
        ]),
        discount_words: set(&[&["discount", "discounted"], &["скидка", "скидку", "скидки", "скидкой"]]),
        cashback_phrases: phrases(&[&["cash", "back"]]),
        percent_words: set(&[&["%", "percent", "pct"], &["процент", "процента", "процентов", "проц"]]),
        time_markers: set(&[&["at"], &["в", "во"]]),
        without_card_phrases: without_card,
        warranty_words: set(&[&["warranty", "guarantee"], &["гарантия", "гарантии", "гарантию"]]),
        return_words: set(&[&["return", "returnable"], &["возврат", "возврата"]]),
        term_prepositions: set(&[&["for"], &["на"]]),
        term_units: merged(ENGLISH_TERM_UNITS, RUSSIAN_TERM_UNITS),
        self_employed_words: set(&[&["смз"]]),
        goal_markers: set(&[&["goal", "goals"], &["цель", "цели", "целей", "накопление"]]),
        debt_markers: set(&[
            &["loan", "loans", "credit", "debt", "mortgage"],
            &["кредит", "кредиту", "кредита", "долг", "долгу", "долга", "займ", "займу", "ипотека"],
        ]),
        russian_advance_words: set(&[&["аванс"]]),
        russian_advance_marker: "за",
        russian_salary_periods: set(&[&[
            "январь",
            "февраль",
            "март",
            "апрель",
            "май",
            "июнь",
            "июль",
            "август",
            "сентябрь",
            "октябрь",
            "ноябрь",
            "декабрь",
            "месяц",
            "полмесяца",
        ]]),
    }
});
