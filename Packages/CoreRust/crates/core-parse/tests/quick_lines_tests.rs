//! The quick lines around the entry field: places and their usual amount, templates with a
//! blank, habits of the moment, several operations in a line, «ой, 350» and a tip in the line.
#![allow(non_snake_case)]

mod common;

use common::{dec, parse, parser, tinkoff, today};
use core_kit::model::Template;
use core_kit::model::parsed_input::Entry;
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Money, Uuid};
use core_parse::quick_entry::*;

fn e4(text: &str) -> AmountE4 {
    AmountE4::from_decimal(dec(text)).unwrap()
}

fn template(text: &str) -> Template {
    Template { text: text.into(), ..Template::default() }
}

// MARK: - Places and the usual amount

fn start() -> Instant {
    Instant::from_seconds(1_760_000_000)
}

fn purchase_in(place: Uuid, amount: &str, days_ago: i64, currency: CurrencyCode) -> PlacePurchase {
    PlacePurchase {
        place_id: place,
        money: Money::new(e4(amount), currency),
        occurred_at: start().adding_seconds(-days_ago * 86_400),
    }
}

fn purchase(place: Uuid, amount: &str, days_ago: i64) -> PlacePurchase {
    purchase_in(place, amount, days_ago, CurrencyCode::rub())
}

fn place(id: Uuid, name: &str, aliases: &[&str]) -> Entry {
    Entry { id, name: name.into(), aliases: aliases.iter().map(|a| a.to_string()).collect() }
}

#[test]
fn theUsualAmountIsTheMedianOfTheLastFive() {
    let shop = Uuid::new_v4();
    let history = [
        purchase(shop, "9000", 60), // too old to count
        purchase(shop, "1000", 5),
        purchase(shop, "1500", 4),
        purchase(shop, "900", 3),
        purchase(shop, "1200", 2),
        purchase(shop, "5000", 1),
    ];
    // 1000, 1500, 900, 1200, 5000 → sorted 900, 1000, 1200, 1500, 5000.
    assert_eq!(PlaceSuggestions::usual_amount(shop, &history).map(|m| m.amount), Some(e4("1200")));
}

#[test]
fn anEvenCountTakesTheMeanOfTheMiddleTwo() {
    let shop = Uuid::new_v4();
    let history =
        [purchase(shop, "100", 3), purchase(shop, "300", 2), purchase(shop, "200", 1), purchase(shop, "1000", 0)];
    assert_eq!(PlaceSuggestions::usual_amount(shop, &history).map(|m| m.amount), Some(e4("250")));
}

#[test]
fn theMeanRoundsHalfAwayFromZeroToAUnit() {
    let shop = Uuid::new_v4();
    let history = [purchase(shop, "0.0001", 1), purchase(shop, "0.0002", 0)];
    assert_eq!(PlaceSuggestions::usual_amount(shop, &history).map(|m| m.amount), Some(AmountE4::new(2)));
}

#[test]
fn onePurchaseIsItsOwnUsual() {
    let shop = Uuid::new_v4();
    assert_eq!(PlaceSuggestions::usual_amount(shop, &[purchase(shop, "777", 0)]).map(|m| m.amount), Some(e4("777")));
}

#[test]
fn aPlaceWithoutPurchasesHasNoUsualAmount() {
    assert_eq!(PlaceSuggestions::usual_amount(Uuid::new_v4(), &[purchase(Uuid::new_v4(), "5", 0)]), None);
}

#[test]
fn theUsualAmountIsInTheCurrencyOfTheLatestPurchase() {
    let shop = Uuid::new_v4();
    let history = [
        purchase(shop, "1000", 3),
        purchase_in(shop, "20", 2, CurrencyCode::usd()),
        purchase_in(shop, "30", 1, CurrencyCode::usd()),
    ];
    let usual = PlaceSuggestions::usual_amount(shop, &history).unwrap();
    assert_eq!(usual.currency, CurrencyCode::usd());
    assert_eq!(usual.amount, e4("25"));
}

#[test]
fn aPrefixFindsThePlaceInEitherAlphabetAndLetterE() {
    let (shop, other) = (Uuid::new_v4(), Uuid::new_v4());
    let places = [place(shop, "Пятёрочка", &["pyaterochka"]), place(other, "Азбука вкуса", &[])];
    let ids = |prefix: &str| {
        PlaceSuggestions::suggest(prefix, &places, &[], 5).into_iter().map(|s| s.place_id).collect::<Vec<_>>()
    };
    assert_eq!(ids("пят"), vec![shop]);
    assert_eq!(ids("ПЯТЕ"), vec![shop]);
    assert_eq!(ids("pya"), vec![shop]);
    assert_eq!(ids("вкус"), vec![other]);
    assert!(ids("").is_empty());
    assert!(ids("zzz").is_empty());
}

