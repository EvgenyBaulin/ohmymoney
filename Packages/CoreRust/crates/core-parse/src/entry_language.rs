//! The entry words of each language beyond English and Russian, kept apart from the rules of
//! reading. Alternatives use `|`. These provisional translations have not been reviewed by
//! native speakers.

use std::collections::{HashMap, HashSet};

use core_kit::kit::starter_language::StarterLanguage;
use core_kit::kit::{character, text};
use core_kit::model::TransactionKind;

use crate::expression::ExpressionLexer;
use crate::lexicon::{LEXICON, Phrase};
use crate::text_normalizer::{TextNormalizer, lowercased};

/// A language's entry words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryLanguageWords {
    pub today: &'static str,
    pub yesterday: &'static str,
    pub day_before_yesterday: &'static str,
    pub income: &'static str,
    pub salary: &'static str,
    pub expense: &'static str,
    pub refund: &'static str,
    pub reimbursement: &'static str,
    pub transfer: &'static str,
    pub debt: &'static str,
    pub goal: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub thousand: &'static str,
    pub currency: &'static str,
    pub currency_code: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn words(
    today: &'static str,
    yesterday: &'static str,
    day_before_yesterday: &'static str,
    income: &'static str,
    salary: &'static str,
    expense: &'static str,
    refund: &'static str,
    reimbursement: &'static str,
    transfer: &'static str,
    debt: &'static str,
    goal: &'static str,
    from: &'static str,
    to: &'static str,
    thousand: &'static str,
    currency: &'static str,
    currency_code: &'static str,
) -> EntryLanguageWords {
    EntryLanguageWords {
        today,
        yesterday,
        day_before_yesterday,
        income,
        salary,
        expense,
        refund,
        reimbursement,
        transfer,
        debt,
        goal,
        from,
        to,
        thousand,
        currency,
        currency_code,
    }
}

