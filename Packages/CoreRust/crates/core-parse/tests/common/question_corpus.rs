//! The corpus of questions, shared by the corpus tests and the benchmarks.

use core_parse::questions::{QuestionIntent, QuestionMeasure};

pub struct Expected {
    pub text: String,
    pub intent: QuestionIntent,
    pub terms: Vec<String>,
    pub period: String,
    pub compare: Option<String>,
    pub defaulted: bool,
    pub measure: QuestionMeasure,
}

fn ask(text: &str, terms: &[&str], period: &str, defaulted: bool, measure: QuestionMeasure) -> Expected {
    Expected {
        text: text.into(),
        intent: QuestionIntent::HowMuch,
        terms: terms.iter().map(|t| t.to_string()).collect(),
        period: period.into(),
        compare: None,
        defaulted,
        measure,
    }
}

fn compare(text: &str, terms: &[&str], period: &str, other: &str, defaulted: bool) -> Expected {
    Expected {
        text: text.into(),
        intent: QuestionIntent::Compare,
        terms: terms.iter().map(|t| t.to_string()).collect(),
        period: period.into(),
        compare: Some(other.into()),
        defaulted,
        measure: QuestionMeasure::Spending,
    }
}

fn shape(text: &str, intent: QuestionIntent, terms: &[&str], period: &str, defaulted: bool) -> Expected {
    Expected {
        text: text.into(),
        intent,
        terms: terms.iter().map(|t| t.to_string()).collect(),
        period: period.into(),
        compare: None,
        defaulted,
        measure: QuestionMeasure::Spending,
    }
}

