//! Performance of the entry line. On only with `OHMYMONEY_BENCH=1`.
#![allow(non_snake_case)]

mod common;

use std::time::Duration;

use common::bench;
use common::*;

#[test]
fn aLongLineOfWords() {
    if !bench::is_on() {
        return;
    }
    let short = bench::measure("entry line, 500 words", || {
        parse(&bench::words(500));
    });
    let long = bench::measure("entry line, 2 000 words", || {
        parse(&bench::words(2_000));
    });
    assert!(long.median < Duration::from_millis(250));
    assert!(long.median < short.median * 8);
}

#[test]
fn aLongLineOfNumbers() {
    if !bench::is_on() {
        return;
    }
    let short = bench::measure("entry line, 100 numbers", || {
        parse(&bench::numbers(100));
    });
    let long = bench::measure("entry line, 400 numbers", || {
        parse(&bench::numbers(400));
    });
    assert!(long.median < Duration::from_millis(250));
    assert!(long.median < short.median * 8);
}
