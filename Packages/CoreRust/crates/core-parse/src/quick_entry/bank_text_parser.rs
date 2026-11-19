//! A bank's push or text read into a bank message: first by the formats it knows, then by a
//! scan for the operation word, the money, the card, the balance, the time, the day and the
//! shop. A sentence typed by hand is not a bank's text: without a card or a balance, or with a
//! paragraph of words left over, it is refused.

use core_kit::kit::character;
use core_kit::kit::text;
use core_kit::{AmountE4, CurrencyCode, DateOnly};

use super::bank_dates;
use super::bank_merchants::BankMerchants;
use super::bank_message::{BankBrand, BankMessage, BankOperation};
use super::bank_scan::{BankScan, CardHit, MoneyHit, MoneyLabel, ScanSpan, TimeHit};
use crate::sms_format::{SmsFormatChoices, SmsFormatLibrary, SmsFormatOutcome};

#[derive(Debug, Clone)]
pub struct BankTextParser {
    pub formats: SmsFormatLibrary,
    pub choices: SmsFormatChoices,
    pub sender: Option<String>,
}

impl Default for BankTextParser {
    fn default() -> Self {
        Self::new(SmsFormatLibrary::built_in())
    }
}

struct Phrase {
    words: &'static [&'static str],
    operation: BankOperation,
}

const PHRASES: &[Phrase] = &[
    Phrase {
        words: &["возврат", "отмена покупки", "отмена оплаты", "refund", "reversal", "purchase return"],
        operation: BankOperation::Refund,
    },
    Phrase {
        words: &["выдача наличных", "снятие наличных", "снятие", "cash withdrawal", "withdrawal", "банкомат", "atm"],
        operation: BankOperation::CashWithdrawal,
    },
    Phrase {
        words: &["зарплата", "заработная плата", "аванс", "salary"], operation: BankOperation::Income
    },
    Phrase {
        words: &[
            "перевод от",
            "входящий перевод",
            "получен перевод",
            "поступление",
            "пополнение",
            "зачисление",
            "зачислен",
            "поступил",
            "credited",
            "received",
            "deposit",
            "top up",
            "top-up",
            "topup",
            "incoming transfer",
        ],
        operation: BankOperation::TransferIn,
    },
    Phrase {
        words: &["перевод", "перевел", "отправлен", "исходящий", "transfer", "sent", "сбп"],
        operation: BankOperation::TransferOut,
    },
    Phrase {
        words: &["комиссия", "плата за обслуживание", "плата за", "fee", "commission"],
        operation: BankOperation::Fee,
    },
    Phrase {
        words: &[
            "покупка",
            "оплата",
            "оплачено",
            "списание",
            "платеж",
            "purchase",
            "payment",
            "debit",
            "spent",
            "pos",
            "расход",
        ],
        operation: BankOperation::Purchase,
    },
    // A cashback or interest is money that came only when nothing else was done in the text:
    // «Покупка 1000 ₽. Кэшбэк 10 ₽» is a purchase.
    Phrase {
        words: &["кэшбэк", "кешбэк", "кэшбек", "кешбек", "cashback", "проценты", "начисление процентов", "interest"],
        operation: BankOperation::Income,
    },
];

const SEPARATORS: &[&str] = &[";", "|", "\n", "\u{1}"];
const PREPOSITIONS: &[&str] = &["в", "во", "на", "от", "из", "со", "с", "для", "at", "in", "to", "from", "for", "by"];
const BANK_NAMES: &[&str] = &[
    "сбер",
    "сбербанк",
    "sber",
    "sberbank",
    "втб",
    "vtb",
    "vtbbank",
    "тбанк",
    "тинькофф",
    "тинькоффбанк",
    "tinkoff",
    "tinkoffbank",
    "райффайзен",
    "райффайзенбанк",
    "raiffeisen",
    "raiffeisenbank",
    "альфа",
    "альфабанк",
    "alfa",
    "alfabank",
    "банк",
    "bank",
];
const NOISE: &[&str] = &["rub", "rur", "руб", "р", "usd", "eur", "карта", "счет", "магазин"];

