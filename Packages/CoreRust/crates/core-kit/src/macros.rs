//! A string enum the way the Swift core writes one: `enum X: String, Codable, CaseIterable`.
//! The raw values are the stored text of the schema, so they are spelled out case by case.

/// Declares an enum whose cases carry a stored raw value, with `raw_value`, `from_raw_value`,
/// `ALL` in declaration order, and serde as that text.
#[macro_export]
macro_rules! string_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$case_meta:meta])* $case:ident = $raw:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        $vis enum $name {
            $( $(#[$case_meta])* $case ),+
        }

        impl $name {
            /// Every case, in the order the type declares them.
            pub const ALL: &'static [$name] = &[$($name::$case),+];

            /// The stored text of the case.
            pub fn raw_value(self) -> &'static str {
                match self {
                    $($name::$case => $raw),+
                }
            }

            /// The case of a stored text, or `None` for text no case has.
            pub fn from_raw_value(raw: &str) -> Option<Self> {
                match raw {
                    $($raw => Some($name::$case),)+
                    _ => None,
                }
            }
        }

        // The first case stands for a value nobody gave, so a record can be built with
        // `..Default::default()` the way a Swift initializer is called with fewer arguments.
        impl Default for $name {
            fn default() -> Self {
                Self::ALL[0]
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.raw_value())
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.raw_value())
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                $name::from_raw_value(&text).ok_or_else(|| {
                    ::serde::de::Error::unknown_variant(&text, &[$($raw),+])
                })
            }
        }
    };
}
