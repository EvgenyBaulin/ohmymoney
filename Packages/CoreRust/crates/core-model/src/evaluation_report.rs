//! The lines `make eval-model` prints: identifiers and numbers only. A category's name would be the
//! owner's data, so the classes are numbered and named by their id.

use crate::category_example::CategoryExample;
use crate::category_model_options::CategoryModelOptions;
use crate::prequential_evaluation::{self, Metrics};

pub const THRESHOLDS: [i64; 6] = [3_000, 5_000, 6_500, 8_000, 9_000, 9_500];

/// `name` padded with spaces, or cut, to 24 characters, as Foundation's `padding(toLength:)`.
fn padded(name: &str) -> String {
    let mut text: String = name.chars().take(24).collect();
    while text.chars().count() < 24 {
        text.push(' ');
    }
    text
}

pub fn text(metrics: &Metrics, milliseconds: i64) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut row = |name: &str, value: String| lines.push(format!("{}{value}", padded(name)));
    row("examples", format!("{}   (asked after the model turned on: {})", metrics.examples, metrics.asked));
    row("classes", format!("{}   (with >= 5 examples: {})", metrics.classes, metrics.classes_ready));
    row("top-1 accuracy", fraction(metrics.top1_bp));
    row("top-3 hit rate", fraction(metrics.top3_bp));
    row("coverage", fraction(metrics.coverage_bp));
    row("precision when filled", fraction(metrics.precision_bp));
    row("macro-F1", fraction(metrics.macro_f1_bp));
    row("baseline most-frequent", fraction(metrics.baseline_most_frequent_bp));
    row("baseline last-same-text", fraction(metrics.baseline_last_same_text_bp));
    lines.push("recall by class".to_string());
    let mut ordered: Vec<_> = metrics.support_by_class.iter().collect();
    ordered.sort_by(|left, right| right.1.cmp(left.1).then_with(|| left.0.cmp(right.0)));
    for (index, (id, support)) in ordered.into_iter().enumerate() {
        let recall = fraction(metrics.recall_by_class.get(id).copied().unwrap_or(0));
        let short = id.uuid_string()[..8].to_lowercase();
        lines.push(format!("  {}  {short}  {recall}  ({support})", index + 1));
    }
    lines.push(format!("{}{}.{} s", padded("elapsed"), milliseconds / 1000, three_digits(milliseconds % 1000)));
    lines.join("\n")
}

/// How much the model would fill in at each threshold, and how often it would be right.
pub fn curve(examples: &[CategoryExample], thresholds: &[i64]) -> String {
    let mut lines = vec![format!("threshold  coverage  precision  (of {} examples)", examples.len())];
    for threshold in thresholds {
        let options = CategoryModelOptions { confidence_threshold_bp: *threshold, ..CategoryModelOptions::STANDARD };
        let metrics = prequential_evaluation::run(examples, options, None);
        lines.push(format!(
            "    {}     {}     {}",
            fraction(*threshold),
            fraction(metrics.coverage_bp),
            fraction(metrics.precision_bp)
        ));
    }
    lines.join("\n")
}

/// `String(format: "%03d", value)`: at least three digits, a minus sign counted among them.
fn three_digits(value: i64) -> String {
    format!("{value:03}")
}

/// Basis points as a plain three-digit fraction: 8123 → «0.812».
pub fn fraction(bp: i64) -> String {
    let rounded = (bp + 5) / 10;
    format!("0.{}", three_digits(rounded.min(1000))).replace("0.1000", "1.000")
}