impl BankTextParser {
    pub(crate) const MOST_LEFTOVER_PIECES: usize = 3;
    pub(crate) const LONGEST_TEXT: usize = 4_000;

    pub fn new(formats: SmsFormatLibrary) -> Self {
        BankTextParser { formats, choices: SmsFormatChoices::new(), sender: None }
    }

    pub fn parse(&self, source: &str, today: Option<DateOnly>) -> Option<BankMessage> {
        match self.outcome(source, today) {
            SmsFormatOutcome::Operation(message) => return Some(message),
            SmsFormatOutcome::Informational(_) | SmsFormatOutcome::Ambiguous(_) => return None,
            SmsFormatOutcome::NoFormat => {}
        }
        self.scanned(source, today)
    }

    pub fn outcome(&self, source: &str, today: Option<DateOnly>) -> SmsFormatOutcome {
        self.formats.outcome(source, self.sender.as_deref(), &self.choices, today, &CurrencyCode::rub())
    }

    pub fn scanned(&self, source: &str, today: Option<DateOnly>) -> Option<BankMessage> {
        let scan = BankScan::new(source);
        if scan.count() == 0 || scan.count() > Self::LONGEST_TEXT {
            return None;
        }
        self.read(&scan, source, today, true)
    }

    /// The message with a shop that is one of the owner's own banks taken off: a transfer
    /// between his own accounts names the bank, not a shop.
    pub fn parse_own_banks(&self, source: &str, today: Option<DateOnly>, own_banks: &[String]) -> Option<BankMessage> {
        let mut message = self.parse(source, today)?;
        if let Some(merchant) = &message.merchant {
            let key = crate::auto_entry::AutoEntryNames::key(merchant);
            let banks: Vec<String> =
                own_banks.iter().filter_map(|b| crate::auto_entry::AutoEntryNames::key(b)).collect();
            if let Some(key) = key
                && banks.contains(&key)
            {
                message.merchant = None;
            }
        }
        Some(message)
    }

    fn operation(scan: &BankScan) -> Option<(BankOperation, Vec<ScanSpan>)> {
        let mut found = None;
        let mut spans = Vec::new();
        for group in PHRASES {
            for word in group.words {
                if let Some(span) = scan.find(word) {
                    spans.push(span);
                    found.get_or_insert(group.operation);
                }
            }
        }
        // «Иван И. перевёл(а) вам 3000р»: a transfer that came, not one that left.
        if found == Some(BankOperation::TransferOut) && scan.find("вам").is_some() && scan.find("перевел").is_some()
        {
            found = Some(BankOperation::TransferIn);
        }
        found.map(|f| (f, spans))
    }