const ALL: &[(StarterLanguage, EntryLanguageWords)] = &[
    (
        StarterLanguage::Uk,
        words(
            "сьогодні",
            "вчора|учора",
            "позавчора",
            "дохід",
            "зарплата",
            "витрата",
            "повернення",
            "повернення грошей",
            "переказ",
            "борг",
            "ціль",
            "з|із",
            "на|до",
            "тисяча|тисячі|тисяч",
            "гривня|гривні|гривень",
            "UAH",
        ),
    ),
    (
        StarterLanguage::Be,
        words(
            "сёння",
            "учора",
            "пазаўчора",
            "даход",
            "зарплата",
            "выдатак",
            "вяртанне",
            "вяртанне грошай",
            "перавод",
            "доўг",
            "мэта",
            "з",
            "на|да",
            "тысяча|тысячы|тысяч",
            "рубель|рублі|рублёў",
            "BYN",
        ),
    ),
    (
        StarterLanguage::Kk,
        words(
            "бүгін",
            "кеше",
            "алдыңғы күні",
            "кіріс",
            "жалақы",
            "шығыс",
            "қайтарым",
            "ақшаны қайтару",
            "аударым",
            "қарыз",
            "мақсат",
            "бастап",
            "дейін",
            "мың",
            "теңге",
            "KZT",
        ),
    ),
    (
        StarterLanguage::Uz,
        words(
            "bugun",
            "kecha",
            "oʻtgan kuni|o'tgan kuni",
            "daromad",
            "maosh",
            "xarajat",
            "qaytarish",
            "pulni qaytarish",
            "oʻtkazma|o'tkazma",
            "qarz",
            "maqsad",
            "dan",
            "ga",
            "ming",
            "soʻm|so'm",
            "UZS",
        ),
    ),
    (
        StarterLanguage::Ky,
        words(
            "бүгүн",
            "кечээ",
            "мурдагы күнү",
            "киреше",
            "айлык",
            "чыгаша",
            "кайтаруу",
            "акчаны кайтаруу",
            "которуу",
            "карыз",
            "максат",
            "тартып",
            "чейин",
            "миң",
            "сом",
            "KGS",
        ),
    ),
    (
        StarterLanguage::Tg,
        words(
            "имрӯз",
            "дирӯз",
            "парерӯз",
            "даромад",
            "маош",
            "хароҷот",
            "баргардонӣ",
            "баргардонидани пул",
            "интиқол",
            "қарз",
            "ҳадаф",
            "аз",
            "ба",
            "ҳазор",
            "сомонӣ",
            "TJS",
        ),
    ),
    (
        StarterLanguage::Hy,
        words(
            "այսօր",
            "երեկ",
            "երեկ չէ առաջին օրը",
            "եկամուտ",
            "աշխատավարձ",
            "ծախս",
            "վերադարձ",
            "գումարի վերադարձ",
            "փոխանցում",
            "պարտք",
            "նպատակ",
            "ից",
            "դեպի",
            "հազար",
            "դրամ",
            "AMD",
        ),
    ),
    (
        StarterLanguage::Ka,
        words(
            "დღეს",
            "გუშინ",
            "გუშინწინ",
            "შემოსავალი",
            "ხელფასი",
            "ხარჯი",
            "დაბრუნება",
            "თანხის დაბრუნება",
            "გადარიცხვა",
            "ვალი",
            "მიზანი",
            "დან",
            "ზე",
            "ათასი",
            "ლარი",
            "GEL",
        ),
    ),
    (
        StarterLanguage::Az,
        words(
            "bu gün",
            "dünən",
            "srağagün",
            "gəlir",
            "maaş",
            "xərc",
            "qaytarma",
            "pulun qaytarılması",
            "köçürmə",
            "borc",
            "məqsəd",
            "dan",
            "üçün",
            "min",
            "manat",
            "AZN",
        ),
    ),
    (
        StarterLanguage::De,
        words(
            "heute",
            "gestern",
            "vorgestern",
            "einkommen",
            "gehalt|lohn",
            "ausgabe",
            "erstattung",
            "rückzahlung",
            "überweisung|überweisen",
            "schuld|kredit",
            "ziel",
            "von",
            "nach|auf",
            "tausend",
            "euro",
            "EUR",
        ),
    ),
    (
        StarterLanguage::Fr,
        words(
            "aujourd'hui|aujourd’hui",
            "hier",
            "avant-hier",
            "revenu",
            "salaire",
            "dépense",
            "remboursement",
            "remboursement de dette",
            "virement",
            "dette",
            "objectif",
            "de|depuis",
            "vers",
            "mille",
            "euro|euros",
            "EUR",
        ),
    ),
    (
        StarterLanguage::Es,
        words(
            "hoy",
            "ayer",
            "anteayer",
            "ingreso",
            "sueldo|salario",
            "gasto",
            "reembolso",
            "devolución de deuda",
            "transferencia",
            "deuda",
            "meta",
            "de|desde",
            "a|hacia",
            "mil",
            "euro|euros",
            "EUR",
        ),
    ),
    (
        StarterLanguage::It,
        words(
            "oggi",
            "ieri",
            "l'altro ieri|l’altro ieri",
            "entrata|reddito",
            "stipendio",
            "spesa",
            "rimborso",
            "rimborso del debito",
            "bonifico",
            "debito",
            "obiettivo",
            "da",
            "a",
            "mille|mila",
            "euro",
            "EUR",
        ),
    ),
    (
        StarterLanguage::PortuguesePortugal,
        words(
            "hoje",
            "ontem",
            "anteontem",
            "rendimento|receita",
            "salário",
            "despesa",
            "reembolso",
            "pagamento de dívida",
            "transferência",
            "dívida",
            "objetivo",
            "de",
            "para",
            "mil",
            "euro|euros",
            "EUR",
        ),
    ),
    (
        StarterLanguage::Pl,
        words(
            "dzisiaj|dziś",
            "wczoraj",
            "przedwczoraj",
            "dochód",
            "wynagrodzenie|pensja",
            "wydatek",
            "zwrot",
            "zwrot długu",
            "przelew",
            "dług",
            "cel",
            "z",
            "na|do",
            "tysiąc|tysiące|tysięcy",
            "złoty|złote|złotych|zł",
            "PLN",
        ),
    ),
    (
        StarterLanguage::Cs,
        words(
            "dnes",
            "včera",
            "předevčírem",
            "příjem",
            "mzda|výplata",
            "výdaj",
            "vrácení",
            "splacení dluhu",
            "převod",
            "dluh",
            "cíl",
            "z",
            "na|do",
            "tisíc",
            "koruna|koruny|korun|kč",
            "CZK",
        ),
    ),
    (
        StarterLanguage::Nl,
        words(
            "vandaag",
            "gisteren",
            "eergisteren",
            "inkomen",
            "salaris|loon",
            "uitgave",
            "terugbetaling",
            "schuldaflossing",
            "overschrijving",
            "schuld",
            "doel",
            "van",
            "naar",
            "duizend",
            "euro",
            "EUR",
        ),
    ),
    (
        StarterLanguage::Tr,
        words(
            "bugün",
            "dün",
            "evvelsi gün",
            "gelir",
            "maaş",
            "gider",
            "iade",
            "borç iadesi",
            "havale|transfer",
            "borç",
            "hedef",
            "den",
            "için",
            "bin",
            "lira|lirası",
            "TRY",
        ),
    ),
    (
        StarterLanguage::ChineseSimplified,
        words(
            "今天",
            "昨天",
            "前天",
            "收入",
            "工资",
            "支出",
            "退款",
            "还款",
            "转账",
            "债务",
            "目标",
            "从",
            "到",
            "千",
            "元|人民币",
            "CNY",
        ),
    ),
    (
        StarterLanguage::ChineseTraditional,
        words(
            "今天",
            "昨天",
            "前天",
            "收入",
            "薪資",
            "支出",
            "退款",
            "還款",
            "轉帳",
            "債務",
            "目標",
            "從",
            "到",
            "千",
            "元|新臺幣|新台幣",
            "TWD",
        ),
    ),
    (
        StarterLanguage::Ja,
        words(
            "今日|きょう",
            "昨日|きのう",
            "一昨日|おととい",
            "収入",
            "給与|給料",
            "支出",
            "返金",
            "返済",
            "振込|振替",
            "借金",
            "目標",
            "から",
            "へ",
            "千",
            "円",
            "JPY",
        ),
    ),
    (
        StarterLanguage::Ko,
        words(
            "오늘",
            "어제",
            "그제|그저께",
            "수입",
            "급여|월급",
            "지출",
            "환불",
            "상환",
            "이체|송금",
            "빚|대출",
            "목표",
            "에서",
            "으로",
            "천",
            "원",
            "KRW",
        ),
    ),
    (
        StarterLanguage::Vi,
        words(
            "hôm nay",
            "hôm qua",
            "hôm kia",
            "thu nhập",
            "lương",
            "chi tiêu",
            "hoàn tiền",
            "trả nợ",
            "chuyển khoản",
            "nợ",
            "mục tiêu",
            "từ",
            "đến",
            "nghìn|ngàn",
            "đồng",
            "VND",
        ),
    ),
    (
        StarterLanguage::Id,
        words(
            "hari ini",
            "kemarin",
            "kemarin lusa",
            "pendapatan",
            "gaji",
            "pengeluaran",
            "pengembalian dana",
            "pelunasan utang",
            "transfer",
            "utang|hutang",
            "tujuan",
            "dari",
            "ke",
            "ribu",
            "rupiah",
            "IDR",
        ),
    ),
    (
        StarterLanguage::Th,
        words(
            "วันนี้",
            "เมื่อวาน",
            "เมื่อวานซืน",
            "รายได้",
            "เงินเดือน",
            "รายจ่าย",
            "คืนเงิน",
            "ชำระหนี้",
            "โอน",
            "หนี้",
            "เป้าหมาย",
            "จาก",
            "ไป",
            "พัน",
            "บาท",
            "THB",
        ),
    ),
    (
        StarterLanguage::Hi,
        words(
            "आज",
            "कल|बीता कल",
            "परसों|बीता परसों",
            "आय",
            "वेतन",
            "खर्च",
            "धनवापसी",
            "कर्ज वापसी",
            "अंतरण|स्थानांतरण",
            "कर्ज|ऋण",
            "लक्ष्य",
            "से",
            "को",
            "हज़ार|हजार",
            "रुपया|रुपये",
            "INR",
        ),
    ),
    (
        StarterLanguage::PortugueseBrazil,
        words(
            "hoje",
            "ontem",
            "anteontem",
            "renda|receita",
            "salário",
            "despesa",
            "reembolso",
            "pagamento de dívida",
            "transferência",
            "dívida",
            "meta",
            "de",
            "para",
            "mil",
            "real|reais",
            "BRL",
        ),
    ),
    (
        StarterLanguage::Ar,
        words(
            "اليوم",
            "أمس|امس",
            "أول أمس",
            "دخل",
            "راتب",
            "مصروف",
            "استرداد",
            "سداد دين",
            "تحويل",
            "دين",
            "هدف",
            "من",
            "إلى|الى",
            "ألف|الف",
            "درهم",
            "AED",
        ),
    ),
    (
        StarterLanguage::He,
        words(
            "היום",
            "אתמול",
            "שלשום",
            "הכנסה",
            "משכורת",
            "הוצאה",
            "החזר",
            "החזר חוב",
            "העברה",
            "חוב",
            "יעד",
            "מ",
            "אל",
            "אלף",
            "שקל|שקלים",
            "ILS",
        ),
    ),
];

