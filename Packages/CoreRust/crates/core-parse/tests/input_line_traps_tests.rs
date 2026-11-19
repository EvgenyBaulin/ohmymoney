//! Ловушки строки ввода.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::kit::text;
use core_kit::model::{AmountProblem, ForWhom, ParserVocabulary, TransactionKind};
use core_kit::{DateOnly, Uuid};

fn assert_kind(line: &str, kind: TransactionKind) {
    assert_eq!(parse(line).kind, kind, "«{line}»");
}

#[test]
fn aNegativeResultIsNotAnAmount() {
    let difference = parse("кофе 100-250");
    assert_eq!(difference.amount, None);
    assert!(!difference.is_saveable());
    assert_eq!(difference.note, "кофе 100-250");
    let negative = parse("кофе -250");
    assert_eq!(negative.amount, None);
    assert!(!negative.is_saveable());
    let expression = parse("ремонт 1000-2000-500");
    assert_eq!(expression.amount, None);
    assert!(!expression.is_saveable());
}

#[test]
fn zeroIsStillAnAmount() {
    assert_eq!(parse("кофе 0").amount, Some(dec("0")));
    assert_eq!(parse("кофе 250-250").amount, Some(dec("0")));
}

#[test]
fn aMinusInsideAPositiveFormulaStillWorks() {
    let result = parse("1500\u{00D7}3\u{2212}2000 ремонт");
    assert_eq!(result.amount, Some(dec("2500")));
    assert_eq!(result.amount_expression.as_deref(), Some("1500\u{00D7}3\u{2212}2000"));
}

#[test]
fn anAdvanceForAJobIsAnExpense() {
    let prepayment = parse("аванс за ремонт 50000");
    assert_eq!(prepayment.kind, TransactionKind::Expense);
    assert_eq!(prepayment.amount, Some(dec("50000")));
    assert_eq!(prepayment.note, "аванс за ремонт");
    let kitchen = parse("аванс за кухню 120000 вчера");
    assert_eq!(kitchen.kind, TransactionKind::Expense);
    assert_eq!(kitchen.note, "аванс за кухню");
    let salary = parse("аванс 50000");
    assert_eq!(salary.kind, TransactionKind::Income);
    assert!(salary.note.is_empty());
    let month = parse("аванс за сентябрь 50000");
    assert_eq!(month.kind, TransactionKind::Income);
    assert_eq!(month.note, "за сентябрь");
    assert_kind("аванс за этот месяц 50000", TransactionKind::Income);
}

#[test]
fn aLeadingPlusGluedToAWordLeavesTheNote() {
    let cashback = parse("+кэшбэк 250");
    assert_eq!(cashback.kind, TransactionKind::Income);
    assert_eq!(cashback.amount, Some(dec("250")));
    assert_eq!(cashback.note, "кэшбэк");
    let place = parse("+Пятёрочка 300");
    assert_eq!(place.kind, TransactionKind::Income);
    assert_eq!(place.place_id, Some(pyaterochka()));
    assert!(place.note.is_empty());
}

#[test]
fn aPlusSigningTheAmountMeansIncome() {
    for line in ["кэшбэк +250", "кэшбэк +250 вчера", "проценты по вкладу +1 250,50"] {
        assert_kind(line, TransactionKind::Income);
    }
    let cashback = parse("кэшбэк +250");
    assert_eq!(cashback.amount, Some(dec("250")));
    assert_eq!(cashback.note, "кэшбэк");
    for line in
        ["кофе 250 + 80", "кофе 250+80", "кофе + булка 250", "кофе +булка 250", "ужин 1500 кофе +300", "кофе 250"]
    {
        assert_kind(line, TransactionKind::Expense);
    }
    assert_kind("возврат +500", TransactionKind::Refund);
    assert_kind("цель мак +5000", TransactionKind::Expense);
    assert_kind("кредит Ипотека +30000", TransactionKind::Expense);
}