    fn read(&self, scan: &BankScan, source: &str, today: Option<DateOnly>, strict: bool) -> Option<BankMessage> {
        let hits = scan.money_hits();
        let cards = scan.card_hits();
        let times = scan.time_hits();
        let balance = hits.iter().find(|h| h.label == Some(MoneyLabel::Balance));
        let mut found = Self::operation(scan);
        if strict {
            found.as_ref()?;
        } else if found.is_none() {
            // A row of a history: no card, no balance, but a signed amount.
            let signed = hits.iter().find(|h| h.sign.is_some() && h.label.is_none())?;
            let operation =
                if signed.sign.as_deref() == Some("+") { BankOperation::Income } else { BankOperation::Purchase };
            found = Some((operation, Vec::new()));
        }
        let (operation, operation_spans) = found?;
        // The amount is the first money that is neither the balance nor a side figure; a text
        // that is about a commission or a cashback has only the side figure to offer.
        let mut amount_hit =
            hits.iter().find(|h| h.label != Some(MoneyLabel::Balance) && h.label != Some(MoneyLabel::Secondary));
        if amount_hit.is_none() && (operation == BankOperation::Fee || operation == BankOperation::Income) {
            amount_hit = hits.iter().find(|h| h.label == Some(MoneyLabel::Secondary));
        }
        let amount = amount_hit.filter(|a| a.money.amount > AmountE4::ZERO)?;
        // The part no sentence typed by hand has.
        if strict && cards.is_empty() && balance.is_none() {
            return None;
        }
        let mut taken = vec![false; scan.count()];
        let take = |taken: &mut Vec<bool>, span: ScanSpan| {
            for flag in taken.iter_mut().take(span.end).skip(span.start) {
                *flag = true;
            }
        };
        for hit in &hits {
            take(&mut taken, hit.span);
            if let Some(label) = hit.label_span {
                take(&mut taken, label);
            }
        }
        cards.iter().for_each(|c| take(&mut taken, c.span));
        times.iter().for_each(|t| take(&mut taken, t.span));
        operation_spans.iter().for_each(|s| take(&mut taken, *s));
        let date = bank_dates::find(scan, &taken, today);
        if let Some(date) = &date {
            take(&mut taken, date.span);
        }
        let (merchant, piece_count) = Self::merchant_text(scan, &taken, amount.span.start);
        // A push has a shop or a person and little else; a text with a paragraph of words left
        // over is a message somebody wrote, with a push pasted into it.
        if strict && piece_count > Self::MOST_LEFTOVER_PIECES {
            return None;
        }
        let card = cards.first();
        let mut message = BankMessage::new(operation, amount.money.clone());
        message.bank = Self::brand(scan, &hits, &cards, &times);
        message.merchant = merchant;
        message.card_last4 = card.map(|c| c.last4.clone());
        message.is_account_digits = card.is_some_and(|c| c.is_account);
        message.balance = balance.map(|b| b.money.clone());
        message.time = times.first().map(|t| t.time);
        message.day = date.map(|d| d.day);
        message.source = text::trimmed(source).to_string();
        Some(message)
    }

    /// A row of a history copied from the bank's app: no card or balance needed, a signed amount
    /// is enough.
    pub fn read_history_row(&self, source: &str, today: Option<DateOnly>) -> Option<BankMessage> {
        let scan = BankScan::new(source);
        if scan.count() == 0 || scan.count() > Self::LONGEST_TEXT {
            return None;
        }
        self.read(&scan, source, today, false)
    }

    // MARK: - Shop

    fn merchant_text(scan: &BankScan, taken: &[bool], amount_start: usize) -> (Option<String>, usize) {
        let mut pieces: Vec<(usize, String)> = Vec::new();
        let mut current: Vec<&str> = Vec::new();
        let mut start = 0;
        let flush = |current: &mut Vec<&str>, start: usize, keeping_dot: bool, pieces: &mut Vec<(usize, String)>| {
            let mut tidied = Self::tidy(&current.concat());
            if keeping_dot {
                tidied.push('.');
            }
            if text::characters(&tidied).iter().any(|c| character::is_letter(c)) {
                pieces.push((start, tidied));
            }
            current.clear();
        };
        for (index, &is_taken) in taken.iter().enumerate() {
            let here = scan.chars[index].as_str();
            let stops_here = is_taken
                || SEPARATORS.contains(&here)
                || (here == "." && (index + 1 == scan.count() || scan.chars[index + 1] == " "));
            if stops_here {
                // A full stop that ends «Иван И.» stays with the name.
                let initial = !is_taken
                    && here == "."
                    && current.last().is_some_and(|c| character::is_uppercase(c))
                    && current.len() >= 2
                    && current[current.len() - 2] == " ";
                flush(&mut current, start, initial, &mut pieces);
                continue;
            }
            if current.is_empty() {
                start = index;
            }
            current.push(here);
        }
        flush(&mut current, start, false, &mut pieces);
        let usable: Vec<(usize, String)> = pieces
            .into_iter()
            .filter_map(|(start, piece)| Self::without_preposition(&piece).map(|t| (start, t)))
            .collect();
        let chosen = usable.iter().find(|(s, _)| *s > amount_start).or(usable.first());
        let Some((_, raw)) = chosen else { return (None, usable.len()) };
        (BankMerchants::cleaned(raw), usable.len())
    }

