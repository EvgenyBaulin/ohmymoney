//! One event — one line, and the line that goes on disk.

use core_kit::kit::character;
use core_kit::kit::date_only::civil;
use core_kit::{Instant, Zone};
use unicode_segmentation::UnicodeSegmentation;

use crate::log_level::{LogCategory, LogLevel};
use crate::log_value::{LogPair, LogValue};

/// One event — one line. The only thing that may run to several lines is the stack of an
/// error.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogEvent {
    pub at: Instant,
    pub level: LogLevel,
    pub category: LogCategory,
    /// What happened, from the vocabulary written in the code: `pipeline.step`,
    /// `backup.written`, `session.interrupted`.
    pub name: String,
    /// A short sentence of ours. Never a value of the owner's: those go in `pairs`, typed.
    pub message: String,
    pub pairs: Vec<LogPair>,
    /// The stack of an error, the one thing that may be multi-line: the frames of a call
    /// stack, one per line. Never a description of the error — a line that is not a frame is
    /// written as `<not-a-frame>` (`LogValue::is_frame`).
    pub failure: Option<String>,
}

impl LogEvent {
    pub fn new(at: Instant, level: LogLevel, category: LogCategory, name: &str, message: &str) -> Self {
        LogEvent {
            at,
            level,
            category,
            name: name.to_string(),
            message: message.to_string(),
            pairs: Vec::new(),
            failure: None,
        }
    }
}

/// Turns an event into the line that goes on disk.
///
/// ```text
/// 2026-09-20T14:31:02.123+03:00 error db migration.failed "the migration did not finish" from=1 to=2 ms=412
/// ```
///
/// The message is quoted so that the line can be read back apart: everything before the quote
/// is fixed in width and meaning, everything after the closing quote is `key=value`.
pub struct LogLine;

impl LogLine {
    pub fn text(event: &LogEvent, time_zone: &Zone) -> String {
        let mut line = Self::stamp(event.at, time_zone);
        line += &format!(" {} {}", event.level.raw_value(), event.category.raw_value());
        line += " ";
        line += if LogValue::is_token(&event.name) { &event.name } else { "<not-a-name>" };
        line += &format!(" \"{}\"", Self::escaped(&event.message));
        for pair in &event.pairs {
            line += " ";
            line += &pair.text();
        }
        let Some(failure) = event.failure.as_deref().filter(|f| !f.is_empty()) else { return line };
        // The stack goes under the line, indented, so a reader can tell it from the next event.
        // Frame by frame: the one field that is not a pair is held to a rule all the same.
        let frames: Vec<String> = core_kit::kit::text::split_on(failure, '\n')
            .into_iter()
            .map(|frame| format!("    {}", if LogValue::is_frame(frame) { frame } else { "<not-a-frame>" }))
            .collect();
        line + "\n" + &frames.join("\n")
    }

    /// ISO 8601 with milliseconds and the offset: `2026-09-10T03:28:43.456+03:00`.
    pub fn stamp(at: Instant, time_zone: &Zone) -> String {
        let offset = i64::from(time_zone.seconds_from_gmt(at.seconds()));
        let local_millis = at.millis + offset * 1000;
        let day = civil::date(local_millis.div_euclid(86_400_000));
        let of_day = local_millis.rem_euclid(86_400_000);
        let sign = if offset < 0 { '-' } else { '+' };
        let minutes = offset.abs() / 60;
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}{sign}{:02}:{:02}",
            day.year,
            day.month,
            day.day,
            of_day / 3_600_000,
            of_day / 60_000 % 60,
            of_day / 1000 % 60,
            of_day % 1000,
            minutes / 60,
            minutes % 60
        )
    }

    /// A quote or a line break in our own message would break the line apart; nothing else
    /// can. Every kind of break is a space: `\n`, `\r` and `\r\n`, the vertical tab and form
    /// feed, and the Unicode separators — a reader splits on any of them.
    pub fn escaped(message: &str) -> String {
        let quoted = message.replace('\\', "\\\\").replace('"', "\\\"");
        quoted.graphemes(true).map(|c| if character::is_newline(c) { " " } else { c }).collect()
    }
}