#[test]
fn theSuggestionCarriesTheUsualAmountAndTheCount() {
    let shop = Uuid::new_v4();
    let places = [place(shop, "Пятёрочка", &[])];
    let history = [purchase(shop, "1000", 2), purchase(shop, "1400", 1)];
    let found = PlaceSuggestions::suggest("пят", &places, &history, 5).into_iter().next().unwrap();
    assert_eq!(found.usual, Some(Money::new(e4("1200"), CurrencyCode::rub())));
    assert_eq!(found.purchases, 2);
}

#[test]
fn aNameStartRanksAboveAWordAndMoreVisitsAboveFewer() {
    let (first, second, third) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let places = [place(first, "Кофе у дома", &[]), place(second, "Вкусный кофе", &[]), place(third, "Кофемания", &[])];
    let history = [purchase(first, "1", 1), purchase(third, "1", 2), purchase(third, "1", 3)];
    let order: Vec<Uuid> =
        PlaceSuggestions::suggest("коф", &places, &history, 5).into_iter().map(|s| s.place_id).collect();
    assert_eq!(order, vec![third, first, second]);
}

#[test]
fn theLimitIsRespected() {
    let places: Vec<Entry> = (0..10).map(|i| place(Uuid::new_v4(), &format!("Кафе {i}"), &[])).collect();
    assert_eq!(PlaceSuggestions::suggest("каф", &places, &[], 3).len(), 3);
}

// MARK: - Template with a blank

#[test]
fn theBlankIsFoundAndTheDashDropped() {
    assert_eq!(TemplateBlank::parts("Такси до работы — ? ₽"), Some(("Такси до работы".into(), "₽".into())));
}

#[test]
fn theLineIsFilledWithTheAmount() {
    assert_eq!(TemplateBlank::filled("Такси до работы — ? ₽", "350").as_deref(), Some("Такси до работы 350 ₽"));
    assert_eq!(TemplateBlank::filled("Taxi to work - ?", "12 usd").as_deref(), Some("Taxi to work 12 usd"));
    assert_eq!(TemplateBlank::filled("Кофе ?", "250").as_deref(), Some("Кофе 250"));
}

#[test]
fn aCurrencyGluedToTheBlankStaysGlued() {
    assert_eq!(TemplateBlank::filled("Такси ?₽", "350").as_deref(), Some("Такси 350 ₽"));
}

#[test]
fn aTemplateWithoutABlankIsNotOne() {
    assert_eq!(TemplateBlank::parts("Кофе 250"), None);
    assert_eq!(TemplateBlank::filled("Кофе 250", "300"), None);
    assert!(!TemplateBlank::is_blank("Что дальше?"));
    assert!(!TemplateBlank::is_blank("кофе"));
}

#[test]
fn anEmptyAmountFillsNothing() {
    assert_eq!(TemplateBlank::filled("Кофе ?", "  "), None);
}

#[test]
fn theChipPutsTheTextBeforeTheBlankInTheField() {
    assert_eq!(TemplateBlank::prefix("Такси до работы — ? ₽").as_deref(), Some("Такси до работы "));
    assert_eq!(TemplateBlank::prefix("? ₽").as_deref(), Some(""));
    assert_eq!(TemplateBlank::prefix("Кофе"), None);
}

#[test]
fn theTemplateOfTheModelIsRecognised() {
    assert!(TemplateBlank::is_blank_template(&template("Такси — ?")));
    assert!(!TemplateBlank::is_blank_template(&Template { amount_e4: Some(e4("300")), ..template("Такси") }));
}

#[test]
fn theFilledLineIsReadByTheEntryLine() {
    let line = TemplateBlank::filled("Такси до работы — ? ₽", "350").unwrap_or_default();
    let parsed = parse(&line);
    assert_eq!(parsed.amount, Some(dec("350")));
    assert_eq!(parsed.note, "Такси до работы");
}

// MARK: - Habits of the moment

fn calendar() -> CalendarContext {
    CalendarContext::utc()
}

/// Friday, 2026-10-16, 08:30 UTC.
fn now() -> Instant {
    calendar().moment(DateOnly::new(2026, 10, 16), 8, 30)
}

fn event(label: &str, day: i64, hour: i64) -> HabitEvent {
    HabitEvent::new(label, calendar().moment(DateOnly::new(2026, 10, day), hour, 5))
}

fn texts(templates: &[Template]) -> Vec<&str> {
    templates.iter().map(|t| t.text.as_str()).collect()
}

