//! A paste is read on ⌘V and a line with «;» on every keystroke, so neither may grow faster than
//! its length. Runs only with `OHMYMONEY_BENCH=1`, in release, as on the Swift side.
#![allow(non_snake_case)]

mod common;

use std::time::Duration;

use common::{bench, parser, today};
use core_kit::model::parsed_input::Entry;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Instant, Money, Uuid};
use core_parse::quick_entry::*;

fn paste_day() -> DateOnly {
    DateOnly::new(2026, 10, 13)
}

fn pushes(count: usize) -> String {
    let shops = ["PYATEROCHKA", "YANDEX GO", "MAGNIT 9876 RUS", "LENTA", "OZON"];
    (0..count)
        .map(|i| {
            format!(
                "MIR-3230 12:{:02} Покупка {}р {} Баланс: {}.11р",
                i % 60,
                100 + i,
                shops[i % shops.len()],
                50_000 - i
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[test]
fn aLongListOfPushes() {
    if !bench::is_on() {
        return;
    }
    let parser = BankTextParser::default();
    let (hundred, four_hundred) = (pushes(100), pushes(400));
    let short = bench::measure("paste, 100 pushes", || {
        let _ = parser.reading(&hundred, Some(paste_day()));
    });
    let long = bench::measure("paste, 400 pushes", || {
        let _ = parser.reading(&four_hundred, Some(paste_day()));
    });
    // A hundred pushes is far more than anyone copies at once; it must still feel instant.
    assert!(short.median < ms(100));
    assert!(long.median < ms(400));
    assert!(long.median < short.median * 8);
}

#[test]
fn aLongTextThatIsNotBankTextsIsGivenBackFast() {
    if !bench::is_on() {
        return;
    }
    let parser = BankTextParser::default();
    let prose = "Это просто длинное письмо про покупку 500 р и карту. ".repeat(2_000);
    let times = bench::measure("paste, 100 KB of prose", || {
        let _ = parser.reading(&prose, Some(paste_day()));
    });
    assert!(times.median < ms(250));
}

#[test]
fn aHistoryOfRows() {
    if !bench::is_on() {
        return;
    }
    let parser = BankTextParser::default();
    let rows =
        (0..300).map(|i| format!("SHOP {i} −{},50 ₽ {} октября", 100 + i, 1 + i % 28)).collect::<Vec<_>>().join("\n");
    let times = bench::measure("paste, 300 history rows", || {
        let _ = parser.reading(&rows, Some(paste_day()));
    });
    assert!(times.median < ms(300));
}

#[test]
fn theBatchLineIsReadOnEveryKeystroke() {
    if !bench::is_on() {
        return;
    }
    let line = (1..=30).map(|i| format!("кофе {i}")).collect::<Vec<_>>().join("; ");
    let entry_parser = parser();
    let times = bench::measure("batch line, 30 parts", || {
        let _ = MultiEntryLine::read(&line, &entry_parser, today(), None);
    });
    assert!(times.median < ms(50));
}

#[test]
fn theTipIsLookedForOnEveryKeystroke() {
    if !bench::is_on() {
        return;
    }
    let line = "кофе ".repeat(200) + "2000 чай 200";
    let entry_parser = parser();
    let times = bench::measure("tip line, 200 words", || {
        let _ = TipLine::read(&line, &entry_parser, today());
    });
    assert!(times.median < ms(100));
}

#[test]
fn placeSuggestionsOverAYearOfHistory() {
    if !bench::is_on() {
        return;
    }
    let places: Vec<Entry> =
        (0..300).map(|i| Entry { id: Uuid::new_v4(), name: format!("Магазин {i}"), aliases: Vec::new() }).collect();
    let history: Vec<PlacePurchase> = (0..20_000i64)
        .map(|i| PlacePurchase {
            place_id: places[(i as usize) % places.len()].id,
            money: Money::new(AmountE4::whole(100 + i % 900), CurrencyCode::rub()),
            occurred_at: Instant::from_seconds(1_700_000_000 + i * 600),
        })
        .collect();
    let times = bench::measure("place suggestions, 20 000 purchases", || {
        let _ = PlaceSuggestions::suggest("маг", &places, &history, 5);
    });
    assert!(times.median < ms(250));
}
