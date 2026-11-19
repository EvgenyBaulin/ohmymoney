//! A name as names are compared: the case, «ё» against «е» and the spaces around it do not
//! count, the spaces inside it do.

use crate::kit::text;

pub struct NameKey;

impl NameKey {
    /// `name` without the spaces around it, in lower case, every «ё» as «е».
    pub fn fold(name: &str) -> String {
        text::lowercased(text::trimmed_spaces(name)).chars().map(|c| if c == 'ё' { 'е' } else { c }).collect()
    }
}
