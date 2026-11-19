//! The cells of the export rows: each takes a value as the record holds it — itself, a reference,
//! an optional, an optional reference — and writes it with `csv_value`. One function per kind of
//! value, so a row reads like the column list it fills.

use core_kit::{AmountE4, DateOnly, Decimal, Instant, MonthKey, Uuid};

use crate::csv_value;

/// A value that may be absent, however the record holds it.
pub trait Maybe<T> {
    fn maybe(self) -> Option<T>;
}

macro_rules! maybe {
    ($($t:ty),+) => {$(
        impl Maybe<$t> for $t { fn maybe(self) -> Option<$t> { Some(self) } }
        impl Maybe<$t> for &$t { fn maybe(self) -> Option<$t> { Some(self.clone()) } }
        impl Maybe<$t> for Option<$t> { fn maybe(self) -> Option<$t> { self } }
        impl Maybe<$t> for &Option<$t> { fn maybe(self) -> Option<$t> { self.clone() } }
        impl Maybe<$t> for Option<&$t> { fn maybe(self) -> Option<$t> { self.cloned() } }
        impl Maybe<$t> for Option<Option<$t>> { fn maybe(self) -> Option<$t> { self.flatten() } }
        impl Maybe<$t> for Option<&Option<$t>> { fn maybe(self) -> Option<$t> { self.and_then(|v| v.clone()) } }
    )+};
}

maybe!(AmountE4, Decimal, DateOnly, MonthKey, Instant, bool, Uuid, i64, String);

pub fn amount(value: impl Maybe<AmountE4>) -> String {
    csv_value::amount_opt(value.maybe())
}

pub fn decimal(value: impl Maybe<Decimal>) -> String {
    csv_value::decimal_opt(value.maybe())
}

pub fn day(value: impl Maybe<DateOnly>) -> String {
    csv_value::day_opt(value.maybe())
}

pub fn month(value: impl Maybe<MonthKey>) -> String {
    csv_value::month_opt(value.maybe())
}

pub fn instant(value: impl Maybe<Instant>) -> String {
    csv_value::instant_opt(value.maybe())
}

pub fn bool(value: impl Maybe<bool>) -> String {
    csv_value::bool_opt(value.maybe())
}

pub fn joining(values: &[String]) -> String {
    csv_value::joining(values)
}

/// A plain value — text, an id, a whole number — or the empty field.
pub trait Plain {
    fn plain(self) -> String;
}

macro_rules! plain {
    ($($t:ty => $f:expr),+ $(,)?) => {$(
        impl Plain for $t { fn plain(self) -> String { let f: fn(&$t) -> String = $f; f(&self) } }
        impl Plain for &$t { fn plain(self) -> String { let f: fn(&$t) -> String = $f; f(self) } }
        impl Plain for Option<$t> { fn plain(self) -> String { self.as_ref().map(|v| { let f: fn(&$t) -> String = $f; f(v) }).unwrap_or_default() } }
        impl Plain for &Option<$t> { fn plain(self) -> String { self.as_ref().map(|v| { let f: fn(&$t) -> String = $f; f(v) }).unwrap_or_default() } }
        impl Plain for Option<&$t> { fn plain(self) -> String { self.map(|v| { let f: fn(&$t) -> String = $f; f(v) }).unwrap_or_default() } }
        impl Plain for Option<&Option<$t>> { fn plain(self) -> String { self.and_then(|v| v.as_ref()).map(|v| { let f: fn(&$t) -> String = $f; f(v) }).unwrap_or_default() } }
    )+};
}

plain!(
    String => |v| v.clone(),
    Uuid => |v| v.uuid_string(),
    i64 => |v| v.to_string(),
    i32 => |v| v.to_string(),
);

impl Plain for &str {
    fn plain(self) -> String {
        self.to_string()
    }
}

impl Plain for Option<&str> {
    fn plain(self) -> String {
        self.unwrap_or_default().to_string()
    }
}

pub fn plain(value: impl Plain) -> String {
    value.plain()
}