impl EntryLanguageWords {
    /// Every language with words of its own: all but Russian and English, which the bilingual
    /// lexicon already reads.
    pub fn all() -> &'static [(StarterLanguage, EntryLanguageWords)] {
        ALL
    }

    pub fn of(language: StarterLanguage) -> Option<EntryLanguageWords> {
        ALL.iter().find(|(l, _)| *l == language).map(|(_, w)| *w)
    }

    pub fn alternatives(written: &str) -> Vec<String> {
        written.split('|').filter(|p| !p.is_empty()).map(TextNormalizer::normalized).collect()
    }
}

/// The original bilingual vocabulary plus one selected language. Keeping other languages out
/// prevents translated words from changing existing bilingual notes.
#[derive(Debug, Clone)]
pub struct EntryLexicon {
    pub language: StarterLanguage,
    pub localized: Option<EntryLanguageWords>,
    pub kind_phrases: Vec<Phrase<TransactionKind>>,
    pub date_phrases: Vec<Phrase<i64>>,
    pub transfer_phrases: Vec<Vec<String>>,
    pub transfer_from_markers: HashSet<String>,
    pub transfer_to_markers: HashSet<String>,
    pub currency_words: HashMap<String, String>,
}

fn split_words(written: &str) -> Vec<String> {
    written.split(' ').filter(|p| !p.is_empty()).map(String::from).collect()
}

