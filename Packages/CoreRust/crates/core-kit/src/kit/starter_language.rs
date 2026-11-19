//! Languages available for the first-launch category data and entry-line vocabulary.

use std::collections::HashSet;

string_enum! {
    pub enum StarterLanguage {
        Ru = "ru", En = "en", Uk = "uk", Be = "be", Kk = "kk", Uz = "uz", Ky = "ky", Tg = "tg",
        Hy = "hy", Ka = "ka", Az = "az", De = "de", Fr = "fr", Es = "es", It = "it",
        PortuguesePortugal = "pt-PT",
        Pl = "pl", Cs = "cs", Nl = "nl", Tr = "tr",
        ChineseSimplified = "zh-Hans",
        ChineseTraditional = "zh-Hant",
        Ja = "ja", Ko = "ko", Vi = "vi", Id = "id", Th = "th", Hi = "hi",
        PortugueseBrazil = "pt-BR",
        Ar = "ar", He = "he",
    }
}

impl StarterLanguage {
    /// Accepts language tags and system locale identifiers; unsupported languages use English.
    pub fn from_identifier(identifier: &str) -> Self {
        let tag = identifier.replace('_', "-").to_lowercase();
        let parts: Vec<&str> = tag.split('-').filter(|p| !p.is_empty()).collect();
        match parts.first().copied() {
            Some("pt") => {
                if parts.contains(&"br") {
                    Self::PortugueseBrazil
                } else {
                    Self::PortuguesePortugal
                }
            }
            Some("zh") => {
                let set: HashSet<&str> = parts.iter().copied().collect();
                if set.contains("hant") || ["tw", "hk", "mo"].iter().any(|r| set.contains(r)) {
                    Self::ChineseTraditional
                } else {
                    Self::ChineseSimplified
                }
            }
            first => Self::from_raw_value(first.unwrap_or("")).unwrap_or(Self::En),
        }
    }

    pub fn translation_verification(self) -> TranslationVerification {
        if self == Self::Ru || self == Self::En {
            TranslationVerification::Original
        } else {
            TranslationVerification::NotVerifiedByNativeSpeaker
        }
    }
}

string_enum! {
    /// Quality metadata travels with the seed text, rather than becoming part of a category name.
    pub enum TranslationVerification {
        Original = "original",
        NotVerifiedByNativeSpeaker = "not verified by a native speaker",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StarterTranslation {
    pub text: String,
    pub verification: TranslationVerification,
}

impl StarterTranslation {
    pub fn new(text: &str, verification: TranslationVerification) -> Self {
        StarterTranslation { text: text.to_string(), verification }
    }
}
