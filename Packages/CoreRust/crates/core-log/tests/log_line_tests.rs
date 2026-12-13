//! One event, one line: time, level, category, name, our own message, then `key=value`.
#![allow(non_snake_case)]

use core_kit::{Instant, Zone};
use core_log::*;

fn moment() -> Instant {
    Instant::from_millis(1_789_000_123_456)
}

const FRAMES: [&str; 2] = [
    "0   OhMyMoney.debug.dylib                   0x0000000104c2f1a8 $s5OhMyMoney9AppLaunchO5startyyAA14AppEnvironmentCYaF + 1234",
    "1   AppKit                              0x000000018a1b2c3d -[NSApplication run] + 480",
];

#[test]
fn aLineCarriesTheWholeEventInOrder() {
    let mut event =
        LogEvent::new(moment(), LogLevel::Error, LogCategory::Db, "migration.failed", "the migration did not finish");
    event.pairs = vec![
        LogPair::new("from", LogValue::Count(1)),
        LogPair::new("to", LogValue::Count(2)),
        LogPair::new("ms", LogValue::Milliseconds(412)),
    ];

    let line = LogLine::text(&event, &Zone::fixed(3 * 3600));

    assert_eq!(
        line,
        "2026-09-10T03:28:43.456+03:00 error db migration.failed \"the migration did not finish\" from=1 to=2 ms=412ms"
    );
    assert_eq!(line.split('\n').count(), 1, "one event is one line");
}

#[test]
fn onlyAStackMakesALineMultiLine() {
    let mut event = LogEvent::new(moment(), LogLevel::Error, LogCategory::App, "error.caught", "caught");
    event.failure = Some(FRAMES.join("\n"));

    let line = LogLine::text(&event, &Zone::utc());
    let lines: Vec<&str> = line.split('\n').collect();

    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1], format!("    {}", FRAMES[0]));
    assert_eq!(lines[2], format!("    {}", FRAMES[1]));
}

#[test]
fn aDescriptionOfAnErrorIsNotWrittenAsAStack() {
    let description = "SQLite error 19: UNIQUE constraint failed: transactions.id - while executing \
                       `INSERT INTO transactions (note) VALUES (?)` with arguments [\"Coffee with Alex\"]";
    let mut event = LogEvent::new(moment(), LogLevel::Error, LogCategory::Db, "error.caught", "caught");
    event.failure = Some([FRAMES[0], description, "Кофе с Сашей"].join("\n"));

    let line = LogLine::text(&event, &Zone::utc());

    assert!(!line.contains("Coffee"), "{line}");
    assert!(!line.contains("Кофе"), "{line}");
    let tail: Vec<&str> = line.split('\n').skip(1).collect();
    assert_eq!(tail, vec![format!("    {}", FRAMES[0]).as_str(), "    <not-a-frame>", "    <not-a-frame>"]);
}

/// What a stack of this process looks like passes the rule whole (the Swift test reads
/// `Thread.callStackSymbols`; Rust has no such list without unsafe code, so frames of that
/// shape stand in).
#[test]
fn aStackOfThisProcessIsWrittenWhole() {
    for frame in FRAMES {
        assert!(LogValue::is_frame(frame), "{frame}");
    }
    assert!(LogValue::is_frame("12  libsystem_pthread.dylib  0x00000001a2b3c4d5 thread_start + 8"));
}

#[test]
fn ourOwnMessageCannotBreakTheLine() {
    let event =
        LogEvent::new(moment(), LogLevel::Info, LogCategory::Ui, "window.opened", "a \"quoted\" word\nand a new line");

    let line = LogLine::text(&event, &Zone::utc());

    assert_eq!(line.split('\n').count(), 1);
    assert!(line.contains("\\\"quoted\\\""));
}

#[test]
fn noKindOfLineBreakInAMessageBreaksTheLine() {
    for breaker in ["\r", "\r\n", "\u{2028}", "\u{2029}", "\u{85}", "\u{0B}", "\u{0C}"] {
        let message = format!("one half{breaker}the other half");
        let event = LogEvent::new(moment(), LogLevel::Info, LogCategory::Ui, "window.opened", &message);

        let line = LogLine::text(&event, &Zone::utc());

        assert!(!line.chars().any(core_kit::kit::character::scalar_is_newline), "{breaker:?} is still in the line");
        assert!(line.contains("\"one half the other half\""), "{line}");
    }
}

#[test]
fn theStampCarriesMillisecondsAndTheOffset() {
    assert_eq!(LogLine::stamp(moment(), &Zone::fixed(-5 * 3600 - 1800)), "2026-09-09T18:58:43.456-05:30");
    assert_eq!(LogLine::stamp(moment(), &Zone::utc()), "2026-09-10T00:28:43.456+00:00");
    assert_eq!(LogLine::stamp(moment(), &Zone::fixed(14 * 3600)), "2026-09-10T14:28:43.456+14:00");
}

// What may stand on the right of key=. The type is the rule, not a reviewer's memory.

#[test]
fn aValueOfOursIsWrittenPlainly() {
    assert_eq!(LogValue::Count(7).text(), "7");
    assert_eq!(LogValue::Bytes(1_258_291).text(), "1258291b");
    assert_eq!(LogValue::Milliseconds(412).text(), "412ms");
    assert_eq!(LogValue::Flag(true).text(), "yes");
    assert_eq!(LogValue::Token("cbr-mirror".into()).text(), "cbr-mirror");
    assert_eq!(LogValue::Version("macOS 26.0".into()).text(), "macOS 26.0");
}

#[test]
fn somebodysWordsAreNotATokenAndAreNotWritten() {
    assert_eq!(LogValue::Token("Кофе".into()).text(), "<not-a-token>");
    assert_eq!(LogValue::Token("Coffee and a bun".into()).text(), "<not-a-token>");
    assert_eq!(LogValue::Token("a".repeat(25)).text(), "<not-a-token>");
    assert_eq!(LogValue::Token(String::new()).text(), "<not-a-token>");
    // Digits and dots alone look like an amount; words with digits and plain codes stay.
    assert_eq!(LogValue::Token("12345.67".into()).text(), "<not-a-token>");
    assert_eq!(LogValue::Token("0.5".into()).text(), "<not-a-token>");
    assert_eq!(LogValue::Token("sync.v2".into()).text(), "sync.v2");
    assert_eq!(LogValue::Token("2026-12-13".into()).text(), "2026-12-13");
    assert_eq!(LogValue::Token("404".into()).text(), "404");
    assert_eq!(LogValue::Version("1.0.0".into()).text(), "1.0.0");
    assert_eq!(LogValue::Version("Продукты".into()).text(), "<not-a-version>");
    assert_eq!(LogPair::new("Категория", LogValue::Count(1)).text(), "<not-a-key>=1");
    assert_eq!(LogValue::TypeName("Кофе".into()).text(), "<not-a-type>");
    assert_eq!(LogValue::TypeName("Coffee and a bun".into()).text(), "<not-a-type>");
}

struct ADatabaseMigrationThatStoppedHalfway;
struct CancellationError;

#[test]
fn theTypeOfAnErrorIsWrittenWhateverItsLength() {
    assert_eq!(LogValue::error(&ADatabaseMigrationThatStoppedHalfway).text(), "ADatabaseMigrationThatStoppedHalfway");
    assert_eq!(LogValue::error(&CancellationError).text(), "CancellationError");
    assert_eq!(LogValue::TypeName("Result<Int, Failure>".into()).text(), "Result<Int,Failure>");
}
