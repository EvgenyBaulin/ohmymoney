//! The shop of a bank's text: the trailing country and branch number cut off, then a place of
//! the owner's list, a known chain, or the text itself with its capitals tamed.

use core_kit::Uuid;
use core_kit::kit::character;
use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::parsed_input::Entry;

use super::bank_scan::is_ascii_digit_char;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankMerchantResolved {
    pub name: String,
    pub place_id: Option<Uuid>,
    pub is_known_place: bool,
}

pub struct BankMerchants;

pub(crate) const CHAINS: &[(&str, &str)] = &[
    ("pyaterochka", "Пятёрочка"),
    ("pyatyorochka", "Пятёрочка"),
    ("magnit", "Магнит"),
    ("perekrestok", "Перекрёсток"),
    ("lenta", "Лента"),
    ("dixy", "Дикси"),
    ("diksi", "Дикси"),
    ("vkusvill", "ВкусВилл"),
    ("azbukavkusa", "Азбука вкуса"),
    ("azbuka", "Азбука вкуса"),
    ("auchan", "Ашан"),
    ("okey", "О'Кей"),
    ("samokat", "Самокат"),
    ("sbermarket", "СберМаркет"),
    ("yandexgo", "Яндекс Go"),
    ("yandextaxi", "Яндекс Go"),
    ("yandexeda", "Яндекс Еда"),
    ("yandexlavka", "Яндекс Лавка"),
    ("yandexmarket", "Яндекс Маркет"),
    ("ozon", "Ozon"),
    ("wildberries", "Wildberries"),
    ("mcdonalds", "Макдоналдс"),
    ("burgerking", "Бургер Кинг"),
    ("kfc", "KFC"),
    ("starbucks", "Starbucks"),
    ("rzd", "РЖД"),
    ("aeroflot", "Аэрофлот"),
    ("mvideo", "М.Видео"),
    ("letual", "Л'Этуаль"),
    ("megafon", "МегаФон"),
    ("beeline", "Билайн"),
    ("mts", "МТС"),
];

const COUNTRIES: &[&str] = &["RUS", "RU", "RUS.", "GEO", "ARM", "KAZ", "TUR", "ARE"];

fn is_branch_number(token: &str) -> bool {
    let characters = text::characters(token);
    let digits: Vec<&&str> = characters.iter().skip_while(|c| super::bank_scan::is_one_of(c, "#№Nn")).collect();
    digits.len() >= 3 && digits.iter().all(|c| is_ascii_digit_char(c))
}

impl BankMerchants {
    pub fn cleaned(raw: &str) -> Option<String> {
        let mut tokens: Vec<&str> = raw.split(' ').filter(|t| !t.is_empty()).collect();
        while tokens.len() > 1
            && let Some(last) = tokens.last()
            && (COUNTRIES.contains(&text::uppercased(last).as_str()) || is_branch_number(last))
        {
            tokens.pop();
        }
        let joined = tokens.join(" ");
        let trimmed = text::trimmed_spaces(&joined);
        if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
    }

    pub fn resolve(raw: &str, places: &[Entry]) -> Option<BankMerchantResolved> {
        let text = Self::cleaned(raw)?;
        let folded = NameKey::fold(&text);
        let compact = Self::squeezed(&text);
        // 1. A spelling of the owner's list: the whole text, or inside it when it is long enough.
        let mut best: Option<(&Entry, usize)> = None;
        for place in places {
            for spelling in place.spellings() {
                let key = NameKey::fold(&spelling);
                if key.is_empty() {
                    continue;
                }
                let squeezed_key = Self::squeezed(&spelling);
                let length = text::count(&squeezed_key);
                let matches =
                    key == folded || squeezed_key == compact || (length >= 4 && compact.contains(&squeezed_key));
                if matches && length > best.map_or(0, |b| b.1) {
                    best = Some((place, length));
                }
            }
        }
        if let Some((entry, _)) = best {
            return Some(BankMerchantResolved {
                name: entry.name.clone(),
                place_id: Some(entry.id),
                is_known_place: true,
            });
        }
        // 2. The built-in chains, then a place of the owner's list that carries the chain's name.
        for (key, name) in CHAINS {
            let matches = if text::count(key) >= 6 { compact.contains(key) } else { Self::is_whole(key, &compact) };
            if !matches {
                continue;
            }
            let wanted = NameKey::fold(name);
            if let Some(place) = places.iter().find(|p| NameKey::fold(&p.name) == wanted) {
                return Some(BankMerchantResolved {
                    name: place.name.clone(),
                    place_id: Some(place.id),
                    is_known_place: true,
                });
            }
            return Some(BankMerchantResolved { name: name.to_string(), place_id: None, is_known_place: false });
        }
        Some(BankMerchantResolved { name: Self::capitalised(&text), place_id: None, is_known_place: false })
    }

    pub(crate) fn is_whole(key: &str, compact: &str) -> bool {
        let Some(rest) = compact.strip_prefix(key) else { return false };
        rest.is_empty()
            || ["ru", "com", "by", "kz"].contains(&rest)
            || text::characters(rest).iter().all(|c| is_ascii_digit_char(c))
    }

    /// The folded text with only its letters and digits.
    pub fn squeezed(text: &str) -> String {
        text::characters(&NameKey::fold(text))
            .into_iter()
            .filter(|c| character::is_letter(c) || character::is_number(c))
            .collect()
    }

    pub(crate) fn capitalised(source: &str) -> String {
        let characters = text::characters(source);
        let letters: Vec<&&str> = characters.iter().filter(|c| character::is_letter(c)).collect();
        if letters.is_empty() || !letters.iter().all(|c| character::is_uppercase(c)) {
            return source.to_string();
        }
        source
            .split(' ')
            .filter(|w| !w.is_empty())
            .map(|word| {
                let first = text::prefix(word, 1);
                text::uppercased(&first) + &text::lowercased(&text::drop_first(word, 1))
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}