#[test]
fn theLabelStopsAtTheAmountTheBlankOrADash() {
    assert_eq!(HabitOrdering::label("Кофе 250"), "кофе");
    assert_eq!(HabitOrdering::label("Такси до работы — ? ₽"), "такси до работы");
    assert_eq!(HabitOrdering::label("ЁЛКА"), "елка");
    assert_eq!(HabitOrdering::label("250"), "");
}

#[test]
fn dayPartsCoverTheClock() {
    for (hour, part) in [
        (4, DayPart::Night),
        (5, DayPart::Morning),
        (10, DayPart::Morning),
        (11, DayPart::Day),
        (16, DayPart::Day),
        (17, DayPart::Evening),
        (22, DayPart::Evening),
        (23, DayPart::Night),
        (0, DayPart::Night),
    ] {
        assert_eq!(DayPart::from_hour(hour), part, "{hour}");
    }
}

fn coffee_and_cafe_history() -> Vec<HabitEvent> {
    // Every day at 08:05 a coffee; Fridays at 20:05 a cafe.
    let mut history: Vec<HabitEvent> = (1..=14).map(|d| event("Кофе 250", d, 8)).collect();
    history.extend([event("Кафе 1800", 2, 20), event("Кафе 2100", 9, 20)]);
    history
}

#[test]
fn theMorningHabitComesFirstInTheMorning() {
    let ordered =
        HabitOrdering::ordered(&[template("Кафе"), template("Кофе")], &coffee_and_cafe_history(), now(), &calendar());
    assert_eq!(texts(&ordered), vec!["Кофе", "Кафе"]);
}

#[test]
fn theFridayEveningHabitComesFirstOnAFridayEvening() {
    let evening = calendar().moment(DateOnly::new(2026, 10, 16), 20, 10);
    let ordered =
        HabitOrdering::ordered(&[template("Кофе"), template("Кафе")], &coffee_and_cafe_history(), evening, &calendar());
    assert_eq!(texts(&ordered), vec!["Кафе", "Кофе"]);
}

#[test]
fn pinnedChipsStayFirst() {
    let pinned = Template { pinned: true, ..template("Метро") };
    let history: Vec<HabitEvent> = (1..=10).map(|d| event("Кофе", d, 8)).collect();
    let ordered = HabitOrdering::ordered(&[template("Кофе"), pinned], &history, now(), &calendar());
    assert_eq!(texts(&ordered), vec!["Метро", "Кофе"]);
}

#[test]
fn withoutHistoryTheOrderIsByUseThenByText() {
    let often = Template { use_count: 5, ..template("Б") };
    let rare = Template { use_count: 1, ..template("А") };
    let also_rare = Template { use_count: 1, ..template("В") };
    let ordered = HabitOrdering::ordered(&[also_rare, rare, often], &[], now(), &calendar());
    assert_eq!(texts(&ordered), vec!["Б", "А", "В"]);
}

#[test]
fn archivedChipsAreNotShown() {
    let gone = Template { archived: true, ..template("Старый") };
    assert!(HabitOrdering::ordered(&[gone], &[], now(), &calendar()).is_empty());
}

#[test]
fn aHabitOlderThanSixMonthsIsForgotten() {
    let coffee = template("Кофе");
    let old = HabitEvent::new("Кофе", now().adding_seconds(-200 * 86_400));
    assert_eq!(
        HabitOrdering::scores(std::slice::from_ref(&coffee), &[old], now(), &calendar()).get(&coffee.id),
        Some(&0)
    );
}

#[test]
fn theMemoryEndsAtAWholeDay() {
    let coffee = template("Кофе");
    let today = calendar().day_of(now());
    let edge =
        HabitEvent::new("Кофе", calendar().moment(calendar().adding_days(-HabitOrdering::MEMORY_DAYS, today), 8, 0));
    let before = HabitEvent::new(
        "Кофе",
        calendar().moment(calendar().adding_days(-HabitOrdering::MEMORY_DAYS - 1, today), 8, 0),
    );
    let score = |event: HabitEvent| {
        HabitOrdering::scores(std::slice::from_ref(&coffee), &[event], now(), &calendar())
            .get(&coffee.id)
            .copied()
            .unwrap_or(0)
    };
    assert!(score(edge) > 0);
    assert_eq!(score(before), 0);
}

#[test]
fn theFutureIsNotAHabit() {
    let coffee = template("Кофе");
    let future = HabitEvent::new("Кофе", now().adding_seconds(3_600));
    assert_eq!(
        HabitOrdering::scores(std::slice::from_ref(&coffee), &[future], now(), &calendar()).get(&coffee.id),
        Some(&0)
    );
}