pub fn hand() -> Vec<Expected> {
    vec![
        ask("сколько на такси в сентябре", &["about:такси"], "month:2026-09", false, QuestionMeasure::Spending),
        ask("Сколько на такси в сентябре?", &["about:такси"], "month:2026-09", false, QuestionMeasure::Spending),
        ask("сколько я потратил на такси?", &["about:такси"], "this_month", true, QuestionMeasure::Spending),
        ask("Сколько я потратила на кофе", &["about:кофе"], "this_month", true, QuestionMeasure::Spending),
        ask("сколько ушло на кофе в прошлом месяце", &["about:кофе"], "last_month", false, QuestionMeasure::Spending),
        ask("сколько ушло на кофе в этом месяце", &["about:кофе"], "this_month", false, QuestionMeasure::Spending),
        ask("сколько на еду за год", &["about:еду"], "last_months:12", false, QuestionMeasure::Spending),
        ask(
            "сколько на продукты в пятёрочке",
            &["about:продукты", "at:пятерочке"],
            "this_month",
            true,
            QuestionMeasure::Spending,
        ),
        ask("сколько в пятёрочке в сентябре", &["at:пятерочке"], "month:2026-09", false, QuestionMeasure::Spending),
        ask("сколько я потратил в сентябре 2025", &[], "month:2025-09", false, QuestionMeasure::Spending),
        ask("сколько потратил в сентябре прошлого года", &[], "month:2025-09", false, QuestionMeasure::Spending),
        ask("сколько потратил в январе этого года", &[], "month:2026-01", false, QuestionMeasure::Spending),
        ask("сколько за последние 30 дней", &[], "last_days:30", false, QuestionMeasure::Spending),
        ask("сколько на такси за последние 7 дней", &["about:такси"], "last_days:7", false, QuestionMeasure::Spending),
        ask("сколько на такси за 14 дней", &["about:такси"], "last_days:14", false, QuestionMeasure::Spending),
        ask(
            "сколько на кафе за последние 3 месяца",
            &["about:кафе"],
            "last_months:3",
            false,
            QuestionMeasure::Spending,
        ),
        ask("сколько на кафе за последние 2 недели", &["about:кафе"], "last_days:14", false, QuestionMeasure::Spending),
        ask("сколько на такси в декабре", &["about:такси"], "month:2025-12", false, QuestionMeasure::Spending),
        ask("сколько на такси в октябре", &["about:такси"], "month:2026-10", false, QuestionMeasure::Spending),
        ask("сколько на такси в мае", &["about:такси"], "month:2026-05", false, QuestionMeasure::Spending),
        ask("сколько на кафе во втором квартале", &["about:кафе"], "quarter:2026-Q2", false, QuestionMeasure::Spending),
        ask("сколько на кафе в 4 квартале", &["about:кафе"], "quarter:2026-Q4", false, QuestionMeasure::Spending),
        ask(
            "сколько на кафе в третьем квартале 2024",
            &["about:кафе"],
            "quarter:2024-Q3",
            false,
            QuestionMeasure::Spending,
        ),
        ask("сколько в этом квартале", &[], "this_quarter", false, QuestionMeasure::Spending),
        ask("сколько в прошлом квартале", &[], "last_quarter", false, QuestionMeasure::Spending),
        ask(
            "сколько на такси с 1 по 15 сентября",
            &["about:такси"],
            "range:2026-09-01..2026-09-15",
            false,
            QuestionMeasure::Spending,
        ),
        ask(
            "сколько на такси 15 сентября",
            &["about:такси"],
            "range:2026-09-15..2026-09-15",
            false,
            QuestionMeasure::Spending,
        ),
        ask("сколько потратил вчера", &[], "yesterday", false, QuestionMeasure::Spending),
        ask("сколько потратил сегодня", &[], "today", false, QuestionMeasure::Spending),
        ask("сколько на аптеку на прошлой неделе", &["about:аптеку"], "last_week", false, QuestionMeasure::Spending),
        ask("сколько на аптеку на этой неделе", &["about:аптеку"], "this_week", false, QuestionMeasure::Spending),
        ask("сколько на еду в 2025", &["about:еду"], "year:2025", false, QuestionMeasure::Spending),
        ask("сколько на еду в 2025 году", &["about:еду"], "year:2025", false, QuestionMeasure::Spending),
        ask("сколько на еду в прошлом году", &["about:еду"], "last_year", false, QuestionMeasure::Spending),
        ask("сколько на еду в этом году", &["about:еду"], "this_year", false, QuestionMeasure::Spending),
        ask("сколько на еду для Маши", &["about:еду", "forwhom:маши"], "this_month", true, QuestionMeasure::Spending),
        ask(
            "сколько на подарки для друзей в декабре",
            &["about:подарки", "forwhom:друзей"],
            "month:2025-12",
            false,
            QuestionMeasure::Spending,
        ),
        ask("сколько всего", &[], "this_month", true, QuestionMeasure::Spending),
        ask("сколько", &[], "this_month", true, QuestionMeasure::Spending),
        ask("сколько расходов в сентябре", &[], "month:2026-09", false, QuestionMeasure::Spending),
        ask("сколько на кофе и чай в сентябре", &["about:кофе чай"], "month:2026-09", false, QuestionMeasure::Spending),
        ask("сколько я заработал в сентябре", &[], "month:2026-09", false, QuestionMeasure::Income),
        ask("сколько заработал за 2025 год", &[], "year:2025", false, QuestionMeasure::Income),
        ask("сколько доходов в этом году", &[], "this_year", false, QuestionMeasure::Income),
        ask(
            "сколько заработал на фрилансе в прошлом месяце",
            &["about:фрилансе"],
            "last_month",
            false,
            QuestionMeasure::Income,
        ),
        ask(
            "how much did I spend on taxi in September",
            &["about:taxi"],
            "month:2026-09",
            false,
            QuestionMeasure::Spending,
        ),
        ask(
            "How much did I spend on taxi in September?",
            &["about:taxi"],
            "month:2026-09",
            false,
            QuestionMeasure::Spending,
        ),
        ask("how much on coffee last month", &["about:coffee"], "last_month", false, QuestionMeasure::Spending),
        ask(
            "how much did we spend on groceries this month",
            &["about:groceries"],
            "this_month",
            false,
            QuestionMeasure::Spending,
        ),
        ask("how much did I spend on groceries", &["about:groceries"], "this_month", true, QuestionMeasure::Spending),
        ask("how much did I spend in 2025", &[], "year:2025", false, QuestionMeasure::Spending),
        ask(
            "how much for coffee in the last 30 days",
            &["about:coffee"],
            "last_days:30",
            false,
            QuestionMeasure::Spending,
        ),
        ask(
            "how much on taxi over the past 2 weeks",
            &["about:taxi"],
            "last_days:14",
            false,
            QuestionMeasure::Spending,
        ),
        ask("how much on cafe in december", &["about:cafe"], "month:2025-12", false, QuestionMeasure::Spending),
        ask("how much on cafe in december 2024", &["about:cafe"], "month:2024-12", false, QuestionMeasure::Spending),
        ask("how much did I spend yesterday", &[], "yesterday", false, QuestionMeasure::Spending),
        ask(
            "how much on taxi in the third quarter",
            &["about:taxi"],
            "quarter:2026-Q3",
            false,
            QuestionMeasure::Spending,
        ),
        ask("how much on taxi in q2 2025", &["about:taxi"], "quarter:2025-Q2", false, QuestionMeasure::Spending),
        ask("how much at Starbucks in september", &["at:starbucks"], "month:2026-09", false, QuestionMeasure::Spending),
        ask("how much for Masha in september", &["about:masha"], "month:2026-09", false, QuestionMeasure::Spending),
        ask(
            "how much on taxi from 1 to 10 september",
            &["about:taxi"],
            "range:2026-09-01..2026-09-10",
            false,
            QuestionMeasure::Spending,
        ),
        ask("how much did I earn in 2025", &[], "year:2025", false, QuestionMeasure::Income),
        ask("how much income last month", &[], "last_month", false, QuestionMeasure::Income),
        ask("how much did I spend on taxi this year", &["about:taxi"], "this_year", false, QuestionMeasure::Spending),
        ask("how much did I spend on taxi last year", &["about:taxi"], "last_year", false, QuestionMeasure::Spending),
        ask("такси сентябрь", &["about:такси"], "month:2026-09", false, QuestionMeasure::Spending),
        ask("такси", &["about:такси"], "this_month", true, QuestionMeasure::Spending),
        ask("кофе вчера", &["about:кофе"], "yesterday", false, QuestionMeasure::Spending),
        ask("taxi september", &["about:taxi"], "month:2026-09", false, QuestionMeasure::Spending),
        ask("coffee last month", &["about:coffee"], "last_month", false, QuestionMeasure::Spending),
        compare("сравни кафе с прошлым годом", &["about:кафе"], "this_year", "last_year", false),
        compare("Сравни кафе с прошлым годом", &["about:кафе"], "this_year", "last_year", false),
        compare("сравни кафе с прошлым месяцем", &["about:кафе"], "this_month", "last_month", false),
        compare("сравни кафе в этом месяце с прошлым", &["about:кафе"], "this_month", "month:2026-09", false),
        compare("сравни такси в сентябре и августе", &["about:такси"], "month:2026-09", "month:2026-08", false),
        compare("сравни такси в сентябре с августом", &["about:такси"], "month:2026-09", "month:2026-08", false),
        compare("сравни расходы за 2026 и 2025", &[], "year:2026", "year:2025", false),
        compare("сравни кафе с августом", &["about:кафе"], "this_month", "month:2026-08", false),
        compare("сравни кафе", &["about:кафе"], "this_month", "last_month", true),
        compare("сравни кафе в сентябре", &["about:кафе"], "month:2026-09", "month:2026-08", false),
        compare("сравни кафе в этом году", &["about:кафе"], "this_year", "year:2025", false),
        compare("сравни траты этого месяца с прошлым годом", &[], "this_month", "last_year", false),
        compare("compare cafe with last year", &["about:cafe"], "this_year", "last_year", false),
        compare("compare cafe with last month", &["about:cafe"], "this_month", "last_month", false),
        compare("compare taxi in september with august", &["about:taxi"], "month:2026-09", "month:2026-08", false),
        compare("Compare taxi in September vs August", &["about:taxi"], "month:2026-09", "month:2026-08", false),
        compare("compare taxi this month with the previous", &["about:taxi"], "this_month", "month:2026-09", false),
        compare("compare cafe in 2026 with 2025", &["about:cafe"], "year:2026", "year:2025", false),
        compare("compare spending", &[], "this_month", "last_month", true),
        shape("на что ушло больше обычного", QuestionIntent::WhatGrew, &[], "this_month", true),
        shape("на что ушло больше обычного в сентябре", QuestionIntent::WhatGrew, &[], "month:2026-09", false),
        shape("на что ушло больше обычного в этом году", QuestionIntent::WhatGrew, &[], "this_year", false),
        shape("что выросло", QuestionIntent::WhatGrew, &[], "this_month", true),
        shape("что выросло в прошлом месяце", QuestionIntent::WhatGrew, &[], "last_month", false),
        shape("что подорожало", QuestionIntent::WhatGrew, &[], "this_month", true),
        shape("куда ушло больше обычного", QuestionIntent::WhatGrew, &[], "this_month", true),
        shape("what grew the most in september", QuestionIntent::WhatGrew, &[], "month:2026-09", false),
        shape("what grew this month", QuestionIntent::WhatGrew, &[], "this_month", false),
        shape("where did my spending increase last month", QuestionIntent::WhatGrew, &[], "last_month", false),
        shape("what did I spend more than usual on", QuestionIntent::WhatGrew, &[], "this_month", true),
        shape("на что больше всего потратил", QuestionIntent::Biggest, &[], "this_month", true),
        shape("на что больше всего в сентябре", QuestionIntent::Biggest, &[], "month:2026-09", false),
        shape("на что я больше всего тратил в прошлом году", QuestionIntent::Biggest, &[], "last_year", false),
        shape("топ категорий за год", QuestionIntent::Biggest, &[], "last_months:12", false),
        shape("what did I spend the most on in october", QuestionIntent::Biggest, &[], "month:2026-10", false),
        shape("top categories last month", QuestionIntent::Biggest, &[], "last_month", false),
        shape("biggest expenses in 2025", QuestionIntent::Biggest, &[], "year:2025", false),
    ]
}

const MONTH_NAMES: [(&str, &str, i64); 12] = [
    ("январе", "january", 1),
    ("феврале", "february", 2),
    ("марте", "march", 3),
    ("апреле", "april", 4),
    ("мае", "may", 5),
    ("июне", "june", 6),
    ("июле", "july", 7),
    ("августе", "august", 8),
    ("сентябре", "september", 9),
    ("октябре", "october", 10),
    ("ноябре", "november", 11),
    ("декабре", "december", 12),
];

/// Months after October have not begun this year: they mean last year's.
pub fn generated() -> Vec<Expected> {
    MONTH_NAMES
        .iter()
        .flat_map(|(ru, en, number)| {
            let year = if *number > 10 { 2025 } else { 2026 };
            let month = format!("month:{year:04}-{number:02}");
            [
                ask(&format!("сколько на кафе в {ru}"), &["about:кафе"], &month, false, QuestionMeasure::Spending),
                ask(&format!("how much on cafe in {en}"), &["about:cafe"], &month, false, QuestionMeasure::Spending),
            ]
        })
        .collect()
}

pub fn corpus() -> Vec<Expected> {
    let mut all = hand();
    all.extend(generated());
    all
}