#[test]
fn aKindWordInsideAKnownNameIsTheName() {
    let (salary_card, income_cafe, second_salary, refund_trip) = (id("23"), id("14"), id("43"), id("33"));
    let parser = parser_with(ParserVocabulary {
        places: vec![entry(income_cafe, "Кафе Доход", &[])],
        payment_methods: vec![entry(salary_card, "Salary card", &[])],
        events: vec![entry(refund_trip, "Refund trip", &[])],
        goals: vec![entry(second_salary, "Вторая зарплата", &[])],
        ..ParserVocabulary::default()
    });
    let parse = |line: &str| parser.parse(line, today(), None);
    let card = parse("обед 500 salary card");
    assert_eq!(card.kind, TransactionKind::Expense);
    assert_eq!(card.payment_method_id, Some(salary_card));
    assert_eq!(card.note, "обед");
    let cafe = parse("кофе 300 кафе доход");
    assert_eq!(cafe.kind, TransactionKind::Expense);
    assert_eq!(cafe.place_id, Some(income_cafe));
    assert_eq!(cafe.note, "кофе");
    let trip = parse("отель 9000 refund trip");
    assert_eq!(trip.kind, TransactionKind::Expense);
    assert_eq!(trip.event_id, Some(refund_trip));
    let goal = parse("цель вторая зарплата 5000");
    assert_eq!(goal.kind, TransactionKind::Expense);
    assert_eq!(goal.goal_id, Some(second_salary));
    assert_eq!(parse("salary 100000").kind, TransactionKind::Income);
    let paid = parse("зарплата 100000 salary card");
    assert_eq!(paid.kind, TransactionKind::Income);
    assert_eq!(paid.payment_method_id, Some(salary_card));
    assert!(paid.note.is_empty());
}

#[test]
fn declinedForWhomIsUnderstood() {
    use ForWhom::*;
    for (line, expected) in [
        ("обед 800 для семьи", Family),
        ("подарок 3000 для мамы", Family),
        ("подарок 3000 для папы", Family),
        ("подарок 5000 для жены", Partner),
        ("подарок 5000 для мужа", Partner),
        ("подарок 2000 для девушки", Partner),
        ("обед 700 для друга", Friends),
        ("подарок 2000 для партнёра", Partner),
        ("цветы 2000 для парня", Partner),
        ("обед 3000 для родителей", Family),
        ("игрушки 3000 для детей", Family),
        ("книга 500 для себя", Me),
        ("обед 800 для друзей", Friends),
        ("подарок 5000 жене", Partner),
        ("book 1000 for family", Family),
        ("coffee 250 for me", Me),
        ("gift 3000 for my wife", Partner),
        ("toys 3000 for the kids", Family),
        ("подарок 3000 для моей мамы", Family),
        ("обед 800 для нашей семьи", Family),
    ] {
        let result = parse(line);
        assert_eq!(result.for_whom, Some(expected), "«{line}»");
        assert_eq!(result.unknown_person_name, None, "«{line}»");
        assert_eq!(result.person_id, None, "«{line}»");
        assert!(result.amount.is_some(), "«{line}»");
    }
}

#[test]
fn aNominativeIsNotForWhom() {
    for line in [
        "муж заправил машину 3000",
        "жена купила продукты 2500",
        "друг вернул 500 за кино",
        "семья обедала 3000",
        "друзья скинулись 1000",
        "родители прислали 5000",
        "девушка выбрала торт 2000",
        "позвал друзей 3000",
        "нашёл себя 100",
    ] {
        let result = parse(line);
        assert_eq!(result.for_whom, None, "«{line}»");
        assert!(result.amount.is_some(), "«{line}»");
        assert_eq!(text::split_on(&result.note, ' ').len(), text::split_on(line, ' ').len() - 1, "«{line}»");
    }
    assert_eq!(parse("подарок 5000 жене").for_whom, Some(ForWhom::Partner));
    assert_eq!(parse("обед 3000 семье").for_whom, Some(ForWhom::Family));
    assert_eq!(parse("книга 500 себе").for_whom, Some(ForWhom::Me));
    assert_eq!(parse("обед 800 для друзей").for_whom, Some(ForWhom::Friends));
    assert_eq!(parse("книга 500 для себя").for_whom, Some(ForWhom::Me));
}