    fn tidy(source: &str) -> String {
        let mut value = source.trim_matches(|c: char| " ,.:-–—()\"'«»•·*".contains(c)).to_string();
        while value.contains("  ") {
            value = value.replace("  ", " ");
        }
        value
    }

    fn without_preposition(source: &str) -> Option<String> {
        let mut words: Vec<&str> = source.split(' ').filter(|w| !w.is_empty()).collect();
        while words.first().is_some_and(|w| PREPOSITIONS.contains(&text::lowercased(w).as_str())) {
            words.remove(0);
        }
        while words.len() > 1 && words.first().is_some_and(|w| NOISE.contains(&text::lowercased(w).as_str())) {
            words.remove(0);
        }
        let joined = words.join(" ");
        let has_letter = text::characters(&joined).iter().any(|c| character::is_letter(c));
        if !has_letter
            || NOISE.contains(&text::lowercased(&joined).as_str())
            || BANK_NAMES.contains(&BankMerchants::squeezed(&joined).as_str())
        {
            return None;
        }
        Some(joined)
    }

    // MARK: - Bank

    fn brand(scan: &BankScan, hits: &[MoneyHit], cards: &[CardHit], times: &[TimeHit]) -> BankBrand {
        let named: &[(BankBrand, &[&str])] = &[
            (BankBrand::Sber, &["сбер", "sber"]),
            (BankBrand::Tbank, &["т-банк", "тбанк", "тинькофф", "tinkoff", "t-bank"]),
            (BankBrand::Vtb, &["втб", "vtb"]),
            (BankBrand::Raiffeisen, &["райффайзен", "raiffeisen", "raiff"]),
            (BankBrand::Alfa, &["альфа", "alfa"]),
        ];
        for (brand, names) in named {
            if names.iter().any(|n| scan.find(n).is_some()) {
                return *brand;
            }
        }
        // Sber: «MIR-3230 12:45 Покупка 1250р …» — the card and the time first, rubles as «р».
        if let (Some(card), Some(time)) = (cards.first(), times.first())
            && card.span.start <= 1
            && time.span.start as isize - card.span.end as isize <= 2
        {
            return BankBrand::Sber;
        }
        if let Some(first) = hits.first()
            && scan.chars[first.span.end - 1] == "р"
            && first.span.end >= 2
            && scan.digit(first.span.end - 2)
        {
            return BankBrand::Sber;
        }
        // T-Bank: the operation, a comma, then the card or the account: «Покупка, карта *3230. …»
        if let Some(comma) = scan.chars.iter().position(|c| c == ",")
            && let Some(word) = scan.find("карта").or_else(|| scan.find("счет")).or_else(|| scan.find("счёт"))
            && word.start == comma + 2
            && hits.iter().any(|h| scan.chars[h.span.end - 1] == "₽")
        {
            return BankBrand::Tbank;
        }
        // VTB: the card leads the text: «Карта *3230: Покупка 1250.00 RUR, …»
        if cards.first().is_some_and(|c| c.span.start == 0) {
            return BankBrand::Vtb;
        }
        if scan.find("сумма").is_some() || scan.find("amount").is_some() {
            return BankBrand::Raiffeisen;
        }
        if hits.iter().any(|h| h.span.end >= 3 && scan.low_string(h.span.end - 3, h.span.end) == "rur") {
            return BankBrand::Alfa;
        }
        BankBrand::Unknown
    }
}
