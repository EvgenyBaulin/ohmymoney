//! The shorthand the data of the guide is written in: a card, a hint, a task, a scenario, a lesson
//! and a task of the first month with named fields, any of them left out taking its usual value —
//! the way the Swift initializers with default arguments read.

use crate::guide_model::GuideText;

/// A field given as its own type, as an optional of it, or a text as `String`.
pub(crate) trait Field<T> {
    fn field(self) -> T;
}

impl<T> Field<T> for T {
    fn field(self) -> T {
        self
    }
}

impl<T> Field<Option<T>> for T {
    fn field(self) -> Option<T> {
        Some(self)
    }
}

impl Field<String> for &str {
    fn field(self) -> String {
        self.to_string()
    }
}

impl Field<Option<String>> for &str {
    fn field(self) -> Option<String> {
        Some(self.to_string())
    }
}

/// A text in both languages.
pub(crate) fn t(russian: impl Into<String>, english: impl Into<String>) -> GuideText {
    GuideText { russian: russian.into(), english: english.into() }
}

macro_rules! card {
    ($($name:ident : $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut value = $crate::guide_model::GuideCard { seconds: 12, ..Default::default() };
        $( value.$name = $crate::catalog_macros::Field::field($value); )*
        value
    }};
}

macro_rules! hint {
    ($($name:ident : $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut value = $crate::guide_model::GuideHint { advances_on_click: true, ..Default::default() };
        $( value.$name = $crate::catalog_macros::Field::field($value); )*
        value
    }};
}

macro_rules! task {
    ($($name:ident : $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut value = $crate::guide_model::GuideTask {
            id: String::new(),
            title: Default::default(),
            hints: Vec::new(),
            done: $crate::guide_model::GuideCondition::Any(Vec::new()),
            audience: $crate::guide_profile::GuideAudience::Everyone,
        };
        $( value.$name = $crate::catalog_macros::Field::field($value); )*
        value
    }};
}

macro_rules! scenario {
    (kind: $kind:expr $(, $name:ident : $value:expr)* $(,)?) => {{
        #[allow(unused_mut)]
        let mut value = $crate::guide_model::GuideScenario::new($kind);
        $( value.$name = $crate::catalog_macros::Field::field($value); )*
        value
    }};
}

macro_rules! lesson {
    ($($name:ident : $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut value = $crate::guide_lessons::GuideLesson::default();
        $( value.$name = $crate::catalog_macros::Field::field($value); )*
        value
    }};
}

macro_rules! month_task {
    ($($name:ident : $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut value = $crate::first_month::FirstMonthTask {
            id: String::new(),
            day: 0,
            title: Default::default(),
            why: Default::default(),
            hints: Vec::new(),
            done: $crate::first_month::FirstMonthCondition::AccountsReady,
        };
        $( value.$name = $crate::catalog_macros::Field::field($value); )*
        value
    }};
}

/// A card of a lesson: read in fifteen seconds, pointing at a place when one is given.
macro_rules! lesson_card {
    ($id:expr, $symbol:expr, $title:expr, $body:expr $(, target: $target:expr)? $(,)?) => {{
        #[allow(unused_mut)]
        let mut value = card!(id: $id, title: $title, body: $body, symbol: $symbol, seconds: 15);
        $( value.target = Some($target.to_string()); )?
        value
    }};
}

/// Opens a section of the sidebar: the first step of the tasks that live there.
macro_rules! open {
    ($target:expr, $russian:expr, $english:expr, keys: $keys:expr, why: $why:expr $(,)?) => {
        hint!(
            target: $target,
            text: $crate::catalog_macros::t(format!("Откройте «{}»", $russian), format!("Open {}", $english)),
            why: $why,
            keys: $keys,
            gesture: $crate::catalog_macros::t(format!("Коснитесь «{}»", $russian), format!("Tap {}", $english)),
        )
    };
}

/// Types a line into the entry line and presses Return: the step of the tasks of a starter set.
macro_rules! typed {
    ($text:expr, why: $why:expr $(,)?) => {
        hint!(
            target: $crate::guide_targets::ENTRY_LINE,
            text: $text,
            why: $why,
            gesture: $crate::catalog_macros::t("Коснитесь строки ввода", "Tap the entry line"),
            advances_on_click: false,
        )
    };
}