#[test]
fn aKnownPersonStillWins() {
    let result = parse("цветы 2000 для Ани");
    assert_eq!(result.person_id, Some(anya()));
    assert_eq!(result.for_whom, Some(ForWhom::Other));
    assert_eq!(result.unknown_person_name, None);
}

#[test]
fn aPossessiveBehindTheMarkerIsNotAName() {
    let her = parse("цветы 2000 для моей Ани");
    assert_eq!(her.person_id, Some(anya()));
    assert_eq!(her.unknown_person_name, None);
    assert_eq!(her.note, "цветы");
    let ritz = parse("dinner 3000 at the Ritz");
    assert_eq!(ritz.unknown_place_name.as_deref(), Some("Ritz"));
    assert_eq!(ritz.note, "dinner");
    let canteen = parse("обед 500 в нашей столовой");
    assert_eq!(canteen.unknown_place_name.as_deref(), Some("столовой"));
    assert_eq!(canteen.note, "обед");
    let dangling = parse("gift 3000 for my");
    assert_eq!(dangling.unknown_person_name, None);
    assert_eq!(dangling.for_whom, None);
    assert_eq!(dangling.note, "gift for my");
    let party = parse("cake 3000 for her birthday");
    assert_eq!(party.event_id, Some(birthday()));
    assert_eq!(party.unknown_person_name, None);
    assert_eq!(party.for_whom, None);
}

#[test]
fn aNameThatStartsWithAnArticleIsReadWhole() {
    let ritz = Uuid::parse("00000000-0000-0000-0000-000000000099").expect("an id");
    let mut words = vocabulary();
    words.places.push(entry(ritz, "The Ritz", &[]));
    let result = parser_with(words).parse("dinner 3000 at the Ritz", today(), None);
    assert_eq!(result.place_id, Some(ritz));
    assert_eq!(result.unknown_place_name, None);
    assert_eq!(result.note, "dinner");
}

#[test]
fn anUnknownNameIsStillKept() {
    assert_eq!(parse("обед 700 для Пети").unknown_person_name.as_deref(), Some("Пети"));
    assert_eq!(parse("gift 700 for Peter").unknown_person_name.as_deref(), Some("Peter"));
}

#[test]
fn aNameLikeAForWhomWordStaysAName() {
    let result = parse("цветы 2000 для Жени");
    assert_eq!(result.unknown_person_name.as_deref(), Some("Жени"));
    assert_eq!(result.for_whom, Some(ForWhom::Other));
    assert_eq!(result.note, "цветы");
}

/// «1 2 3 … n»: one run of numbers as long as the line.
fn load_numbers(count: usize) -> String {
    (1..=count).map(|n| n.to_string()).collect::<Vec<_>>().join(" ")
}

/// «кофе кофе … кофе 250»: the amount at the very end.
fn load_words(count: usize) -> String {
    "кофе ".repeat(count) + "250"
}

#[test]
fn aLongLineIsParsed() {
    let started = std::time::Instant::now();
    let numbers = parse(&load_numbers(400));
    assert_eq!(numbers.amount, Some(dec("1")));
    let words = parse(&load_words(2_000));
    assert_eq!(words.amount, Some(dec("250")));
    assert_eq!(text::count(&words.note), 2_000 * 5 - 1);
    assert!(started.elapsed().as_secs() < 60, "a minute at most, as the Swift side allows");
}

#[test]
fn aVeryLongWordIsHarmless() {
    let result = parse(&format!("кофе 250 {}", "я".repeat(50_000)));
    assert_eq!(result.amount, Some(dec("250")));
    assert_eq!(text::count(&result.note), 50_005);
}

#[test]
fn aLeadingDateKeepsTheAmount() {
    let result = parse("12.09 кофе 250");
    assert_eq!(result.date, Some(DateOnly::new(2026, 9, 12)));
    assert_eq!(result.amount, Some(dec("250")));
    assert_eq!(result.note, "кофе");
}