// MARK: - Several operations in one line

#[test]
fn theLineSplitsAtSemicolons() {
    assert_eq!(MultiEntryLine::split("кофе 250; метро 62; обед 450"), vec!["кофе 250", "метро 62", "обед 450"]);
    assert_eq!(MultiEntryLine::split("кофе 250;"), vec!["кофе 250"]);
    assert_eq!(MultiEntryLine::split(";; кофе 250 ;;  ; метро 62"), vec!["кофе 250", "метро 62"]);
    assert_eq!(MultiEntryLine::split("кофе 250"), vec!["кофе 250"]);
    assert!(MultiEntryLine::split(" ; ").is_empty());
}

#[test]
fn theFullWidthSemicolonSplitsToo() {
    assert_eq!(MultiEntryLine::split("кофе 250；метро 62").len(), 2);
    assert!(MultiEntryLine::contains_separator("а；б"));
    assert!(!MultiEntryLine::contains_separator("кофе 250"));
}

fn multi(line: &str) -> MultiEntryReading {
    MultiEntryLine::read(line, &parser(), today(), None)
}

#[test]
fn everyPartIsReadOnItsOwn() {
    let reading = multi("вчера кофе 250; метро 62; обед 450");
    assert!(reading.is_batch());
    assert_eq!(reading.parts.len(), 3);
    assert_eq!(
        reading.parts.iter().map(|p| p.parsed.amount).collect::<Vec<_>>(),
        vec![Some(dec("250")), Some(dec("62")), Some(dec("450"))]
    );
    // The day written in the first part belongs to the first part alone.
    assert_eq!(reading.parts[0].parsed.date, Some(DateOnly::new(2026, 9, 17)));
    assert_eq!(reading.parts[1].parsed.date, None);
    assert_eq!(reading.parts[2].parsed.date, None);
    assert!(reading.is_saveable());
}

#[test]
fn theCardOfOnePartDoesNotReachTheNext() {
    let reading = multi("тинькофф кофе 250; метро 62");
    assert_eq!(reading.parts[0].parsed.payment_method_id, Some(tinkoff()));
    assert_eq!(reading.parts[1].parsed.payment_method_id, None);
}

#[test]
fn aPartWithoutAnAmountMakesTheBatchUnsaveable() {
    let reading = multi("кофе 250; метро; обед 450");
    assert!(!reading.is_saveable());
    assert_eq!(reading.first_problem(), Some(1));
}

#[test]
fn oneOperationIsNoBatch() {
    let reading = multi("кофе 250");
    assert!(!reading.is_batch());
    assert!(reading.is_saveable());
}

#[test]
fn aTooLongLineIsNotWritten() {
    let line = (1..=MultiEntryLine::MAX_PARTS + 1).map(|i| format!("кофе {i}")).collect::<Vec<_>>().join("; ");
    let reading = multi(&line);
    assert!(reading.truncated);
    assert_eq!(reading.parts.len(), MultiEntryLine::MAX_PARTS);
    assert!(!reading.is_saveable());
}

#[test]
fn anEmptyLineIsNothing() {
    let reading = multi(" ; ");
    assert!(reading.parts.is_empty());
    assert!(!reading.is_saveable());
}

// MARK: - Oops, 350

fn correction(text: &str) -> Option<AmountCorrection> {
    CorrectionLine::read(text, &parser(), today())
}

#[test]
fn theWordOfRegretAndTheAmountAreACorrection() {
    let amount = |text: &str| correction(text).map(|c| c.amount);
    assert_eq!(amount("ой 350"), Some(dec("350")));
    assert_eq!(amount("ой, 350"), Some(dec("350")));
    assert_eq!(amount("Ой! 350 р"), Some(dec("350")));
    assert_eq!(amount("исправь на 1 200"), Some(dec("1200")));
    assert_eq!(amount("исправь 1200"), Some(dec("1200")));
    assert_eq!(amount("oops 12.5 usd"), Some(dec("12.5")));
    assert_eq!(correction("oops 12.5 usd").and_then(|c| c.currency), Some(CurrencyCode::usd()));
    assert_eq!(amount("fix to 99"), Some(dec("99")));
}

#[test]
fn aFormulaIsKept() {
    let found = correction("ой (1000+600)/2").unwrap();
    assert_eq!(found.amount, dec("800"));
    assert_eq!(found.expression.as_deref(), Some("(1000+600)/2"));
}

