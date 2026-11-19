//! One warm-up and five measured runs; prints the median and the maximum. On only with
//! `OHMYMONEY_BENCH=1`, as the Swift side: a debug build on a busy machine is no measure.

use std::time::{Duration, Instant};

pub fn is_on() -> bool {
    std::env::var("OHMYMONEY_BENCH").as_deref() == Ok("1")
}

pub struct Times {
    pub median: Duration,
    pub max: Duration,
}

pub fn measure(label: &str, work: impl FnMut()) -> Times {
    measure_runs(label, 5, work)
}

/// One warm-up and `runs` measured runs.
pub fn measure_runs(label: &str, runs: usize, mut work: impl FnMut()) -> Times {
    work();
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let started = Instant::now();
            work();
            started.elapsed()
        })
        .collect();
    times.sort();
    let result = Times { median: times[runs / 2], max: times[runs - 1] };
    println!("bench · {label}: median {}, max {}", text(result.median), text(result.max));
    result
}

/// Tenths of a millisecond, without floating point.
pub fn text(duration: Duration) -> String {
    let tenths = duration.as_micros() / 100;
    format!("{}.{} ms", tenths / 10, tenths % 10)
}

/// «1 2 3 … n»: one run of numbers as long as the line.
pub fn numbers(count: usize) -> String {
    (1..=count).map(|n| n.to_string()).collect::<Vec<_>>().join(" ")
}

/// «кофе кофе … кофе 250»: the amount at the very end.
pub fn words(count: usize) -> String {
    "кофе ".repeat(count) + "250"
}