#[test]
fn aNumberInsideTheNoteFollowsTheFirstNumberRule() {
    let result = parse("айфон 15 про 90000");
    assert_eq!(result.amount, Some(dec("15")));
    assert_eq!(result.note, "айфон про 90000");
}

#[test]
fn aDayOrAQuantityLeavesTheAmountToAnotherNumber() {
    for (line, amount, note) in [
        ("подарок к 8 марта 3000", "3000", "подарок к 8 марта"),
        ("23 февраля подарок 2000", "2000", "23 февраля подарок"),
        ("яблоки 2 шт 250", "250", "яблоки 2 шт"),
        ("говядина 1,5 кг 1200", "1200", "говядина 1,5 кг"),
        ("отель 3 ночи 15000", "15000", "отель 3 ночи"),
        ("кофе 250 2 шт.", "250", "кофе 2 шт."),
        ("gift march 8 3000", "3000", "gift march 8"),
        ("apples 3 lbs 450", "450", "apples 3 lbs"),
        ("coffee 2 pcs 500", "500", "coffee 2 pcs"),
    ] {
        let result = parse(line);
        assert_eq!(result.amount, Some(dec(amount)), "«{line}»");
        assert_eq!(result.note, note, "«{line}»");
    }
    assert_eq!(parse("яблоки 2 кг").amount, Some(dec("2")));
    assert_eq!(parse("цветы к 8 марта").amount, Some(dec("8")));
}

#[test]
fn aNumberAfterTheFractionIsNotGluedToIt() {
    let milk = parse("молоко 1,5 120");
    assert_eq!(milk.amount, Some(dec("1.5")));
    assert_eq!(milk.note, "молоко 120");
    let taxi = parse("такси 12,5 400");
    assert_eq!(taxi.amount, Some(dec("12.5")));
    assert_eq!(taxi.note, "такси 400");
}

#[test]
fn thousandsGroupedByCommasAreRead() {
    let flat = parse("ремонт 1,250,000");
    assert_eq!(flat.amount, Some(dec("1250000")));
    assert_eq!(flat.note, "ремонт");
    assert_eq!(flat.amount_to_preview(), None);
    let broken = parse("кофе 1,2.3");
    assert_eq!(broken.amount, None);
    assert_eq!(broken.amount_problem, Some(AmountProblem::Malformed));
    let lone = parse("кофе 1,250р");
    assert_eq!(lone.amount, Some(dec("1250")));
    assert_eq!(lone.amount_to_preview(), None);
    assert_eq!(parse("кофе 250").amount_to_preview(), None);
    assert_eq!(parse("кофе 1.5").amount_to_preview(), None);
    assert_eq!(parse("кофе 1,5").amount_to_preview().as_deref(), Some("1,5"));
    assert_eq!(parse("кофе 1 250,500").amount_to_preview().as_deref(), Some("1 250,500"));
    assert_eq!(parse("такси (1000+600)/2").amount_to_preview().as_deref(), Some("(1000+600)/2"));
}

#[test]
fn aGluedCurrencyIsRead() {
    for (line, code) in [("кофе 250р", "RUB"), ("$250 hotel", "USD"), ("чай 50\u{00A5}", "CNY")] {
        let result = parse(line);
        assert_eq!(result.currency.map(|c| c.code), Some(code.to_string()), "{line}");
        assert!(result.amount.is_some(), "{line}");
    }
    assert_eq!(parse("кофе 2k").currency, None);
    assert_eq!(parse("кофе 2\u{043A}").amount, Some(dec("2000")));
}

fn currency_of(line: &str) -> Option<String> {
    parse(line).currency.map(|c| c.code)
}