impl EntryLexicon {
    pub fn new(language: StarterLanguage) -> Self {
        let words = EntryLanguageWords::of(language);
        let mut kinds = LEXICON.kind_phrases.clone();
        let mut dates = LEXICON.date_phrases.clone();
        if let Some(words) = words {
            for (written, kind) in [
                (words.income, TransactionKind::Income),
                (words.salary, TransactionKind::Income),
                (words.expense, TransactionKind::Expense),
                (words.refund, TransactionKind::Refund),
                (words.reimbursement, TransactionKind::Reimbursement),
            ] {
                kinds.extend(EntryLanguageWords::alternatives(written).iter().map(|w| Phrase::new(w, kind)));
            }
            for (written, offset) in [(words.today, 0), (words.yesterday, -1), (words.day_before_yesterday, -2)] {
                dates.extend(EntryLanguageWords::alternatives(written).iter().map(|w| Phrase::new(w, offset)));
            }
        }
        // A stable sort preserves the original tie order in the bilingual tables.
        kinds.sort_by_key(|p| std::cmp::Reverse(p.words.len()));
        dates.sort_by_key(|p| std::cmp::Reverse(p.words.len()));
        let mut bilingual: Vec<&String> = LEXICON.transfer_words.iter().collect();
        bilingual.sort();
        let mut transfer_phrases: Vec<Vec<String>> = bilingual.into_iter().map(|w| vec![w.clone()]).collect();
        if let Some(words) = words {
            transfer_phrases.extend(EntryLanguageWords::alternatives(words.transfer).iter().map(|a| split_words(a)));
        }
        transfer_phrases.sort_by_key(|p| std::cmp::Reverse(p.len()));
        let mut transfer_from_markers = LEXICON.transfer_from_markers.clone();
        let mut transfer_to_markers = LEXICON.transfer_to_markers.clone();
        let mut currency_words = LEXICON.currency_words.clone();
        if let Some(words) = words {
            transfer_from_markers.extend(EntryLanguageWords::alternatives(words.from));
            transfer_to_markers.extend(EntryLanguageWords::alternatives(words.to));
            for word in EntryLanguageWords::alternatives(words.currency) {
                currency_words.insert(word, words.currency_code.to_string());
            }
            currency_words.insert(lowercased(words.currency_code), words.currency_code.to_string());
        }
        EntryLexicon {
            language,
            localized: words,
            kind_phrases: kinds,
            date_phrases: dates,
            transfer_phrases,
            transfer_from_markers,
            transfer_to_markers,
            currency_words,
        }
    }

