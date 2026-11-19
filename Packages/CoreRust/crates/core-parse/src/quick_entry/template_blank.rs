//! A template with a blank for the amount: «Такси ? ₽» asks for the sum and keeps the rest.

use core_kit::kit::text;
use core_kit::model::Template;

pub struct TemplateBlank;

const DASHES: &[&str] = &["—", "–", "-", ":"];

impl TemplateBlank {
    pub const MARKER: &'static str = "?";

    /// The words before and after the blank; `None` without one.
    pub fn parts(source: &str) -> Option<(String, String)> {
        let tokens: Vec<&str> = source.split(' ').filter(|t| !t.is_empty()).collect();
        let index = tokens.iter().position(|t| Self::is_blank_token(t))?;
        let mut before: Vec<&str> = tokens[..index].to_vec();
        while before.last().is_some_and(|l| DASHES.contains(l)) {
            before.pop();
        }
        let mut after: Vec<String> = tokens[index + 1..].iter().map(|t| t.to_string()).collect();
        let glued = text::drop_first(tokens[index], 1);
        if !glued.is_empty() {
            after.insert(0, glued);
        }
        Some((before.join(" "), after.join(" ")))
    }

    pub fn is_blank(source: &str) -> bool {
        Self::parts(source).is_some()
    }

    pub fn is_blank_template(template: &Template) -> bool {
        Self::is_blank(&template.text)
    }

    pub fn filled(source: &str, amount: &str) -> Option<String> {
        let (before, after) = Self::parts(source)?;
        let typed = text::trimmed_spaces(amount);
        if typed.is_empty() {
            return None;
        }
        Some(
            [before.as_str(), typed, after.as_str()]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    pub fn prefix(source: &str) -> Option<String> {
        let (before, _) = Self::parts(source)?;
        Some(if before.is_empty() { String::new() } else { before + " " })
    }

    fn is_blank_token(token: &str) -> bool {
        let Some(rest) = token.strip_prefix(Self::MARKER) else { return false };
        text::characters(rest).iter().all(|c| super::bank_scan::is_one_of(c, "₽$€£₸₾₺₴"))
    }
}