#[test]
fn anythingMoreThanAnAmountIsANewOperation() {
    for text in ["ой кофе 350", "ой 350 вчера", "ой 350 в Пятёрочка", "ой +350"] {
        assert_eq!(correction(text), None, "{text}");
    }
}

#[test]
fn withoutTheWordOrTheAmountItIsNothing() {
    for text in ["кофе 350", "350", "ой", "", "ой 3000÷0"] {
        assert_eq!(correction(text), None, "{text}");
    }
}

// MARK: - A tip written in the line

fn tip(text: &str) -> Option<TipReading> {
    TipLine::read(text, &parser(), today())
}

#[test]
fn theTeaOfTheExampleIsATip() {
    let found = tip("кафе 2000 чай 200").unwrap();
    assert_eq!(found.base_line, "кафе 2000");
    assert_eq!(found.amount, TipAmount::Fixed(dec("200")));
    assert_eq!(found.kind, TipKind::Tip);
    assert_eq!(found.phrase, "чай 200");
}

#[test]
fn theWordsOfTipsAndServiceAreRead() {
    assert_eq!(tip("ужин 3500 чаевые 350").map(|t| t.amount), Some(TipAmount::Fixed(dec("350"))));
    assert_eq!(tip("ужин 3500 на чай 300").map(|t| t.base_line).as_deref(), Some("ужин 3500"));
    assert_eq!(tip("ужин 3500 на чай 300").map(|t| t.phrase).as_deref(), Some("на чай 300"));
    assert_eq!(tip("dinner 80 tip 12").map(|t| t.amount), Some(TipAmount::Fixed(dec("12"))));
    assert_eq!(tip("ужин 3500 сервисный сбор 350").map(|t| t.kind), Some(TipKind::ServiceCharge));
    assert_eq!(tip("ужин 3500 service charge 350").map(|t| t.kind), Some(TipKind::ServiceCharge));
    assert_eq!(tip("ужин 3500 обслуживание 10%").map(|t| t.kind), Some(TipKind::ServiceCharge));
}

#[test]
fn aTipMayComeFirstOrBeAPercent() {
    assert_eq!(tip("чаевые 10% кафе 2000").map(|t| t.amount), Some(TipAmount::Percent(dec("10"))));
    assert_eq!(tip("чаевые 10% кафе 2000").map(|t| t.base_line).as_deref(), Some("кафе 2000"));
    assert_eq!(tip("кафе 2000 чаевые 10 %").map(|t| t.amount), Some(TipAmount::Percent(dec("10"))));
    assert_eq!(tip("кафе 2000 чаевые 10 процентов").map(|t| t.amount), Some(TipAmount::Percent(dec("10"))));
    assert_eq!(tip("кафе 2000 чаевые 200р").map(|t| t.amount), Some(TipAmount::Fixed(dec("200"))));
}

#[test]
fn theTipIsAPartOnTopOfTheBill() {
    let parts = tip("кафе 2000 чай 200").and_then(|t| t.parts(e4("2000")));
    assert_eq!(parts, Some((e4("2000"), e4("200"))));
}

#[test]
fn aPercentIsTakenOfTheBillAndRoundedToAKopek() {
    // 86.415 → 86.42
    assert_eq!(tip("кафе 1234.5 чаевые 7%").and_then(|t| t.parts(e4("1234.5"))).map(|p| p.1), Some(e4("86.42")));
    assert_eq!(tip("кафе 2000 чаевые 10%").and_then(|t| t.parts(e4("2000"))).map(|p| p.1), Some(e4("200")));
}

#[test]
fn withoutABillThereIsNoSplit() {
    for text in ["чай 200", "чаевые 200", "на чай 200"] {
        assert_eq!(tip(text), None, "{text}");
    }
}

#[test]
fn ordinaryLinesAreLeftAlone() {
    for text in ["кафе 2000", "чай 200 кофе", "кафе 2000 чай", "кафе 2000 чай 0"] {
        assert_eq!(tip(text), None, "{text}");
    }
}

#[test]
fn theWholeSubcategoryHasOneName() {
    assert_eq!(TipReading::SUBCATEGORY_NAME, "Чаевые");
}

#[test]
fn aZeroOrHugeTipMakesNoParts() {
    let zero = TipReading {
        base_line: "x".into(),
        amount: TipAmount::Fixed(dec("0")),
        kind: TipKind::Tip,
        phrase: String::new(),
    };
    assert_eq!(zero.parts(e4("100")), None);
    let no_base = TipReading {
        base_line: "x".into(),
        amount: TipAmount::Fixed(dec("5")),
        kind: TipKind::Tip,
        phrase: String::new(),
    };
    assert_eq!(no_base.parts(AmountE4::ZERO), None);
}
