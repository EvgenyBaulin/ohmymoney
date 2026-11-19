//! What Settings → Currencies shows about one currency besides its code: the flag and the
//! country, the full name, and the words a search looks in.
//!
//! The names of currencies and countries are those of Apple's system tables, written out once
//! into `data/currency_names.tsv` for every language of the first launch, so every platform
//! shows the same words.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::kit::currency_catalog::CurrencyCatalog;
use crate::kit::currency_code::CurrencyCode;
use crate::kit::iso_currencies::IsoCurrencies;
use crate::kit::text;
use crate::model::{Rate, RateSource};

/// One currency as the list of currencies shows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CurrencyEntry {
    pub code: CurrencyCode,
    /// The flag emoji of the country the currency belongs to; `None` for a currency with no one
    /// country.
    pub flag: Option<String>,
    /// What stands in the flag's place when there is none: the owner's symbol, or the first
    /// letter of the name.
    pub badge: String,
    pub name: String,
    /// The country or region in the interface language; `None` when none.
    pub country: Option<String>,
    /// An own currency typed in by the owner.
    pub is_custom: bool,
    /// Lowercased, accent-free words a query is looked for in.
    search_terms: Vec<String>,
}

impl CurrencyEntry {
    pub fn id(&self) -> &CurrencyCode {
        &self.code
    }
}

struct Names {
    currencies: HashMap<(String, String), String>,
    regions: HashMap<(String, String), String>,
    iso_regions: HashSet<String>,
}

fn names() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names = Names { currencies: HashMap::new(), regions: HashMap::new(), iso_regions: HashSet::new() };
        for line in include_str!("data/currency_names.tsv").lines() {
            let mut fields = line.splitn(4, '\t');
            let (Some(kind), Some(language), Some(code), Some(name)) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let key = (language.to_string(), code.to_string());
            match kind {
                "cur" => {
                    names.currencies.insert(key, name.to_string());
                }
                "reg" => {
                    names.regions.insert(key, name.to_string());
                }
                "iso" => {
                    names.iso_regions.insert(code.to_string());
                }
                _ => {}
            }
        }
        names
    })
}

/// The language of the tables a language identifier reads in: itself, its first part, or
/// English for a language the tables do not have.
fn table_language(language: &str) -> String {
    let tables = names();
    let has = |l: &str| tables.currencies.keys().any(|(lang, _)| lang == l);
    if has(language) {
        return language.to_string();
    }
    let lowered = language.replace('_', "-").to_lowercase();
    if lowered.starts_with("pt") {
        // Plain «pt» is the Portuguese of Brazil in the system tables.
        return if lowered.ends_with("-pt") { "pt-PT".into() } else { "pt-BR".into() };
    }
    if lowered.starts_with("zh") {
        return if lowered.contains("hant") || lowered.contains("tw") || lowered.contains("hk") {
            "zh-Hant".into()
        } else {
            "zh-Hans".into()
        };
    }
    let first = lowered.split('-').next().unwrap_or("en").to_string();
    if has(&first) { first } else { "en".into() }
}

pub struct CurrencyDirectory;

impl CurrencyDirectory {
    /// Currencies whose country is not the first two letters of the code.
    pub const REGION_EXCEPTIONS: [(&'static str, &'static str); 6] =
        [("EUR", "EU"), ("ANG", "CW"), ("XCD", "AG"), ("XOF", "SN"), ("XAF", "CM"), ("XPF", "PF")];

    /// Codes of a currency shared by several countries: no flag of one of them stands for it.
    pub const WITHOUT_COUNTRY: [&'static str; 26] = [
        "XCD", "XOF", "XAF", "XPF", "ANG", "XDR", "XAU", "XAG", "XPT", "XPD", "XTS", "XXX", "XSU", "XUA", "XBA", "XBB",
        "XBC", "XBD", "CHE", "CHW", "USN", "UYI", "BOV", "CLF", "COU", "MXV",
    ];

    /// The ISO 3166 region a currency belongs to, `None` for a code with no single country.
    pub fn region(code: &CurrencyCode) -> Option<String> {
        if !IsoCurrencies::contains(code) || Self::WITHOUT_COUNTRY.contains(&code.code.as_str()) {
            return None;
        }
        if let Some((_, region)) = Self::REGION_EXCEPTIONS.iter().find(|(c, _)| *c == code.code) {
            return Some(region.to_string());
        }
        let region = text::prefix(&code.code, 2);
        names().iso_regions.contains(&region).then_some(region)
    }

    /// The flag emoji of a region: its two letters as regional indicators.
    pub fn flag_for_region(region: &str) -> Option<String> {
        let letters: Vec<char> = text::uppercased(region).chars().collect();
        if letters.len() != 2 || !letters.iter().all(|c| c.is_ascii_uppercase()) {
            return None;
        }
        letters.iter().map(|c| char::from_u32(0x1F1E6 + (*c as u32) - 0x41)).collect()
    }

