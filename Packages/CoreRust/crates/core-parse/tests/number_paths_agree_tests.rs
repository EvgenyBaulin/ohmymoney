//! A number alone and a number in a formula read alike.
#![allow(non_snake_case)]

use core_kit::kit::decimal_math;
use core_kit::kit::typed_number::TypedNumber;
use core_kit::{AmountE4, CoreError};
use core_parse::ExpressionEvaluator;

struct PathDice {
    state: u64,
}

impl PathDice {
    fn new(seed: u64) -> Self {
        PathDice { state: seed }
    }
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
    fn pick(&mut self, choices: &[&'static str]) -> &'static str {
        choices[self.below(choices.len())]
    }
    fn plausible_number(&mut self) -> String {
        let digits = [1, 1, 2, 3, 3, 4, 5, 6, 7, 9, 10, 13, 14][self.below(13)];
        let mut whole = (self.below(9) + 1).to_string();
        for _ in 1..digits {
            whole.push_str(&self.below(10).to_string());
        }
        if self.below(8) == 0 {
            whole = "0".into();
        }
        if self.below(20) == 0 {
            whole = format!("0{whole}");
        }
        let grouping = self.pick(&["", "", ",", ".", " ", "\u{00A0}", "\u{202F}"]);
        let mut text = String::new();
        let count = whole.len();
        for (offset, digit) in whole.chars().enumerate() {
            if !grouping.is_empty() && offset > 0 && (count - offset).is_multiple_of(3) {
                text.push_str(grouping);
            }
            text.push(digit);
        }
        if self.below(2) == 0 {
            let mut fraction = String::new();
            for _ in 0..self.below(7) {
                fraction.push_str(&self.below(10).to_string());
            }
            text = format!("{text}{}{fraction}", self.pick(&[",", "."]));
        }
        if self.below(6) == 0 {
            text = format!("{}{text}", self.pick(&["-", "+", "\u{2212}"]));
        }
        if self.below(12) == 0 {
            text = format!(" {text} ");
        }
        text
    }
}

#[test]
fn aNumberAloneAndAsAFormulaAgree() {
    let mut random = PathDice::new(31);
    let mut read = 0;
    for _ in 0..40_000 {
        let text = random.plausible_number();
        let body = text.trim_matches(' ');
        if body.ends_with(',') || body.ends_with('.') || body.is_empty() {
            continue;
        }
        let alone = TypedNumber::read(&text);
        let formula = ExpressionEvaluator::evaluate(&text).ok();
        let Some(alone) = alone else {
            assert_eq!(formula, None, "«{text}» is refused alone but reads in a formula");
            continue;
        };
        read += 1;
        if alone.value.abs() > AmountE4::INPUT_LIMIT.decimal() {
            assert_eq!(ExpressionEvaluator::evaluate(&text), Err(CoreError::AmountOutOfRange), "«{text}»");
            continue;
        }
        assert_eq!(formula, Some(decimal_math::round(alone.value, 4)), "«{text}»");
        let canonical = alone.canonical();
        let unsigned = canonical.strip_prefix('-').unwrap_or(&canonical);
        let rewritten = ExpressionEvaluator::canonical(&text).map(|c| c.trim_matches(' ').to_string());
        assert!(rewritten.as_deref().is_some_and(|r| r.ends_with(unsigned)), "«{text}» → «{rewritten:?}»");
    }
    assert!(read > 20_000);
}

#[test]
fn aLongRunOfDigitsIsTooLarge() {
    let mut random = PathDice::new(32);
    for length in 1..=320 {
        let mut digits = (1 + random.below(9)).to_string();
        for _ in 1..length {
            digits.push_str(&random.below(10).to_string());
        }
        for text in
            [digits.clone(), format!("{digits}.5"), format!("-{digits}"), format!("{digits}k"), format!("1+{digits}")]
        {
            let fits = length <= 12 || (length == 13 && digits == "1000000000000");
            if fits && !text.ends_with('k') {
                assert!(ExpressionEvaluator::evaluate(&text).is_ok(), "«{text}»");
            } else if !fits {
                assert_eq!(ExpressionEvaluator::evaluate(&text), Err(CoreError::AmountOutOfRange), "{length} digits");
            }
        }
    }
}
