//! Табличные примеры разбора строки ввода. Дата и часовой пояс задаются явно, поэтому тесты не
//! зависят от системных часов.
#![allow(non_snake_case)]

mod common;

use common::line_tables::{english, russian};
use common::*;

#[test]
fn russianLine() {
    for case in russian() {
        case.check(&parse(&case.line));
    }
}

#[test]
fn englishLine() {
    for case in english() {
        case.check(&parse(&case.line));
    }
}

/// «1,500к» is shown before Enter: it reads as 1 500, and the app writes it «1.500к».
#[test]
fn aCommaBeforeKIsPreviewed() {
    let result = parse("обед 1,500к");
    assert_eq!(result.amount, Some(dec("1500")));
    assert_eq!(result.amount_to_preview().as_deref(), Some("1,500к"));
    assert_eq!(result.amount_canonical_text.as_deref(), Some("1.500к"));
}