    /// The entry of a currency in `language`. A custom currency of the catalog is the owner's.
    pub fn entry(code: &CurrencyCode, catalog: &CurrencyCatalog, language: &str) -> CurrencyEntry {
        if let Some(own) = catalog.currency(code) {
            let name = catalog.name(code, language).unwrap_or_else(|| code.code.clone());
            let badge = catalog.symbol(code).unwrap_or_else(|| text::uppercased(&text::prefix(&name, 1)));
            return CurrencyEntry {
                code: code.clone(),
                flag: None,
                badge,
                name: name.clone(),
                country: None,
                is_custom: true,
                search_terms: terms(&[code.code.clone(), name, own.symbol.clone().unwrap_or_default()]),
            };
        }
        let region = Self::region(code);
        let name = Self::full_name(code, language);
        let country = region.as_deref().and_then(|r| Self::country_name(r, language));
        let mut words = vec![code.code.clone(), Self::full_name(code, "ru"), Self::full_name(code, "en")];
        if let Some(region) = &region {
            words.extend([Self::country_name(region, "ru"), Self::country_name(region, "en")].into_iter().flatten());
        }
        CurrencyEntry {
            code: code.clone(),
            flag: region.as_deref().and_then(Self::flag_for_region),
            badge: text::prefix(&code.code, 1),
            name,
            country,
            is_custom: false,
            search_terms: terms(&words),
        }
    }

    /// The full name of a currency of the bank, its first letter in capitals; the code itself
    /// when the tables know no name.
    pub fn full_name(code: &CurrencyCode, language: &str) -> String {
        if language == "ru" && code.code == "KZT" {
            return "Казахстанский тенге".to_string();
        }
        match names().currencies.get(&(table_language(language), code.code.clone())) {
            Some(name) if *name != code.code && !name.is_empty() => text::uppercasing_first(name),
            _ => code.code.clone(),
        }
    }

    /// The country or region in `language`, short where the language prefers it.
    pub fn country_name(region: &str, language: &str) -> Option<String> {
        if language == "ru" {
            match region {
                "US" => return Some("США".into()),
                "AE" => return Some("ОАЭ".into()),
                "EU" => return Some("Еврозона".into()),
                _ => {}
            }
        } else if region == "EU" {
            return Some("Eurozone".into());
        }
        names().regions.get(&(table_language(language), region.to_string())).cloned()
    }

    /// Whether `entry` answers `query`: every word of the query is part of a word of the entry;
    /// case and accents ignored. An empty query answers everything.
    pub fn matches(entry: &CurrencyEntry, query: &str) -> bool {
        let words = terms(&[query.to_string()]);
        words.iter().all(|word| entry.search_terms.iter().any(|term| term.contains(word.as_str())))
    }

    /// `codes` the query answers, in their order.
    pub fn filter(codes: &[CurrencyCode], query: &str, catalog: &CurrencyCatalog, language: &str) -> Vec<CurrencyCode> {
        codes.iter().filter(|code| Self::matches(&Self::entry(code, catalog, language), query)).cloned().collect()
    }

    /// The currencies the list shows: without a query the enabled ones of the bank (not the
    /// ruble) and the own currencies not archived; with a query, or when `shows_all`, everything
    /// offered as well, the ruble too, narrowed to what the query answers.
    pub fn listed(
        enabled: &[CurrencyCode],
        offered: &[CurrencyCode],
        catalog: &CurrencyCatalog,
        query: &str,
        shows_all: bool,
        language: &str,
    ) -> Vec<CurrencyCode> {
        let wide = !text::trimmed(query).is_empty() || shows_all;
        let bank: Vec<CurrencyCode> = if wide {
            offered.to_vec()
        } else {
            enabled.iter().filter(|c| **c != CurrencyCode::rub()).cloned().collect()
        }
        .into_iter()
        .filter(|c| !catalog.is_custom(c))
        .collect();
        let mut all = Vec::new();
        if wide {
            all.push(CurrencyCode::rub());
        }
        all.extend(bank);
        all.extend(catalog.active().into_iter().map(|c| c.code.clone()));
        let mut seen = HashSet::new();
        let unique: Vec<CurrencyCode> = all.into_iter().filter(|c| seen.insert(c.clone())).collect();
        Self::filter(&unique, query, catalog, language)
    }
}

/// Lowercased, accent-free pieces: a phrase is kept whole and also split into words.
fn terms(phrases: &[String]) -> Vec<String> {
    let mut all = Vec::new();
    for phrase in phrases {
        let folded = text::trimmed(&text::folded(phrase)).to_string();
        if folded.is_empty() {
            continue;
        }
        all.push(folded.clone());
        all.extend(folded.split(|c: char| c.is_whitespace() || c == '-').filter(|w| !w.is_empty()).map(str::to_string));
    }
    all
}

/// Where a rate shown beside a currency comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RateOrigin {
    Bank,
    Network,
    Manual,
    Imported,
}

pub struct CurrencyRateInfo;

impl CurrencyRateInfo {
    /// The rate of the latest day the table holds for `code`; of two on one day a rate the
    /// owner typed or imported wins, it is never overwritten.
    pub fn latest<'a>(code: &CurrencyCode, rates: &'a [Rate]) -> Option<&'a Rate> {
        let mut best: Option<&Rate> = None;
        for rate in rates.iter().filter(|r| r.currency == *code) {
            match best {
                None => best = Some(rate),
                Some(current) => {
                    if rate.date > current.date
                        || (rate.date == current.date && rate.source.is_protected() && !current.source.is_protected())
                    {
                        best = Some(rate);
                    }
                }
            }
        }
        best
    }

    pub fn origin(source: RateSource) -> RateOrigin {
        match source {
            RateSource::Cbr | RateSource::CbrMirror => RateOrigin::Bank,
            RateSource::Coingecko => RateOrigin::Network,
            RateSource::Manual => RateOrigin::Manual,
            RateSource::Imported => RateOrigin::Imported,
        }
    }
}