#[test]
fn aCurrencyCodeThatIsAWordStaysAWord() {
    for (line, note) in [
        ("coffee 250 try new latte", "coffee try new latte"),
        ("hair gel 300", "hair gel"),
        ("видеокарта amd 25000", "видеокарта amd"),
        ("видеокарта AMD 25000", "видеокарта AMD"),
        ("try 250 кофе", "try кофе"),
    ] {
        let result = parse(line);
        assert_eq!(result.currency, None, "«{line}»");
        assert!(result.amount.is_some(), "«{line}»");
        assert_eq!(result.note, note, "«{line}»");
    }
    for (line, code) in [
        ("ужин 250 TRY", "TRY"),
        ("вино 25 GEL.", "GEL"),
        ("хачапури 900amd", "AMD"),
        ("обед 300gel", "GEL"),
        ("кофе 250 rub", "RUB"),
        ("lunch 12.5 usd", "USD"),
        ("usd 30 lunch", "USD"),
    ] {
        assert_eq!(currency_of(line).as_deref(), Some(code), "«{line}»");
    }
}

#[test]
fn aCurrencyNameThatIsAWordStaysAWord() {
    for (line, note) in [
        ("кино драма 500", "кино драма"),
        ("драма 500", "драма"),
        ("сборник драм 400", "сборник драм"),
        ("лира 3000", "лира"),
        ("звуки лиры 300", "звуки лиры"),
        ("massage rub 300", "massage rub"),
        ("rub off 300", "rub off"),
        ("a dram of whisky 12", "a dram of whisky"),
        ("buck knife 300", "buck knife"),
        ("рубин 500", "рубин"),
        ("лирика 200", "лирика"),
        ("драматург 300", "драматург"),
        ("rubber 50", "rubber"),
    ] {
        let result = parse(line);
        assert_eq!(result.currency, None, "«{line}»");
        assert!(result.amount.is_some(), "«{line}»");
        assert_eq!(result.note, note, "«{line}»");
    }
    for (line, code) in [
        ("билет 900 драм", "AMD"),
        ("билет 2 драма", "AMD"),
        ("билет 900драм", "AMD"),
        ("кофе 80 лир", "TRY"),
        ("кофе 2 лиры", "TRY"),
        ("кофе 250 rub", "RUB"),
        ("кофе 250rub", "RUB"),
        ("кофе 250 RUB", "RUB"),
        ("RUB 250 кофе", "RUB"),
        ("drinks 5 drams", "AMD"),
        ("drinks 5 dram", "AMD"),
        ("lunch 5 buck", "USD"),
        ("lunch 5 bucks", "USD"),
        ("хачапури 900 драмов", "AMD"),
    ] {
        assert_eq!(currency_of(line).as_deref(), Some(code), "«{line}»");
    }
}

#[test]
fn aSignBeforeACurrencySymbolKeepsTheAmount() {
    for line in ["+$500 бонус", "+500$ бонус", "+ $500 бонус"] {
        let result = parse(line);
        assert_eq!(result.kind, TransactionKind::Income, "«{line}»");
        assert_eq!(result.currency.map(|c| c.code).as_deref(), Some("USD"), "«{line}»");
        assert_eq!(result.amount, Some(dec("500")), "«{line}»");
        assert_eq!(result.note, "бонус", "«{line}»");
    }
    let grouped = parse("+\u{20AC}1 200 премия");
    assert_eq!(grouped.kind, TransactionKind::Income);
    assert_eq!(grouped.currency.map(|c| c.code).as_deref(), Some("EUR"));
    assert_eq!(grouped.amount, Some(dec("1200")));
    assert_eq!(grouped.note, "премия");
}

#[test]
fn hardSpacesStayInsideTheNumber() {
    for space in ["\u{00A0}", "\u{202F}", "\u{2009}"] {
        let result = parse(&format!("кофе 1{space}250,50"));
        assert_eq!(result.amount, Some(dec("1250.5")), "{space:?}");
        assert_eq!(result.note, "кофе");
    }
}