    pub fn debt_phrases(&self) -> Vec<Vec<String>> {
        Self::phrases(self.localized.map(|w| w.debt))
    }

    pub fn goal_phrases(&self) -> Vec<Vec<String>> {
        Self::phrases(self.localized.map(|w| w.goal))
    }

    fn phrases(written: Option<&str>) -> Vec<Vec<String>> {
        let Some(written) = written else { return Vec::new() };
        EntryLanguageWords::alternatives(written).iter().map(|a| split_words(a)).collect()
    }

    /// Decimal digits used by Arabic, Hindi, Thai and full-width keyboards. Mapping is limited
    /// to numeric text; names, notes, highlights and the original input keep their spelling.
    pub fn amount_text(&self, written: &str) -> String {
        let Some(local) = self.localized else { return written.to_string() };
        let mut result = String::new();
        for c in text::characters(written) {
            match character::whole_number_value(c) {
                Some(digit) if (0..=9).contains(&digit) && character::is_number(c) => result += &digit.to_string(),
                _ if c == "\u{066B}" => result.push('.'),
                _ if c == "\u{066C}" => result.push(','),
                _ => result.push_str(c),
            }
        }
        for suffix in EntryLanguageWords::alternatives(local.thousand) {
            if lowercased(&result).ends_with(&suffix) {
                let characters = text::characters(&result);
                let keep = characters.len().saturating_sub(text::count(&suffix));
                let number = characters[..keep].concat();
                if !number.is_empty() && text::characters(&number).iter().any(|c| ExpressionLexer::is_digit(c)) {
                    return number + "k";
                }
            }
        }
        result
    }

    pub fn is_thousand(&self, written: &str) -> bool {
        self.localized.is_some_and(|l| EntryLanguageWords::alternatives(l.thousand).iter().any(|a| a == written))
    }
}