#[test]
fn pastedInvisibleCharactersAreHarmless() {
    let yesterday = parse("кофе 250 вчера\u{00A0}");
    assert_eq!(yesterday.date, Some(DateOnly::new(2026, 9, 17)));
    assert_eq!(yesterday.note, "кофе");
    let glued = parse("кофе\u{00A0}250\u{202F}руб");
    assert_eq!(glued.amount, Some(dec("250")));
    assert_eq!(glued.currency.map(|c| c.code).as_deref(), Some("RUB"));
    assert_eq!(glued.note, "кофе");
    let place = parse("хлеб 80 в\u{00A0}Пятёрочке");
    assert_eq!(place.place_id, Some(pyaterochka()));
    assert_eq!(place.note, "хлеб");
    for line in ["кофе 1\u{200B}250", "кофе 1250\u{200B}", "\u{FEFF}кофе 1250", "кофе 1\u{2060}250"] {
        let result = parse(line);
        assert_eq!(result.amount, Some(dec("1250")), "{line:?}");
        assert_eq!(result.note, "кофе", "{line:?}");
    }
    let hyphen = parse("хлеб 80 Пятё\u{00AD}рочка");
    assert_eq!(hyphen.place_id, Some(pyaterochka()));
    assert_eq!(hyphen.note, "хлеб");
}

#[test]
fn blankLinesAreHarmless() {
    for line in ["", " ", "\t\n", "\u{00A0}\u{00A0}", "..."] {
        let result = parse(line);
        assert_eq!(result.amount, None, "{line:?}");
        assert!(!result.is_saveable(), "{line:?}");
        assert!(result.note.is_empty(), "{line:?}");
    }
}

#[test]
fn aMixedLineIsUnderstood() {
    let result = parse("lunch 1 250,50 вчера at Starbucks для семьи наличные");
    assert_eq!(result.amount, Some(dec("1250.5")));
    assert_eq!(result.date, Some(DateOnly::new(2026, 9, 17)));
    assert_eq!(result.place_id, Some(starbucks()));
    assert_eq!(result.for_whom, Some(ForWhom::Family));
    assert_eq!(result.payment_method_id, Some(cash()));
    assert_eq!(result.note, "lunch");
}

#[test]
fn aBrokenFormulaSaysWhy() {
    for (line, problem) in [
        ("кофе 3000\u{00F7}0", Some(AmountProblem::DivisionByZero)),
        ("кофе 10/(5-5)", Some(AmountProblem::DivisionByZero)),
        ("кофе 999999999999999999", Some(AmountProblem::TooLarge)),
        ("кофе 100-250", Some(AmountProblem::Negative)),
        ("кофе 12++", Some(AmountProblem::Malformed)),
        ("такси (1000+600", Some(AmountProblem::Malformed)),
        ("кофе", None),
        ("кофе 250", None),
    ] {
        assert_eq!(parse(line).amount_problem, problem, "«{line}»");
    }
}

#[test]
fn aPieceOfABrokenFormulaIsNotAnAmount() {
    for (line, problem) in [
        ("кофе 10 / 0", AmountProblem::DivisionByZero),
        ("кофе 3000 \u{00F7} 0", AmountProblem::DivisionByZero),
        ("кофе 100 - 250", AmountProblem::Negative),
        ("кофе 1 000 000 000 000 000", AmountProblem::TooLarge),
    ] {
        let result = parse(line);
        assert_eq!(result.amount, None, "«{line}»");
        assert_eq!(result.amount_problem, Some(problem), "«{line}»");
    }
    let transfer = parse("перевод 40817810099910004312 5000");
    assert_eq!(transfer.amount, Some(dec("5000")));
    assert_eq!(transfer.amount_problem, None);
    let course = parse("курс 10-15 сентября 5000");
    assert_eq!(course.amount, Some(dec("5000")));
    assert_eq!(course.note, "курс 10-15 сентября");
}

#[test]
fn brokenFormulasNeverBecomeAnAmount() {
    for line in ["кофе 10/(5-5)", "такси (1000+600", "кофе 3000\u{00F7}0", "кофе 12++"] {
        let result = parse(line);
        assert_eq!(result.amount, None, "«{line}»");
        assert!(!result.is_saveable(), "«{line}»");
    }
}
