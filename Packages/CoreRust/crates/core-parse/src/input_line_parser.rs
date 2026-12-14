//! Reads one line of the entry field. English and Russian are understood at the same time and
//! independently of the interface language; `language` adds the selected language's entry words
//! while keeping the bilingual vocabulary available.
//!
//! Ambiguity is resolved by a fixed order of passes; every pass only sees the words no earlier
//! pass has claimed, and a claimed word can never reappear in the note:
//!
//!  1. **kind** — a leading "+" or a kind word; the longest phrase wins, so "возврат денег" is a
//!     reimbursement while a bare "возврат" is a refund; "аванс" is income unless «за» names a
//!     job it pays for; a kind word inside a longer known name is left to the name;
//!  2. **goal** and **debt** — only behind their marker ("цель" / "goal", "долг" / "loan");
//!  3. **for whom** — "для <имя>" / "for <name>", then the standalone words; money back also
//!     reads "от <имя>" / "from <name>";
//!  4. **place** behind "в" / "at" — unless a known event or payment method stands there, or a
//!     time —, then known places, events and payment methods anywhere in the line; a card names
//!     its account as well;
//!  5. **currency** — a word, a code or a symbol, including the forms glued to the number;
//!  6. **date** — keywords, ISO, `12.09.2026` and `12.09`, in a year no more than twenty years
//!     ahead of today and less than eighty back; a day the calendar does not have is taken as
//!     the date all the same and reported (`date_problem`);
//!  7. **amount** — the price, including formulas and spelled-out cardinals. Skip identifiers,
//!     phones, card tails, times, percentages, counts and ancillary charges. Currency-marked
//!     candidates win; otherwise the first remaining number wins;
//!  8. **note** — everything left, joined by single spaces.
//!
//! Between 4's marked place and its known names stands the **transfer** between accounts, and
//! after it **whom an expense was paid for**: «за машу», «угостил машу», «пополам с машей».
//!
//! A name read behind its marker keeps the marker in its token — «для мамы», «в Пятёрочке» — so
//! an operation that has no such field can give the very words back to its note.

use std::collections::BTreeSet;
use std::ops::Range;

use core_kit::kit::currency_catalog::CurrencyCatalog;
use core_kit::kit::starter_language::StarterLanguage;
use core_kit::kit::{character, text};
use core_kit::model::{
    AmountProblem, CardEntry, DateProblem, Entry, ParsedInput, ParsedRole, ParsedToken, ParserVocabulary,
    PayingForReading, TransactionKind, TransferReading, Way,
};
use core_kit::{CalendarContext, CoreError, CurrencyCode, DateOnly, Decimal, MonthKey, TimeOfDay, Uuid};

use crate::entry_language::EntryLexicon;
use crate::expression::{ExpressionEvaluator, ExpressionLexer, TokenKind};
use crate::lexicon::{LEXICON, currency_symbol};
use crate::reading::{CashbackReading, InputLineReading, TermReading, TermUnit};
use crate::text_normalizer::{InputWord, TextNormalizer, lowercased, uppercased};

fn has_digit(written: &str) -> bool {
    text::characters(written).iter().any(|c| ExpressionLexer::is_digit(c))
}

fn first_character(written: &str) -> Option<&str> {
    text::characters(written).first().copied()
}

/// Reads one line of the entry field.
#[derive(Debug, Clone)]
pub struct InputLineParser {
    vocabulary: ParserVocabulary,
    calendar: CalendarContext,
    /// The owner's own currencies: their codes and symbols are read too.
    catalog: CurrencyCatalog,
    lexicon: EntryLexicon,
}

impl InputLineParser {
    pub fn new(
        vocabulary: ParserVocabulary,
        calendar: CalendarContext,
        catalog: CurrencyCatalog,
        language: &str,
    ) -> Self {
        InputLineParser {
            vocabulary,
            calendar,
            catalog,
            lexicon: EntryLexicon::new(StarterLanguage::from_identifier(language)),
        }
    }

    /// The parser of the bilingual line with no currencies of the owner's own.
    pub fn bilingual(vocabulary: ParserVocabulary, calendar: CalendarContext) -> Self {
        Self::new(vocabulary, calendar, CurrencyCatalog::empty(), "en")
    }

    fn session(&self, line: &str, today: DateOnly, kind: Option<TransactionKind>) -> ParseSession<'_> {
        ParseSession {
            words: InputWord::localized_split(line, &self.lexicon, &self.vocabulary),
            vocabulary: &self.vocabulary,
            calendar: &self.calendar,
            today,
            result: ParsedInput::default(),
            claims: Vec::new(),
            panel_kind: kind,
            time_of_day: None,
            time_problem: None,
            time_phrase: None,
            cashback: None,
            cashback_phrase: None,
            catalog: &self.catalog,
            lexicon: &self.lexicon,
            self_employed: false,
            warranty: None,
            warranty_phrase: None,
            return_term: None,
            return_phrase: None,
            discount: None,
            discount_phrase: None,
        }
    }

    /// `kind` is the kind the operation already has — chosen in the panel — for a line that
    /// names none: money back chosen there reads «от Ани» as whom it came from.
    pub fn parse(&self, line: &str, today: DateOnly, kind: Option<TransactionKind>) -> ParsedInput {
        let mut session = self.session(line, today, kind);
        session.run(false);
        session.finish()
    }

    /// Reads the line as `parse` does and, besides, the time of day, the cashback, the terms and
    /// the discount: «груша вчера в 18:09 325 кэшбек 9.76» costs 325, yesterday at 18:09, with
    /// 9.76 of cashback, and its note is «груша».
    pub fn read(&self, line: &str, today: DateOnly, kind: Option<TransactionKind>) -> InputLineReading {
        let mut session = self.session(line, today, kind);
        session.run(true);
        let parsed = session.finish();
        InputLineReading {
            parsed,
            time_of_day: session.time_of_day,
            time_problem: session.time_problem,
            time_phrase: session.time_phrase,
            cashback: session.cashback,
            cashback_phrase: session.cashback_phrase,
            self_employed: session.self_employed,
            warranty: session.warranty,
            warranty_phrase: session.warranty_phrase,
            return_term: session.return_term,
            return_phrase: session.return_phrase,
            discount: session.discount,
            discount_phrase: session.discount_phrase,
        }
    }
}

#[derive(Debug, Clone)]
struct Claim {
    role: ParsedRole,
    text: String,
    start: usize,
}

/// A card the line names, with the account it belongs to. Two live cards of one account spelled
/// alike name the account alone (`card` none); spelled alike on two accounts, they name nothing.
#[derive(Debug, Clone)]
struct CardReading {
    card: Option<Uuid>,
    account_id: Uuid,
    range: Range<usize>,
}

enum ClockReading {
    Time(TimeOfDay),
    /// Shaped as a time, but no clock shows it.
    Impossible,
}

/// What a word written as a date says: the day, or why the calendar has no such day.
enum DateReading {
    Day(DateOnly),
    Problem(DateProblem),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Side {
    account: Uuid,
    card: Option<Uuid>,
    start: usize,
    end: usize,
    marker: Option<usize>,
}

/// Mutable state of one `parse` call.
struct ParseSession<'a> {
    words: Vec<InputWord>,
    vocabulary: &'a ParserVocabulary,
    calendar: &'a CalendarContext,
    today: DateOnly,
    result: ParsedInput,
    claims: Vec<Claim>,
    /// The kind the operation already has, for a line that names none.
    panel_kind: Option<TransactionKind>,
    time_of_day: Option<TimeOfDay>,
    time_problem: Option<String>,
    time_phrase: Option<String>,
    cashback: Option<CashbackReading>,
    cashback_phrase: Option<String>,
    catalog: &'a CurrencyCatalog,
    lexicon: &'a EntryLexicon,
    self_employed: bool,
    warranty: Option<TermReading>,
    warranty_phrase: Option<String>,
    return_term: Option<TermReading>,
    return_phrase: Option<String>,
    discount: Option<Decimal>,
    discount_phrase: Option<String>,
}

impl<'a> ParseSession<'a> {
    /// Every pass in its order. The time and the cashback are read only for `read`, after the
    /// known names and before the currency, the date and the amount.
    fn run(&mut self, reading_time_and_cashback: bool) {
        // Before the kind: «возврат 14д» is a term, while «возврат» alone is a refund.
        if reading_time_and_cashback {
            self.read_terms();
        }
        self.read_kind();
        self.read_self_employed();
        self.read_goal_and_debt();
        self.read_future_return();
        self.read_people();
        self.read_weekday();
        self.read_marked_place();
        self.read_transfer();
        self.read_without_card();
        self.read_paying_for();
        self.read_known_names();
        if reading_time_and_cashback {
            self.read_time();
            self.read_cashback();
            self.read_discount();
        }
        self.read_currency();
        self.read_date();
        self.read_amount();
    }

    // Claims

    fn claim(&mut self, range: Range<usize>, role: Option<ParsedRole>, written: Option<String>) {
        if range.is_empty() || range.end > self.words.len() {
            return;
        }
        if let Some(role) = role {
            let body = written.unwrap_or_else(|| self.marked(range.clone()));
            self.claims.push(Claim { role, text: body, start: self.words[range.start].start });
        }
        for index in range {
            self.words[index].claimed = true;
        }
    }

    fn claim_one(&mut self, index: usize, role: Option<ParsedRole>, written: Option<String>) {
        self.claim(index..index + 1, role, written);
    }

    fn names_kind(&self) -> bool {
        self.claims.iter().any(|c| c.role == ParsedRole::Kind)
    }

    // Dictionary matching

    fn matches(&self, parts: &[String], index: usize, loose: bool) -> bool {
        if parts.is_empty() || index + parts.len() > self.words.len() {
            return false;
        }
        parts.iter().enumerate().all(|(offset, part)| {
            let word = &self.words[index + offset];
            // Behind a marker every word of a name is declined, not only a one-word name's.
            !word.claimed
                && if loose { TextNormalizer::loosely_equal(&word.normalized, part) } else { word.normalized == *part }
        })
    }

    /// Longest spelling of any entry that starts exactly at `index`.
    fn best_match<'e>(
        &self,
        entries: impl IntoIterator<Item = &'e Entry>,
        index: usize,
        loose: bool,
    ) -> Option<(&'e Entry, Range<usize>)> {
        let mut best: Option<(&'e Entry, Range<usize>)> = None;
        for entry in entries {
            for spelling in entry.spellings() {
                let parts: Vec<String> =
                    spelling.split(' ').filter(|p| !p.is_empty()).map(TextNormalizer::normalized).collect();
                if !self.matches(&parts, index, loose) {
                    continue;
                }
                if best.as_ref().is_none_or(|(_, range)| parts.len() > range.len()) {
                    best = Some((entry, index..index + parts.len()));
                }
            }
        }
        best
    }

    /// A dictionary name behind the marker. A name that itself begins with the article
    /// ("The Ritz") is tried first, as written; then the name after the article.
    fn best_match_behind<'e>(
        &self,
        entries: &'e [Entry],
        marker: usize,
        start: usize,
    ) -> Option<(&'e Entry, Range<usize>)> {
        if start > marker + 1
            && let Some(whole) = self.best_match(entries, marker + 1, true)
        {
            return Some(whole);
        }
        self.best_match(entries, start, true)
    }

    fn card_entries(&self) -> Vec<&'a Entry> {
        self.vocabulary.cards.iter().map(|c| &c.entry).collect()
    }

    // Passes

    fn read_kind(&mut self) {
        if let Some(first) = self.words.first().cloned()
            && first_character(&first.amount_text) == Some("+")
            && !self.non_price_numbers().contains(&0)
        {
            self.result.kind = TransactionKind::Income;
            if first.amount_text == "+" {
                self.claim_one(0, Some(ParsedRole::Kind), Some(first.original.clone()));
            } else {
                self.claims.push(Claim { role: ParsedRole::Kind, text: "+".into(), start: first.start });
                // Glued to a word, the sign is read and the word is what stands behind it:
                // «+кэшбэк» leaves «кэшбэк» in the note. A number keeps its sign.
                if !self.is_amountish(&first)
                    && let Some(sign) = first.original.find('+')
                {
                    let mut rest = first.original.clone();
                    rest.remove(sign);
                    self.words[0] = InputWord::new(&rest, first.start + 1);
                }
            }
        }
        let lexicon = self.lexicon;
        for phrase in &lexicon.kind_phrases {
            for index in 0..self.words.len() {
                if !self.matches(&phrase.words, index, false) {
                    continue;
                }
                if phrase.words.len() == 1
                    && LEXICON.russian_advance_words.contains(&phrase.words[0])
                    && self.pays_for_a_job(index + 1)
                {
                    continue;
                }
                if self.is_inside_a_longer_name(index..index + phrase.words.len()) {
                    continue;
                }
                self.result.kind = phrase.meaning;
                self.claim(index..index + phrase.words.len(), Some(ParsedRole::Kind), None);
                return;
            }
        }
    }

    fn read_future_return(&mut self) {
        for index in 0..self.words.len() {
            if self.words[index].claimed
                || !["вернет", "вернут"].contains(&self.words[index].normalized.as_str())
                || self.is_inside_a_longer_name(index..index + 1)
            {
                continue;
            }
            let sender = (0..index)
                .find_map(|start| {
                    self.best_match(&self.vocabulary.people, start, true).filter(|(_, range)| range.end == index)
                })
                .or_else(|| self.best_match(&self.vocabulary.people, index + 1, true));
            if let Some((person, range)) = sender {
                self.result.person_id = Some(person.id);
                self.result.for_whom = Some(core_kit::model::ForWhom::Other);
                self.result.kind = TransactionKind::Reimbursement;
                self.claim(range, Some(ParsedRole::Person), None);
                self.claim_one(index, Some(ParsedRole::Kind), None);
                for marker in index + 1..self.words.len() {
                    if !self.words[marker].claimed && ["за", "for"].contains(&self.words[marker].normalized.as_str())
                    {
                        self.claim_one(marker, None, None);
                        break;
                    }
                }
            }
        }
    }

    fn read_weekday(&mut self) {
        let russian = ["понедельник", "вторник", "среду", "четверг", "пятницу", "субботу", "воскресенье"];
        let english = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
        for index in 0..self.words.len() {
            if self.words[index].claimed || self.is_inside_a_longer_name(index..index + 1) {
                continue;
            }
            let word = &self.words[index].normalized;
            let ru = russian.iter().position(|w| *w == word);
            let Some(day) = ru.or_else(|| english.iter().position(|w| *w == word)) else {
                continue;
            };
            let mut start = index;
            let mut last = false;
            if start > 0 && !self.words[start - 1].claimed {
                let before = self.words[start - 1].normalized.as_str();
                if ["прошлую", "прошлый", "прошлое", "last"].contains(&before) {
                    last = true;
                    start -= 1;
                } else if ["эту", "этот", "это"].contains(&before) {
                    start -= 1;
                }
            }
            if start > 0
                && !self.words[start - 1].claimed
                && ["в", "во", "on"].contains(&self.words[start - 1].normalized.as_str())
            {
                start -= 1;
            }
            if ru.is_some() && !["в", "во"].contains(&self.words[start].normalized.as_str()) {
                continue;
            }
            let back = (self.calendar.weekday_index(self.today) - (day as i64 + 1) + 7) % 7;
            self.result.date = Some(self.calendar.adding_days(-back - if last { 7 } else { 0 }, self.today));
            self.claim(start..index + 1, Some(ParsedRole::Date), None);
            return;
        }
    }

    /// «смз 15000»: income of the self-employed. Read after the kind, and only while the line
    /// names income or no kind at all. A word inside a longer known name belongs to the name.
    fn read_self_employed(&mut self) {
        if self.result.kind != TransactionKind::Expense && self.result.kind != TransactionKind::Income {
            return;
        }
        if self.result.kind == TransactionKind::Expense && self.names_kind() {
            return;
        }
        let Some(index) = (0..self.words.len())
            .find(|i| !self.words[*i].claimed && LEXICON.self_employed_words.contains(&self.words[*i].normalized))
        else {
            return;
        };
        if self.is_inside_a_longer_name(index..index + 1) {
            return;
        }
        self.result.kind = TransactionKind::Income;
        self.self_employed = true;
        self.claim_one(index, Some(ParsedRole::Kind), None);
    }

    /// «со счёта», «счётом», "from account": the money leaves the account itself, not its card.
    /// Not in a transfer, and not inside a longer name the dictionaries know.
    fn read_without_card(&mut self) {
        if self.result.transfer.is_some() {
            return;
        }
        for phrase in &LEXICON.without_card_phrases {
            for index in 0..self.words.len() {
                if !self.matches(phrase, index, false) {
                    continue;
                }
                let range = index..index + phrase.len();
                if self.is_inside_a_longer_name(range.clone()) {
                    continue;
                }
                self.result.without_card = true;
                self.claim(range, Some(ParsedRole::PaymentMethod), None);
                return;
            }
        }
    }

    /// A kind word that is part of a longer name the dictionaries know belongs to the name.
    fn is_inside_a_longer_name(&self, range: Range<usize>) -> bool {
        let vocabulary = self.vocabulary;
        let cards = self.card_entries();
        let lists: [Vec<&Entry>; 7] = [
            vocabulary.places.iter().collect(),
            vocabulary.events.iter().collect(),
            vocabulary.payment_methods.iter().collect(),
            vocabulary.goals.iter().collect(),
            vocabulary.debts.iter().collect(),
            vocabulary.people.iter().collect(),
            cards,
        ];
        // Only a name that can reach the phrase is looked up.
        let longest = lists
            .iter()
            .flatten()
            .flat_map(|e| e.spellings())
            .map(|s| s.split(' ').filter(|p| !p.is_empty()).count())
            .max()
            .unwrap_or(0);
        if longest <= range.len() {
            return false;
        }
        let first = range.end.saturating_sub(longest);
        for start in first..=range.start {
            for entries in &lists {
                let Some((_, found)) = self.best_match(entries.iter().copied(), start, false) else { continue };
                if found.end >= range.end && found.len() > range.len() {
                    return true;
                }
            }
        }
        false
    }

    /// «за» and what it pays for behind an advance: «аванс за ремонт» is a prepayment. A month
    /// or a number there keeps it the salary's.
    fn pays_for_a_job(&self, index: usize) -> bool {
        if index >= self.words.len()
            || self.words[index].claimed
            || self.words[index].normalized != LEXICON.russian_advance_marker
        {
            return false;
        }
        let mut next = index + 1;
        if next < self.words.len() && LEXICON.determiners.contains(&self.words[next].normalized) {
            next += 1;
        }
        if next >= self.words.len() || self.words[next].normalized.is_empty() || self.is_amountish(&self.words[next]) {
            return false;
        }
        !LEXICON.russian_salary_periods.contains(&self.words[next].normalized)
    }

    fn read_goal_and_debt(&mut self) {
        let vocabulary = self.vocabulary;
        let goal_phrases = self.lexicon.goal_phrases();
        let debt_phrases = self.lexicon.debt_phrases();
        self.result.goal_id =
            self.read_marked(&LEXICON.goal_markers, &goal_phrases, &vocabulary.goals, ParsedRole::Goal);
        self.result.debt_id =
            self.read_marked(&LEXICON.debt_markers, &debt_phrases, &vocabulary.debts, ParsedRole::Debt);
    }

    /// A goal or a debt: the marker word plus the name. The name usually follows the marker, but
    /// "Ипотека 30000 кредит" also works — and a name that is itself the marker is matched on
    /// the marker word.
    fn read_marked(
        &mut self,
        markers: &std::collections::HashSet<String>,
        phrases: &[Vec<String>],
        entries: &'a [Entry],
        role: ParsedRole,
    ) -> Option<Uuid> {
        if entries.is_empty() {
            return None;
        }
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let count = phrases
                .iter()
                .find(|p| self.matches(p, index, false))
                .map(|p| p.len())
                .unwrap_or(usize::from(markers.contains(&self.words[index].normalized)));
            if count == 0 {
                continue;
            }
            if let Some((entry, found)) = self.best_match(entries, index + count, true) {
                let phrase = index..found.end;
                let shown = self.marked(phrase.clone());
                self.claim(phrase, Some(role), Some(shown));
                return Some(entry.id);
            }
            for other in 0..self.words.len() {
                if self.words[other].claimed {
                    continue;
                }
                let Some((entry, found)) = self.best_match(entries, other, false) else { continue };
                if !found.contains(&index) {
                    self.claim(index..index + count, None, None);
                }
                self.claim(found, Some(role), None);
                return Some(entry.id);
            }
        }
        None
    }

    /// Where the name behind the marker at `marker` starts: the next word, or the one after it
    /// when the next word is a possessive or an article. `None` when nothing readable is left.
    fn name_start(&self, marker: usize) -> Option<usize> {
        let mut next = marker + 1;
        if next < self.words.len()
            && !self.words[next].claimed
            && LEXICON.determiners.contains(&self.words[next].normalized)
        {
            next += 1;
        }
        if next >= self.words.len() || self.words[next].claimed || self.words[next].normalized.is_empty() {
            return None;
        }
        Some(next)
    }

    /// The words of a marker and the name behind it, as typed: «для моей мамы», «в Пятёрочке».
    fn marked(&self, range: Range<usize>) -> String {
        self.words[range].iter().map(|w| w.original.as_str()).collect::<Vec<_>>().join(" ")
    }

    fn read_people(&mut self) {
        // Money back names whom it came from — «от Ани», "from Anya" — as well as «для Ани».
        let is_money_back = self.result.kind == TransactionKind::Reimbursement
            || (!self.names_kind() && self.panel_kind == Some(TransactionKind::Reimbursement));
        let vocabulary = self.vocabulary;
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let normalized = &self.words[index].normalized;
            let is_marker = LEXICON.person_markers.contains(normalized)
                || (is_money_back && LEXICON.from_markers.contains(normalized));
            if !is_marker || self.is_inside_a_known_name(index) {
                continue;
            }
            let Some(next) = self.name_start(index) else { continue };
            if let Some(for_whom) = LEXICON.for_whom_words.get(&self.words[next].normalized) {
                self.result.for_whom = Some(*for_whom);
                let shown = self.marked(index..next + 1);
                self.claim(index..next + 1, Some(ParsedRole::ForWhom), Some(shown));
                break;
            }
            if let Some((entry, found)) = self.best_match_behind(&vocabulary.people, index, next) {
                self.result.person_id = Some(entry.id);
                self.result.for_whom = self.result.for_whom.or(Some(core_kit::model::ForWhom::Other));
                let phrase = index..found.end;
                let shown = self.marked(phrase.clone());
                self.claim(phrase, Some(ParsedRole::Person), Some(shown));
                break;
            }
            // A number, a currency, a time or a name the dictionary knows as something else is
            // not a new person.
            let word = &self.words[next];
            if self.is_amountish(word)
                || self.currency_affix(&word.amount_text).is_some()
                || LEXICON.time_words.contains(&word.normalized)
                || self.knows_other_name(index, next)
            {
                continue;
            }
            // "для семьи", "для мамы": behind a marker the word is declined.
            if let Some(for_whom) = LEXICON.declined_for_whom_words.get(&self.words[next].normalized) {
                self.result.for_whom = Some(*for_whom);
                let shown = self.marked(index..next + 1);
                self.claim(index..next + 1, Some(ParsedRole::ForWhom), Some(shown));
                break;
            }
            let name = TextNormalizer::trimming_edge_punctuation(&self.words[next].original);
            self.result.unknown_person_phrase = Some(self.phrase(index, next, &name));
            self.result.unknown_person_name = Some(name);
            self.result.for_whom = self.result.for_whom.or(Some(core_kit::model::ForWhom::Other));
            let shown = self.marked(index..next + 1);
            self.claim(index..next + 1, Some(ParsedRole::Person), Some(shown));
            break;
        }
        if self.result.for_whom.is_some() {
            return;
        }
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let Some(for_whom) = LEXICON.for_whom_words.get(&self.words[index].normalized) else { continue };
            self.result.for_whom = Some(*for_whom);
            let shown = self.words[index].original.clone();
            self.claim_one(index, Some(ParsedRole::ForWhom), Some(shown));
            return;
        }
    }

    /// The words from the marker to an unknown name, as typed: «для Пети», «at the Ritz».
    fn phrase(&self, marker: usize, start: usize, name: &str) -> String {
        let mut parts: Vec<&str> = self.words[marker..start].iter().map(|w| w.original.as_str()).collect();
        parts.push(name);
        parts.join(" ")
    }

    /// The word at `index` is inside the name of a known account, card, place or event that
    /// starts before it — «для» of «Карта для поездок» — and marks nobody.
    fn is_inside_a_known_name(&self, index: usize) -> bool {
        let vocabulary = self.vocabulary;
        let entries: Vec<&Entry> = vocabulary
            .payment_methods
            .iter()
            .chain(vocabulary.cards.iter().map(|c| &c.entry))
            .chain(&vocabulary.places)
            .chain(&vocabulary.events)
            .collect();
        (0..index).any(|start| {
            !self.words[start].claimed
                && [false, true].iter().any(|loose| {
                    self.best_match(entries.iter().copied(), start, *loose).is_some_and(|(_, r)| r.contains(&index))
                })
        })
    }

    /// A known place, event, payment method or card starts behind the marker.
    fn knows_other_name(&self, marker: usize, start: usize) -> bool {
        let vocabulary = self.vocabulary;
        self.best_match_behind(&vocabulary.places, marker, start).is_some()
            || self.best_match_behind(&vocabulary.events, marker, start).is_some()
            || self.best_match_behind(&vocabulary.payment_methods, marker, start).is_some()
            || self.card_behind(marker, start).is_some()
    }

    /// The card entries behind a marker, as `best_match_behind` reads any other list.
    fn card_behind(&self, marker: usize, start: usize) -> Option<Range<usize>> {
        let cards = self.card_entries();
        if start > marker + 1
            && let Some((_, whole)) = self.best_match(cards.iter().copied(), marker + 1, true)
        {
            return Some(whole);
        }
        self.best_match(cards.iter().copied(), start, true).map(|(_, r)| r)
    }

    fn read_marked_place(&mut self) {
        let vocabulary = self.vocabulary;
        for index in 0..self.words.len() {
            if self.words[index].claimed || !LEXICON.place_markers.contains(&self.words[index].normalized) {
                continue;
            }
            let Some(next) = self.name_start(index) else { continue };
            if let Some((entry, found)) = self.best_match_behind(&vocabulary.places, index, next) {
                self.result.place_id = Some(entry.id);
                let phrase = index..found.end;
                let shown = self.marked(phrase.clone());
                self.claim(phrase, Some(ParsedRole::Place), Some(shown));
                return;
            }
            // "в День рождения", "in cash": the marker is a plain preposition in front of a known
            // event or payment method, which takes the marker with it.
            if self.read_marked_name(index, next) {
                continue;
            }
            // An unknown place, but only if the next word is not something else we can read,
            // nor a time.
            let word = &self.words[next];
            if self.is_amountish(word)
                || self.currency_affix(&word.amount_text).is_some()
                || LEXICON.for_whom_words.contains_key(&word.normalized)
                || self.date_reading(&word.normalized, &word.original, false).is_some()
                || self.lexicon.date_phrases.iter().any(|p| self.matches(&p.words, next, false))
                || LEXICON.time_words.contains(&word.normalized)
                || is_clock_time(&word.normalized)
            {
                continue;
            }
            let name = TextNormalizer::trimming_edge_punctuation(&self.words[next].original);
            self.result.unknown_place_phrase = Some(self.phrase(index, next, &name));
            self.result.unknown_place_name = Some(name);
            let shown = self.marked(index..next + 1);
            self.claim(index..next + 1, Some(ParsedRole::Place), Some(shown));
            return;
        }
    }

    /// A known event, payment method or card behind the place marker at `marker`: the longer
    /// spelling wins, on equal length the event, then the account.
    fn read_marked_name(&mut self, marker: usize, start: usize) -> bool {
        let vocabulary = self.vocabulary;
        let mut winner: Option<(ParsedRole, Uuid, Range<usize>)> = None;
        if self.result.event_id.is_none()
            && let Some((entry, found)) = self.best_match_behind(&vocabulary.events, marker, start)
        {
            winner = Some((ParsedRole::Event, entry.id, found));
        }
        if self.result.payment_method_id.is_none()
            && let Some((entry, found)) = self.best_match_behind(&vocabulary.payment_methods, marker, start)
            && found.len() > winner.as_ref().map_or(0, |w| w.2.len())
        {
            winner = Some((ParsedRole::PaymentMethod, entry.id, found));
        }
        let card = self
            .card_reading_behind(marker, start)
            .filter(|found| found.range.len() > winner.as_ref().map_or(0, |w| w.2.len()));
        if let Some(card) = card {
            let end = card.range.end;
            self.take(&card);
            let shown = self.marked(marker..end);
            self.claim(marker..end, Some(ParsedRole::PaymentMethod), Some(shown));
            return true;
        }
        let Some((role, id, found)) = winner else { return false };
        if role == ParsedRole::Event {
            self.result.event_id = Some(id);
        } else {
            self.result.payment_method_id = Some(id);
        }
        let shown = self.marked(marker..found.end);
        self.claim(marker..found.end, Some(role), Some(shown));
        true
    }

    /// The card whose longest spelling starts at `index`, while none is read yet and the line
    /// names no other account than the card's.
    fn card_reading(&self, index: usize, loose: bool) -> Option<CardReading> {
        if self.result.card_id.is_some() || self.vocabulary.cards.is_empty() {
            return None;
        }
        let mut length = 0;
        let mut found: Vec<&CardEntry> = Vec::new();
        for card in &self.vocabulary.cards {
            let Some((_, matched)) = self.best_match(std::iter::once(&card.entry), index, loose) else { continue };
            if matched.len() > length {
                length = matched.len();
                found = vec![card];
            } else if matched.len() == length && !found.contains(&card) {
                found.push(card);
            }
        }
        let first = *found.first()?;
        let accounts: BTreeSet<Uuid> = found.iter().map(|c| c.account_id).collect();
        if accounts.len() != 1 {
            return None;
        }
        if self.result.payment_method_id.is_some_and(|account| account != first.account_id) {
            return None;
        }
        let distinct: BTreeSet<Uuid> = found.iter().map(|c| c.entry.id).collect();
        Some(CardReading {
            card: (distinct.len() == 1).then_some(first.entry.id),
            account_id: first.account_id,
            range: index..index + length,
        })
    }

    /// The same behind a marker: a name that begins with the article is tried as written first.
    fn card_reading_behind(&self, marker: usize, start: usize) -> Option<CardReading> {
        if start > marker + 1
            && let Some(whole) = self.card_reading(marker + 1, true)
        {
            return Some(whole);
        }
        self.card_reading(start, true)
    }

    /// A card read: it names its account too.
    fn take(&mut self, card: &CardReading) {
        self.result.card_id = card.card;
        self.result.payment_method_id = Some(card.account_id);
    }

    /// A transfer between accounts. Runs after the people, so a person the dictionary knows
    /// keeps the line an operation, and before the known names, so both accounts are read here.
    fn read_transfer(&mut self) {
        let lexicon = self.lexicon;
        let vocabulary = self.vocabulary;
        let Some(word) =
            (0..self.words.len()).find(|i| lexicon.transfer_phrases.iter().any(|p| self.matches(p, *i, false)))
        else {
            return;
        };
        if self.result.person_id.is_some()
            || self.result.unknown_person_name.is_some()
            || self.result.goal_id.is_some()
            || self.result.debt_id.is_some()
            || self.names_kind()
        {
            return;
        }
        let transfer_count =
            lexicon.transfer_phrases.iter().find(|p| self.matches(p, word, false)).map(|p| p.len()).unwrap_or(1);
        let transfer_range = word..word + transfer_count;
        let is_marker = |w: &str| lexicon.transfer_from_markers.contains(w) || lexicon.transfer_to_markers.contains(w);
        let mut sides: Vec<Side> = Vec::new();
        // Every word that named an account, the same one twice included.
        let mut named: BTreeSet<usize> = BTreeSet::new();
        // An account the place marker read already: «перевод 5000 сбер в т-банк».
        if let Some(account) = self.result.payment_method_id
            && let Some(read) = self.claims.iter().find(|c| c.role == ParsedRole::PaymentMethod)
            && let Some(at) = (0..self.words.len()).find(|i| self.words[*i].start == read.start)
        {
            let marker = is_marker(&self.words[at].normalized).then_some(at);
            sides.push(Side { account, card: self.result.card_id, start: at, end: at + 1, marker });
        }
        let mut index = 0;
        while index < self.words.len() {
            if self.words[index].claimed || transfer_range.contains(&index) {
                index += 1;
                continue;
            }
            let marker = (index > 0 && is_marker(&self.words[index - 1].normalized)).then(|| index - 1);
            let loose = marker.is_some();
            let mut best: Option<Side> = None;
            if let Some((entry, found)) = self.best_match(&vocabulary.payment_methods, index, loose) {
                best = Some(Side { account: entry.id, card: None, start: found.start, end: found.end, marker });
            }
            for card in &vocabulary.cards {
                let Some((_, found)) = self.best_match(std::iter::once(&card.entry), index, loose) else { continue };
                if found.len() <= best.map_or(0, |b| b.end - b.start) {
                    continue;
                }
                best = Some(Side {
                    account: card.account_id,
                    card: Some(card.entry.id),
                    start: found.start,
                    end: found.end,
                    marker,
                });
            }
            if let Some(best) = best {
                named.extend(best.start..best.end);
                if !sides.iter().any(|s| s.account == best.account) {
                    sides.push(best);
                }
                index = best.end;
            } else {
                index += 1;
            }
        }
        if sides.is_empty() {
            return;
        }
        let mut unknown: Option<(usize, Option<usize>)> = None;
        if sides.len() == 1 {
            // One account: a transfer only when a word stands where the other one would — a word
            // that is no number, no currency, no date, no «for whom» and no other known name.
            for candidate in 0..self.words.len() {
                let word = &self.words[candidate];
                if word.claimed
                    || transfer_range.contains(&candidate)
                    || (sides[0].start..sides[0].end).contains(&candidate)
                    || named.contains(&candidate)
                    || sides[0].marker == Some(candidate)
                    || is_marker(&word.normalized)
                    || self.is_amountish(word)
                    || self.currency_affix(&word.amount_text).is_some()
                    || self.custom_currency(candidate).is_some()
                    || LEXICON.for_whom_words.contains_key(&word.normalized)
                    || lexicon.date_phrases.iter().any(|p| self.matches(&p.words, candidate, false))
                {
                    continue;
                }
                let marker = (candidate > 0 && is_marker(&self.words[candidate - 1].normalized)).then(|| candidate - 1);
                unknown = Some((candidate, marker));
                break;
            }
            if unknown.is_none() {
                return;
            }
        }
        // Who is who: a «с»/«на» decides; otherwise the order of the line.
        let is_from = |marker: Option<usize>| -> Option<bool> {
            marker.map(|m| lexicon.transfer_from_markers.contains(&self.words[m].normalized))
        };
        let mut from: Option<Side> = None;
        let mut to: Option<Side> = None;
        for side in sides.iter().take(2) {
            match is_from(side.marker) {
                Some(true) => from = from.or(Some(*side)),
                Some(false) => to = to.or(Some(*side)),
                None => {}
            }
        }
        for side in sides.iter().take(2) {
            if from.map(|f| f.account) == Some(side.account) || to.map(|t| t.account) == Some(side.account) {
                continue;
            }
            if from.is_none() && is_from(unknown.and_then(|u| u.1)) != Some(true) {
                from = Some(*side);
            } else if to.is_none() {
                to = Some(*side);
            } else {
                from = from.or(Some(*side));
            }
        }
        let mut reading = TransferReading {
            from_account_id: from.map(|s| s.account),
            from_card_id: from.and_then(|s| s.card),
            to_account_id: to.map(|s| s.account),
            to_card_id: to.and_then(|s| s.card),
            unknown_name: None,
        };
        self.claim(transfer_range, Some(ParsedRole::Kind), None);
        for side in [from, to].into_iter().flatten() {
            let range = side.marker.unwrap_or(side.start)..side.end;
            if !self.words[side.start].claimed {
                let shown = self.marked(range.clone());
                self.claim(range, Some(ParsedRole::PaymentMethod), Some(shown));
            } else if let Some(marker) = side.marker
                && !self.words[marker].claimed
            {
                self.claim_one(marker, None, None);
            }
        }
        if let Some((candidate, marker)) = unknown {
            reading.unknown_name = Some(TextNormalizer::trimming_edge_punctuation(&self.words[candidate].original));
            let range = marker.unwrap_or(candidate)..candidate + 1;
            let shown = self.marked(range.clone());
            self.claim(range, Some(ParsedRole::PaymentMethod), Some(shown));
        }
        self.result.transfer = Some(reading);
        self.result.payment_method_id = from.map(|s| s.account);
        self.result.card_id = from.and_then(|s| s.card);
    }

    /// The person whose name starts at `index`, in any case (`TextNormalizer::same_person`).
    fn person_match(&self, index: usize) -> Option<(Uuid, Range<usize>)> {
        let mut best: Option<(Uuid, Range<usize>)> = None;
        for entry in &self.vocabulary.people {
            for spelling in entry.spellings() {
                let parts: Vec<String> =
                    spelling.split(' ').filter(|p| !p.is_empty()).map(TextNormalizer::normalized).collect();
                if index + parts.len() > self.words.len() {
                    continue;
                }
                let all = parts.iter().enumerate().all(|(offset, part)| {
                    !self.words[index + offset].claimed
                        && TextNormalizer::same_person(&self.words[index + offset].normalized, part)
                });
                if !all {
                    continue;
                }
                if best.as_ref().is_none_or(|(_, range)| parts.len() > range.len()) {
                    best = Some((entry.id, index..index + parts.len()));
                }
            }
        }
        best
    }

    /// The known people named from `start` on, joined by «и» / «and» or nothing.
    fn evenly_company(&self, start: usize) -> Option<(Vec<Uuid>, usize)> {
        let mut people: Vec<Uuid> = Vec::new();
        let mut at = start;
        while at < self.words.len() && !self.words[at].claimed {
            let Some((id, found)) = self.person_match(at) else { break };
            if people.contains(&id) {
                break;
            }
            people.push(id);
            at = found.end;
            if at + 1 < self.words.len()
                && LEXICON.and_words.contains(&self.words[at].normalized)
                && self.person_match(at + 1).is_some()
            {
                at += 1;
            }
        }
        (!people.is_empty()).then_some((people, at))
    }

    /// «за машу», «угостил машу», «пополам с машей», «поровну с машей и петей».
    fn read_paying_for(&mut self) {
        if self.result.transfer.is_some()
            || self.result.kind != TransactionKind::Expense
            || !(self.panel_kind.is_none() || self.panel_kind == Some(TransactionKind::Expense))
            || self.result.goal_id.is_some()
            || self.result.debt_id.is_some()
        {
            return;
        }
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let word = self.words[index].normalized.clone();
            let mut way: Option<Way> = None;
            let mut name_at = index + 1;
            let with_follows =
                index + 1 < self.words.len() && LEXICON.with_words.contains(&self.words[index + 1].normalized);
            if LEXICON.evenly_words.contains(&word)
                && with_follows
                && let Some((people, end)) = self.evenly_company(index + 2)
            {
                // Two or more known people: the whole company. One is «пополам».
                self.result.paying_for = Some(if people.len() > 1 {
                    PayingForReading { way: Way::Evenly, person_id: Some(people[0]), unknown_name: None, people }
                } else {
                    PayingForReading {
                        way: Way::Half,
                        person_id: Some(people[0]),
                        unknown_name: None,
                        people: Vec::new(),
                    }
                });
                let shown = self.marked(index..end);
                self.claim(index..end, Some(ParsedRole::Person), Some(shown));
                return;
            } else if LEXICON.half_words.contains(&word) && with_follows {
                way = Some(Way::Half);
                name_at = index + 2;
            } else if LEXICON.gift_words.contains(&word) {
                way = Some(Way::Gift);
            } else if LEXICON.paid_for_markers.contains(&word) {
                way = Some(Way::ForSomebody);
            }
            let Some(way) = way else { continue };
            if name_at >= self.words.len() || self.words[name_at].claimed {
                continue;
            }
            if let Some((id, found)) = self.person_match(name_at) {
                self.result.paying_for =
                    Some(PayingForReading { way, person_id: Some(id), unknown_name: None, people: Vec::new() });
                let shown = self.marked(index..found.end);
                self.claim(index..found.end, Some(ParsedRole::Person), Some(shown));
                return;
            }
            // «за» or «угостил» before anything but a known person are words of the note. Only
            // «пополам с» names somebody whoever they are.
            if way != Way::Half {
                continue;
            }
            let next = &self.words[name_at];
            if self.is_amountish(next)
                || self.currency_affix(&next.amount_text).is_some()
                || LEXICON.time_words.contains(&next.normalized)
            {
                continue;
            }
            let name = TextNormalizer::trimming_edge_punctuation(&next.original);
            self.result.paying_for =
                Some(PayingForReading { way, person_id: None, unknown_name: Some(name.clone()), people: Vec::new() });
            self.result.unknown_person_name = self.result.unknown_person_name.take().or(Some(name));
            let phrase = index..name_at + 1;
            let shown = self.marked(phrase.clone());
            self.result.unknown_person_phrase = self.result.unknown_person_phrase.take().or(Some(shown.clone()));
            self.claim(phrase, Some(ParsedRole::Person), Some(shown));
            return;
        }
    }

    /// Places, events and payment methods written without any marker. Inside one position the
    /// longest spelling wins; on equal length the order is place, event, payment method.
    fn read_known_names(&mut self) {
        let vocabulary = self.vocabulary;
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let mut winner: Option<(ParsedRole, Uuid, Range<usize>)> = None;
            if self.result.place_id.is_none()
                && let Some((entry, found)) = self.best_match(&vocabulary.places, index, false)
            {
                winner = Some((ParsedRole::Place, entry.id, found));
            }
            if self.result.event_id.is_none()
                && let Some((entry, found)) = self.best_match(&vocabulary.events, index, false)
                && found.len() > winner.as_ref().map_or(0, |w| w.2.len())
            {
                winner = Some((ParsedRole::Event, entry.id, found));
            }
            if self.result.payment_method_id.is_none()
                && let Some((entry, found)) = self.best_match(&vocabulary.payment_methods, index, false)
                && found.len() > winner.as_ref().map_or(0, |w| w.2.len())
            {
                winner = Some((ParsedRole::PaymentMethod, entry.id, found));
            }
            // A card wins only with a longer spelling: on a tie the account's own name is the
            // account.
            if let Some(card) = self.card_reading(index, false)
                && card.range.len() > winner.as_ref().map_or(0, |w| w.2.len())
            {
                let range = card.range.clone();
                self.take(&card);
                self.claim(range, Some(ParsedRole::PaymentMethod), None);
                continue;
            }
            // The account of the card read before it: its name says nothing new and leaves the
            // note.
            if winner.is_none()
                && self.result.card_id.is_some()
                && let Some(account) = self.result.payment_method_id
                && let Some((entry, found)) = self.best_match(&vocabulary.payment_methods, index, false)
                && entry.id == account
            {
                self.claim(found, None, None);
                continue;
            }
            let Some((role, id, found)) = winner else { continue };
            match role {
                ParsedRole::Place => self.result.place_id = Some(id),
                ParsedRole::Event => self.result.event_id = Some(id),
                _ => self.result.payment_method_id = Some(id),
            }
            self.claim(found, Some(role), None);
        }
    }

    /// The first word written as a time on a clock, with «в» / "at" in front of it and "am" /
    /// "pm" standing behind it.
    fn read_time(&mut self) {
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let next = index + 1;
            let meridiem_word = if next < self.words.len() && !self.words[next].claimed {
                meridiem(&self.words[next].normalized)
            } else {
                None
            };
            let Some(reading) = clock_reading(&self.words[index].normalized, meridiem_word) else { continue };
            let mut start = index;
            if index > 0
                && !self.words[index - 1].claimed
                && LEXICON.time_markers.contains(&self.words[index - 1].normalized)
            {
                start = index - 1;
            }
            let end = if meridiem_word.is_none() { next } else { next + 1 };
            let phrase = self.marked(start..end);
            match reading {
                ClockReading::Time(time) => self.time_of_day = Some(time),
                ClockReading::Impossible => {
                    self.time_problem = Some(
                        (index..end)
                            .map(|i| TextNormalizer::trimming_edge_punctuation(&self.words[i].original))
                            .collect::<Vec<_>>()
                            .join(" "),
                    );
                }
            }
            self.time_phrase = Some(phrase.clone());
            self.claim(start..end, Some(ParsedRole::Date), Some(phrase));
            return;
        }
    }

    /// The span behind the word of the warranty and the one behind the word of the return.
    fn read_terms(&mut self) {
        if let Some((term, phrase)) = self.read_term(&LEXICON.warranty_words) {
            self.warranty = Some(term);
            self.warranty_phrase = Some(phrase);
        }
        if let Some((term, phrase)) = self.read_term(&LEXICON.return_words) {
            self.return_term = Some(term);
            self.return_phrase = Some(phrase);
        }
    }

    fn read_term(&mut self, markers: &std::collections::HashSet<String>) -> Option<(TermReading, String)> {
        for index in 0..self.words.len() {
            if self.words[index].claimed || !markers.contains(&self.words[index].normalized) {
                continue;
            }
            let mut next = index + 1;
            if next < self.words.len()
                && !self.words[next].claimed
                && LEXICON.term_prepositions.contains(&self.words[next].normalized)
            {
                next += 1;
            }
            if next >= self.words.len() || self.words[next].claimed {
                continue;
            }
            let characters = text::characters(&self.words[next].normalized);
            let digit_count =
                characters.iter().take_while(|c| character::is_ascii(c) && character::is_number(c)).count();
            if !(1..=3).contains(&digit_count) {
                continue;
            }
            let Ok(count) = characters[..digit_count].concat().parse::<i64>() else { continue };
            if count <= 0 {
                continue;
            }
            let tail = characters[digit_count..].concat();
            let mut end = next + 1;
            let mut unit_word = tail.clone();
            if tail.is_empty() {
                if end >= self.words.len() || self.words[end].claimed {
                    continue;
                }
                unit_word = self.words[end].normalized.clone();
                end += 1;
            }
            let Some(unit) = LEXICON.term_units.get(&unit_word).copied() else { continue };
            let limit = match unit {
                TermUnit::Day => 3650,
                TermUnit::Week => 520,
                TermUnit::Month => 360,
                TermUnit::Year => 30,
            };
            if count > limit {
                continue;
            }
            let phrase = self.marked(index..end);
            self.claim(index..end, None, None);
            return Some((TermReading { count, unit }, phrase));
        }
        None
    }

    /// The kind that decides what may be read: the line's, or the panel's when the line names
    /// none.
    fn effective_kind(&self) -> Option<TransactionKind> {
        if self.names_kind() || self.panel_kind.is_none() { Some(self.result.kind) } else { self.panel_kind }
    }

    /// The number right behind the cashback word.
    fn read_cashback(&mut self) {
        let kind = self.effective_kind();
        if kind == Some(TransactionKind::Income)
            || kind == Some(TransactionKind::Reimbursement)
            || self.result.transfer.is_some()
        {
            return;
        }
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let mut next = index + 1;
            if !LEXICON.cashback_words.contains(&self.words[index].normalized) {
                let Some(phrase) = LEXICON.cashback_phrases.iter().find(|p| self.matches(p, index, false)) else {
                    continue;
                };
                next = index + phrase.len();
            }
            if next >= self.words.len() || self.words[next].claimed {
                continue;
            }
            let number = self.words[next].clone();
            // A percent: «3%», or «3» and «%» / «процентов» behind it.
            let mut written = number.amount_text.clone();
            let mut end = next + 1;
            let mut percent = false;
            if written.ends_with('%') {
                written.pop();
                percent = true;
            } else if end < self.words.len()
                && !self.words[end].claimed
                && LEXICON.percent_words.contains(&self.words[end].normalized)
            {
                end += 1;
                percent = true;
            }
            if !first_character(&written).is_some_and(ExpressionLexer::is_digit) {
                continue;
            }
            let Ok(value) = ExpressionEvaluator::evaluate(&written) else { continue };
            if value <= Decimal::ZERO {
                continue;
            }
            if percent {
                if value > Decimal::from(100) {
                    continue;
                }
                self.cashback = Some(CashbackReading::Percent(value));
            } else {
                // Money only while another number is left to be the amount.
                if !self.is_amountish(&number) || !self.amount_candidates().iter().any(|c| *c != next) {
                    continue;
                }
                self.cashback = Some(CashbackReading::Amount(value));
            }
            self.cashback_phrase = Some(self.marked(index..end));
            self.claim(index..end, None, None);
            return;
        }
    }

    /// The number right behind the word of the discount: «скидка 300», "discount 300".
    fn read_discount(&mut self) {
        let kind = self.effective_kind();
        if kind == Some(TransactionKind::Income)
            || kind == Some(TransactionKind::Reimbursement)
            || self.result.transfer.is_some()
        {
            return;
        }
        for index in 0..self.words.len() {
            if self.words[index].claimed || !LEXICON.discount_words.contains(&self.words[index].normalized) {
                continue;
            }
            let next = index + 1;
            if next >= self.words.len() || self.words[next].claimed {
                continue;
            }
            let number = self.words[next].clone();
            let written = &number.amount_text;
            if !first_character(written).is_some_and(ExpressionLexer::is_digit) || written.ends_with('%') {
                continue;
            }
            let Ok(value) = ExpressionEvaluator::evaluate(written) else { continue };
            if value <= Decimal::ZERO {
                continue;
            }
            if next + 1 < self.words.len()
                && !self.words[next + 1].claimed
                && LEXICON.percent_words.contains(&self.words[next + 1].normalized)
            {
                continue;
            }
            if !self.is_amountish(&number) || !self.amount_candidates().iter().any(|c| *c != next) {
                continue;
            }
            self.discount = Some(value);
            self.discount_phrase = Some(self.marked(index..next + 1));
            self.claim(index..next + 1, None, None);
            return;
        }
    }

    fn read_currency(&mut self) {
        if self.result.currency.is_some() {
            return;
        }
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            if let Some((code, residual, shown)) = self.custom_currency(index) {
                self.result.currency = Some(code);
                if residual.is_empty() {
                    let original = self.words[index].original.clone();
                    self.claim_one(index, Some(ParsedRole::Currency), Some(original));
                } else {
                    self.words[index].amount_text = residual;
                    self.claims.push(Claim { role: ParsedRole::Currency, text: shown, start: self.words[index].start });
                }
                return;
            }
            let Some((code, residual, shown)) = self.currency_affix(&self.words[index].amount_text) else { continue };
            let enabled = &self.vocabulary.enabled_currencies;
            if !enabled.is_empty() && !enabled.contains(&code) {
                // Off in the settings. Glued to the number it is set aside the way a word of its
                // own is: "250usd" still has the amount 250, and "usd" stays in the note.
                if !residual.is_empty() {
                    self.words[index].amount_text = residual;
                    self.words[index].ignored_currency = Some(shown);
                }
                continue;
            }
            if residual.is_empty() && !self.stands_as_currency(index) {
                continue;
            }
            self.result.currency = Some(code);
            if residual.is_empty() {
                let original = self.words[index].original.clone();
                self.claim_one(index, Some(ParsedRole::Currency), Some(original));
            } else {
                self.words[index].amount_text = residual;
                self.claims.push(Claim { role: ParsedRole::Currency, text: shown, start: self.words[index].start });
            }
            return;
        }
    }

    /// A currency of the owner's own (not archived) — a currency of the bank is never one. Its
    /// code reads in capitals wherever it stands, in any case glued to the number or right after
    /// it; its symbol only glued to the number, in front or behind. `residual` is what is left of
    /// the word for the amount.
    fn custom_currency(&self, index: usize) -> Option<(CurrencyCode, String, String)> {
        let currencies = self.catalog.active();
        if currencies.is_empty() {
            return None;
        }
        let raw = text::trimmed_spaces(&self.words[index].amount_text).to_string();
        if raw.is_empty() {
            return None;
        }
        let written = TextNormalizer::trimming_edge_punctuation(&self.words[index].original);
        let code = |letters: &str| -> Option<CurrencyCode> {
            if text::count(letters) != 3 {
                return None;
            }
            let upper = uppercased(letters);
            currencies.iter().find(|c| c.code.code == upper).map(|c| c.code.clone())
        };
        if let Some(found) = code(&written) {
            let capitals = written == uppercased(&written);
            return (capitals || self.follows_a_number(index)).then(|| (found, String::new(), written.clone()));
        }
        let characters = text::characters(&raw);
        // Glued: letters behind the number or in front of it.
        let mut cut = characters.len();
        while cut > 0 && character::is_letter(characters[cut - 1]) {
            cut -= 1;
        }
        if cut > 0
            && cut < characters.len()
            && let Some(found) = code(&characters[cut..].concat())
            && characters[..cut].iter().any(|c| ExpressionLexer::is_digit(c))
        {
            return Some((found, characters[..cut].concat(), characters[cut..].concat()));
        }
        let mut start = 0;
        while start < characters.len() && character::is_letter(characters[start]) {
            start += 1;
        }
        if start > 0
            && start < characters.len()
            && let Some(found) = code(&characters[..start].concat())
            && characters[start..].iter().any(|c| ExpressionLexer::is_digit(c))
        {
            return Some((found, characters[start..].concat(), characters[..start].concat()));
        }
        for currency in &currencies {
            let Some(symbol) = self.catalog.symbol(&currency.code).filter(|s| !s.is_empty()) else { continue };
            let lowered = lowercased(&raw);
            let mark = lowercased(&symbol);
            let symbol_count = text::count(&symbol);
            let no_letter_with_digit = |residual: &str| {
                let parts = text::characters(residual);
                parts.iter().any(|c| ExpressionLexer::is_digit(c)) && !parts.iter().any(|c| character::is_letter(c))
            };
            if lowered.starts_with(&mark) && text::count(&lowered) > text::count(&mark) {
                let residual = characters[symbol_count.min(characters.len())..].concat();
                if no_letter_with_digit(&residual) {
                    return Some((
                        currency.code.clone(),
                        residual,
                        characters[..symbol_count.min(characters.len())].concat(),
                    ));
                }
            }
            if lowered.ends_with(&mark) && text::count(&lowered) > text::count(&mark) {
                let keep = characters.len().saturating_sub(symbol_count);
                let residual = characters[..keep].concat();
                if no_letter_with_digit(&residual) {
                    return Some((currency.code.clone(), residual, characters[keep..].concat()));
                }
            }
        }
        None
    }

    /// A code that is also an everyday word ("try", "gel", "amd") stands for its currency only
    /// written in capitals right after a number. A currency name that is an ordinary word too
    /// («драма», «лира», "rub", "dram") stands for it right after a number in any case, and a
    /// code in capitals anywhere. Every other currency word counts wherever it stands.
    fn stands_as_currency(&self, index: usize) -> bool {
        let written = TextNormalizer::trimming_edge_punctuation(&self.words[index].original);
        let normalized = TextNormalizer::normalized(&written);
        let capitals = written == uppercased(&written);
        if LEXICON.wordlike_currency_codes.contains(&normalized) {
            return capitals && self.follows_a_number(index);
        }
        if LEXICON.wordlike_currency_names.contains(&normalized) {
            let code = capitals
                && text::count(&written) == 3
                && text::characters(&written).iter().all(|c| character::is_ascii(c));
            return code || self.follows_a_number(index);
        }
        true
    }

    /// The word in front of `index` is a number nothing has claimed yet.
    fn follows_a_number(&self, index: usize) -> bool {
        if index == 0 {
            return false;
        }
        let before = &self.words[index - 1];
        !before.claimed && self.is_amountish(before) && has_digit(&before.amount_text)
    }

    fn read_date(&mut self) {
        if self.result.date.is_some() {
            return;
        }
        let lexicon = self.lexicon;
        for phrase in &lexicon.date_phrases {
            for index in 0..self.words.len() {
                if self.matches(&phrase.words, index, false) {
                    self.result.date = Some(self.calendar.adding_days(phrase.meaning, self.today));
                    self.claim(index..index + phrase.words.len(), Some(ParsedRole::Date), None);
                    return;
                }
            }
        }
        let months = ["янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"];
        for index in 0..self.words.len().saturating_sub(1) {
            if self.words[index].claimed || self.words[index + 1].claimed {
                continue;
            }
            let Ok(day) = self.words[index].normalized.parse::<i64>() else {
                continue;
            };
            let Some(month) = months.iter().position(|m| *m == self.words[index + 1].normalized) else {
                continue;
            };
            let shown = self.marked(index..index + 2);
            if let Some(reading) = self.reading(self.today.year, month as i64 + 1, day, &shown) {
                match reading {
                    DateReading::Day(day) => self.result.date = Some(day),
                    DateReading::Problem(problem) => self.result.date_problem = Some(problem),
                }
                self.claim(index..index + 2, Some(ParsedRole::Date), None);
                return;
            }
        }
        // A count or a day of the month is no amount while another number is there, so it
        // leaves none behind a day-shaped number: «круассаны 2 шт 3.10» costs 3.10.
        let non_prices = self.non_price_numbers();
        let amounts: Vec<usize> = self
            .amount_candidates()
            .into_iter()
            .filter(|i| !self.is_count_or_day(*i) && !non_prices.contains(i))
            .collect();
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let allow_day_month = amounts.iter().any(|a| *a != index);
            let word = &self.words[index];
            let Some(reading) = self.date_reading(&word.normalized, &word.original, allow_day_month) else { continue };
            match reading {
                DateReading::Day(day) => self.result.date = Some(day),
                DateReading::Problem(problem) => self.result.date_problem = Some(problem),
            }
            let original = self.words[index].original.clone();
            self.claim_one(index, Some(ParsedRole::Date), Some(original));
            return;
        }
    }

    fn read_amount(&mut self) {
        if self.result.amount.is_some() {
            return;
        }
        self.read_written_amount();
        if self.result.amount.is_some() {
            return;
        }
        let mut aside = self.counts_and_days();
        aside.extend(self.non_price_numbers());
        // A word multiplied with a glued `x` — «250x2» — is the amount only when no other number
        // is left to be it: «доска 20x30 1500» is a board of 20 by 30 that costs 1 500.
        let plain_number_left = (0..self.words.len()).any(|i| {
            let word = &self.words[i];
            !word.claimed
                && self.is_amountish(word)
                && !aside.contains(&i)
                && !ExpressionLexer::has_glued_times(&word.amount_text)
                && has_digit(&word.amount_text)
        });
        let readable = |session: &Self, i: usize| {
            let word = &session.words[i];
            !word.claimed
                && session.is_amountish(word)
                && !aside.contains(&i)
                && !(plain_number_left && ExpressionLexer::has_glued_times(&word.amount_text))
        };
        let mut runs = Vec::new();
        let mut index = 0;
        while index < self.words.len() {
            if !readable(self, index) {
                index += 1;
                continue;
            }
            let mut end = index;
            while end + 1 < self.words.len()
                && readable(self, end + 1)
                && !self.currency_boundary(end, false)
                && !self.currency_boundary(end + 1, true)
            {
                end += 1;
            }
            runs.push((index, end));
            index = end + 1;
        }
        runs.sort_by_key(|&(low, high)| !self.currency_marked(low, high));
        for (low, high) in runs {
            if self.read_amount_in(low, high) {
                return;
            }
        }
    }

    fn is_thousand_word(&self, word: &str) -> bool {
        self.lexicon.is_thousand(word) || ["thousand", "тыс", "тысяча", "тысячи", "тысяч"].contains(&word)
    }

    /// Currency affixes delimit a price, but keep "$1 250" and "1 250₽" whole.
    fn currency_boundary(&self, index: usize, prefix: bool) -> bool {
        let raw = TextNormalizer::amount_text(&self.words[index].original);
        self.claims.iter().any(|claim| {
            claim.role == ParsedRole::Currency
                && claim.start == self.words[index].start
                && if prefix { raw.starts_with(&claim.text) } else { raw.ends_with(&claim.text) }
        })
    }

    fn currency_marked(&self, low: usize, high: usize) -> bool {
        self.claims.iter().any(|claim| {
            claim.role == ParsedRole::Currency
                && ((low..=high).any(|i| self.words[i].start == claim.start)
                    || (high + 1 < self.words.len()
                        && self.words[high + 1].claimed
                        && self.words[high + 1].start == claim.start)
                    || (low > 0 && self.words[low - 1].claimed && self.words[low - 1].start == claim.start))
        })
    }

    /// Identifiers and ancillary charges stay in the note, never in the price.
    fn non_price_numbers(&self) -> BTreeSet<usize> {
        let labels = [
            "phone",
            "tel",
            "телефон",
            "звонок",
            "заказ",
            "заказа",
            "order",
            "ref",
            "reference",
            "номер",
            "shipment",
            "ticket",
            "№",
            "#",
            "стол",
            "table",
            "маршрут",
            "route",
        ];
        let charges = [
            "fee",
            "tip",
            "discount",
            "delivery",
            "tax",
            "coupon",
            "cashback",
            "кэшбэк",
            "кешбэк",
            "кэшбек",
            "кешбек",
            "paid",
            "of",
            "total",
            "each",
        ];
        let units = ["билет", "билета", "билетов", "чашки", "чашек", "порции", "порций", "item", "items"];
        let candidates = self.amount_candidates();
        let mut excluded = BTreeSet::new();
        for index in 0..self.words.len() {
            if self.words[index].claimed {
                continue;
            }
            let word = &self.words[index];
            let body = &word.amount_text;
            let digits = body.chars().filter(|c| c.is_numeric()).count();
            let card_tail = body.starts_with('*') && digits == 4 && body.chars().all(|c| c.is_numeric() || c == '*');
            if card_tail
                || body.starts_with(['№', '#'])
                || body.contains('%')
                || is_clock_time(&word.normalized)
                || ((10..=11).contains(&digits) && body.chars().all(|c| c.is_numeric() || "+-()".contains(c)))
            {
                excluded.insert(index);
            }
            if index + 1 < self.words.len()
                && ["%", "percent", "процентов"].contains(&self.words[index + 1].normalized.as_str())
            {
                excluded.insert(index);
            }
            if index + 1 < self.words.len()
                && units.contains(&self.words[index + 1].normalized.as_str())
                && candidates.len() > 1
            {
                excluded.insert(index);
            }
            let mut phone_digits = digits;
            let mut phone_end = index + 1;
            while ["+7", "+1"].contains(&body.as_str())
                && phone_end < self.words.len()
                && !self.words[phone_end].claimed
                && self.words[phone_end].amount_text.chars().all(|c| c.is_numeric() || "-()".contains(c))
            {
                phone_digits += self.words[phone_end].amount_text.chars().filter(|c| c.is_numeric()).count();
                phone_end += 1;
            }
            let phone_prefix = ["+7", "+1"].contains(&body.as_str()) && (10..=11).contains(&phone_digits);
            // «телефон 30000» is a phone bought for 30 000: a phone label hides only a number
            // long enough to be a phone number.
            let mut labelled = labels.contains(&word.normalized.as_str());
            if labelled && ["phone", "tel", "телефон", "звонок"].contains(&word.normalized.as_str()) {
                let mut number = 0;
                let mut after = index + 1;
                while after < self.words.len()
                    && !self.words[after].claimed
                    && self.words[after].amount_text.chars().all(|c| c.is_numeric() || "+-()".contains(c))
                    && self.words[after].amount_text.chars().any(|c| c.is_numeric())
                {
                    number += self.words[after].amount_text.chars().filter(|c| c.is_numeric()).count();
                    after += 1;
                }
                labelled = number >= 7;
            }
            if labelled
                || phone_prefix
                || ((charges.contains(&word.normalized.as_str())
                    || (word.normalized == "back" && index > 0 && self.words[index - 1].normalized == "cash"))
                    && candidates.iter().any(|i| *i < index && !excluded.contains(i)))
            {
                let mut next = index + 1;
                while next < self.words.len()
                    && !self.words[next].claimed
                    && has_digit(&self.words[next].amount_text)
                    && self.words[next].amount_text.chars().all(|c| c.is_numeric() || "+-().,".contains(c))
                {
                    excluded.insert(next);
                    next += 1;
                }
                if phone_prefix && next > index + 1 {
                    excluded.insert(index);
                }
            }
            if index > 0 && ["x", "х"].contains(&self.words[index - 1].normalized.as_str()) {
                excluded.insert(index);
            }
            if index > 0
                && self.words[index - 1].normalized == "at"
                && index + 1 < self.words.len()
                && self.words[index + 1].normalized == "each"
            {
                excluded.insert(index);
            }
        }
        excluded
    }

    fn number_word(word: &str) -> Option<i64> {
        match word {
            "zero" | "ноль" => Some(0),
            "one" | "один" | "одна" | "одно" => Some(1),
            "two" | "два" | "две" => Some(2),
            "three" | "три" => Some(3),
            "four" | "четыре" => Some(4),
            "five" | "пять" => Some(5),
            "six" | "шесть" => Some(6),
            "seven" | "семь" => Some(7),
            "eight" | "восемь" => Some(8),
            "nine" | "девять" => Some(9),
            "ten" | "десять" => Some(10),
            "eleven" | "одиннадцать" => Some(11),
            "twelve" | "двенадцать" => Some(12),
            "thirteen" | "тринадцать" => Some(13),
            "fourteen" | "четырнадцать" => Some(14),
            "fifteen" | "пятнадцать" => Some(15),
            "sixteen" | "шестнадцать" => Some(16),
            "seventeen" | "семнадцать" => Some(17),
            "eighteen" | "восемнадцать" => Some(18),
            "nineteen" | "девятнадцать" => Some(19),
            "twenty" | "двадцать" => Some(20),
            "thirty" | "тридцать" => Some(30),
            "forty" | "сорок" => Some(40),
            "fifty" | "пятьдесят" => Some(50),
            "sixty" | "шестьдесят" => Some(60),
            "seventy" | "семьдесят" => Some(70),
            "eighty" | "восемьдесят" => Some(80),
            "ninety" | "девяносто" => Some(90),
            "сто" | "hundred" => Some(100),
            "двести" => Some(200),
            "триста" => Some(300),
            "четыреста" => Some(400),
            "пятьсот" => Some(500),
            "шестьсот" => Some(600),
            "семьсот" => Some(700),
            "восемьсот" => Some(800),
            "девятьсот" => Some(900),
            _ => None,
        }
    }

    fn read_written_amount(&mut self) {
        if !self.amount_candidates().is_subset(&self.non_price_numbers()) {
            return;
        }
        for start in 0..self.words.len() {
            if self.words[start].claimed {
                continue;
            }
            let mut end = start;
            let mut total = 0;
            let mut group = 0;
            let mut previous = 1000;
            while end < self.words.len() && !self.words[end].claimed {
                let word = &self.words[end].normalized;
                if self.is_thousand_word(word) && group > 0 && total == 0 {
                    total = group * 1000;
                    group = 0;
                    previous = 1000;
                } else if let Some(value) = Self::number_word(word) {
                    if word == "hundred" && (1..=9).contains(&group) && previous < 10 {
                        group *= 100;
                        previous = 100;
                    } else {
                        if value >= previous || (value == 100 && group != 0) {
                            break;
                        }
                        group += value;
                        previous = if value >= 100 {
                            100
                        } else if value >= 20 {
                            10
                        } else {
                            0
                        };
                    }
                } else {
                    break;
                }
                end += 1;
            }
            if end == start {
                continue;
            }
            self.result.amount = Some(Decimal::from(total + group));
            self.result.amount_canonical_text = Some((total + group).to_string());
            self.claim(start..end, Some(ParsedRole::Amount), None);
            return;
        }
    }

    /// Numbers that say how many or which day rather than how much. They stay in the note while
    /// the line holds another number to be the amount; the only number of a line is still its
    /// amount.
    fn counts_and_days(&self) -> BTreeSet<usize> {
        let numbers = self.amount_candidates();
        let aside: BTreeSet<usize> = numbers.iter().copied().filter(|i| self.is_count_or_day(*i)).collect();
        if aside.len() < numbers.len() { aside } else { BTreeSet::new() }
    }

    /// Whether the number at `index` says how many or which day: a unit or a span of time behind
    /// it, or an English month in front of it.
    fn is_count_or_day(&self, index: usize) -> bool {
        let unit = index + 1 < self.words.len()
            && !self.words[index + 1].claimed
            && LEXICON.words_after_a_count.contains(&self.words[index + 1].normalized);
        let month = index > 0
            && !self.words[index - 1].claimed
            && LEXICON.months_before_a_day.contains(&self.words[index - 1].normalized);
        unit || month
    }

    fn amount_candidate(&self, range: Range<usize>) -> String {
        let mut candidate = String::new();
        for index in range.clone() {
            if self.is_thousand_word(&self.words[index].normalized) {
                candidate.push('k');
            } else {
                if !candidate.is_empty() {
                    candidate.push(' ');
                }
                candidate += &self.words[index].amount_text;
            }
        }
        candidate
    }

    /// Longest sub-run first, so "1 250,50" beats "1". A candidate must start with a word that
    /// holds a digit or an opening bracket, and a negative result is not an amount. A candidate
    /// that reads as a whole formula but cannot be an amount takes every shorter piece of itself
    /// down with it. When nothing is found, `amount_problem` says why.
    fn read_amount_in(&mut self, low: usize, high: usize) -> bool {
        /// How many neighbouring words one amount may span.
        const AMOUNT_WINDOW: usize = 12;
        let count = high - low + 1;
        let mut refused: Vec<Range<usize>> = Vec::new();
        let mut candidates = Vec::new();
        for length in (1..=count.min(AMOUNT_WINDOW)).rev() {
            for start in low..=(high + 1 - length) {
                candidates.push(start..start + length);
            }
        }
        candidates.sort_by_key(|range| !self.currency_marked(range.start, range.end - 1));
        for range in candidates {
            let start = range.start;
            let head = &self.words[start].amount_text;
            if !text::characters(head).iter().any(|c| ExpressionLexer::is_digit(c) || *c == "(") {
                continue;
            }
            if refused.iter().any(|r| r.start <= range.start && range.end <= r.end) {
                continue;
            }
            let candidate = self.amount_candidate(range.clone());
            let value = match ExpressionEvaluator::evaluate(&candidate) {
                Ok(value) => value,
                Err(error) => {
                    match problem_of(&error) {
                        Some(problem) => {
                            self.remember(problem);
                            refused.push(range);
                        }
                        None => self.remember(AmountProblem::Malformed),
                    }
                    continue;
                }
            };
            if value < Decimal::ZERO {
                self.remember(AmountProblem::Negative);
                refused.push(range);
                continue;
            }
            self.result.amount = Some(value);
            self.result.amount_problem = None;
            self.result.amount_canonical_text = ExpressionEvaluator::canonical(&candidate);
            if ExpressionEvaluator::is_formula(&candidate) {
                self.result.amount_expression = Some(candidate.clone());
            }
            if candidate.starts_with('+')
                && !self.words[..start].iter().any(|w| !w.claimed && self.is_amountish(w) && has_digit(&w.amount_text))
            {
                self.read_sign_of_the_amount();
            }
            let shown = if self.lexicon.localized.is_none() { candidate } else { self.marked(range.clone()) };
            self.claim(range, Some(ParsedRole::Amount), Some(shown));
            return true;
        }
        false
    }

    /// A «+» in front of the amount is the sign of income wherever the amount stands. A kind
    /// word says more and keeps its kind; so do a goal and a debt.
    fn read_sign_of_the_amount(&mut self) {
        if self.names_kind() || self.result.goal_id.is_some() || self.result.debt_id.is_some() {
            return;
        }
        self.result.kind = TransactionKind::Income;
    }

    /// Keeps the first reason a formula was refused; an unreadable one only until a readable one
    /// is refused.
    fn remember(&mut self, problem: AmountProblem) {
        match self.result.amount_problem {
            None => self.result.amount_problem = Some(problem),
            Some(AmountProblem::Malformed) if problem != AmountProblem::Malformed => {
                self.result.amount_problem = Some(problem);
            }
            _ => {}
        }
    }

    fn finish(&mut self) -> ParsedInput {
        let leftovers: Vec<(String, usize)> = self
            .words
            .iter()
            .filter_map(|word| {
                if !word.claimed {
                    return (!word.normalized.is_empty()).then(|| (word.original.clone(), word.start));
                }
                word.ignored_currency.clone().map(|t| (t, word.start))
            })
            .collect();
        let joined = leftovers.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ");
        let note = text::trimmed(&joined).to_string();
        self.result.note = note.clone();
        if let Some((_, start)) = leftovers.first()
            && !note.is_empty()
        {
            self.claims.push(Claim { role: ParsedRole::Note, text: note, start: *start });
        }
        let mut claims = self.claims.clone();
        claims.sort_by_key(|c| c.start);
        self.result.tokens = claims.into_iter().map(|c| ParsedToken { role: c.role, text: c.text }).collect();
        self.result.clone()
    }

    // Helpers

    fn is_amountish(&self, word: &InputWord) -> bool {
        if self.is_thousand_word(&word.normalized) {
            return true;
        }
        let characters = text::characters(&word.amount_text);
        if characters.is_empty() {
            return false;
        }
        (0..characters.len()).all(|index| {
            let c = characters[index];
            ExpressionLexer::is_digit(c)
                || ExpressionLexer::operator_kind(c).is_some()
                || ExpressionLexer::is_decimal_separator(c)
                || ExpressionLexer::is_thousand_suffix(c)
                || ExpressionLexer::is_space(c)
                || ExpressionLexer::is_glued_times(&characters, index)
        })
    }

    /// Positions of the unclaimed words that still hold a number.
    fn amount_candidates(&self) -> BTreeSet<usize> {
        (0..self.words.len())
            .filter(|i| {
                let word = &self.words[*i];
                !word.claimed && self.is_amountish(word) && has_digit(&word.amount_text)
            })
            .collect()
    }

    /// The written forms of a date: ISO `2026-09-12`, `12.09.2026`, `12.09.26` and the bare
    /// `12.09` (a two-digit month). A word is taken for a date by its shape; a day the month does
    /// not have is a date that cannot be (`Problem`). `written` is the word as typed.
    fn date_reading(&self, normalized: &str, written: &str, allow_day_month: bool) -> Option<DateReading> {
        let shown = TextNormalizer::trimming_edge_punctuation(written);
        if normalized.contains('-') {
            let parts: Vec<&str> = normalized.split('-').collect();
            if parts.len() != 3
                || text::count(parts[0]) != 4
                || text::count(parts[1]) > 2
                || text::count(parts[2]) > 2
                || !all_digits(&parts)
            {
                return None;
            }
            let (year, month, day) = (parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?);
            return self.reading(year, month, day, &shown);
        }
        let parts: Vec<&str> = normalized.split('.').collect();
        if !all_digits(&parts) || text::count(parts[0]) > 2 {
            return None;
        }
        if parts.len() == 3 {
            if text::count(parts[1]) > 2 {
                return None;
            }
            let day: i64 = parts[0].parse().ok()?;
            let month: i64 = parts[1].parse().ok()?;
            let mut year: i64 = parts[2].parse().ok()?;
            if text::count(parts[2]) <= 2 {
                year = self.nearest_year(year);
            }
            return self.reading(year, month, day, &shown);
        }
        // A bare day and month writes the month with two digits: one digit after the point is a
        // fraction — «молоко 1.5 90» is one and a half, not the first of May.
        if !allow_day_month || parts.len() != 2 || text::count(parts[1]) != 2 {
            return None;
        }
        let day: i64 = parts[0].parse().ok()?;
        let month: i64 = parts[1].parse().ok()?;
        // The latest year that does not put the day into the future.
        let year =
            if (month, day) <= (self.today.month, self.today.day) { self.today.year } else { self.today.year - 1 };
        self.reading(year, month, day, &shown)
    }

    /// A day and month shaped as a date: the day, the problem of a day the month lacks, or
    /// `None` when the shape is not a date's.
    fn reading(&self, year: i64, month: i64, day: i64, written: &str) -> Option<DateReading> {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !self.plausible_years().contains(&year) {
            return None;
        }
        if let Some(valid) = self.validated(year, month, day) {
            return Some(DateReading::Day(valid));
        }
        if month == 2 && day == 29 {
            return Some(DateReading::Problem(DateProblem::NotInYear { day, month, year }));
        }
        Some(DateReading::Problem(DateProblem::NoSuchDate { written: written.to_string() }))
    }

    /// The years a written date may fall in: the window a two-digit year is read in.
    fn plausible_years(&self) -> std::ops::RangeInclusive<i64> {
        (self.today.year - 79)..=(self.today.year + 20)
    }

    /// The year a two-digit year means: the one ending in those digits that lies no more than
    /// twenty years after this one and less than eighty before it.
    fn nearest_year(&self, two_digits: i64) -> i64 {
        let mut year = self.today.year - self.today.year % 100 + two_digits;
        if year > self.today.year + 20 {
            year -= 100;
        }
        if year <= self.today.year - 80 {
            year += 100;
        }
        year
    }

    fn validated(&self, year: i64, month: i64, day: i64) -> Option<DateOnly> {
        if !(1..=12).contains(&month) || day < 1 || !(1900..=9999).contains(&year) {
            return None;
        }
        if day > self.calendar.days_in_month(MonthKey::new(year, month)) {
            return None;
        }
        Some(DateOnly::new(year, month, day))
    }

    /// Recognises a currency written as a word, a code or a symbol, glued to the amount or
    /// standing on its own. Returns what is left of the word for the amount pass.
    fn currency_affix(&self, raw: &str) -> Option<(CurrencyCode, String, String)> {
        let trimmed = text::trimmed_spaces(raw);
        if trimmed.is_empty() {
            return None;
        }
        if let Some(code) = self.lexicon.currency_words.get(&TextNormalizer::normalized(trimmed)) {
            return Some((CurrencyCode::new(code), String::new(), trimmed.to_string()));
        }
        let characters = text::characters(trimmed);
        if characters.len() == 1
            && let Some(code) = currency_symbol(characters[0])
        {
            return Some((CurrencyCode::new(code), String::new(), trimmed.to_string()));
        }
        if let Some(code) = currency_symbol(characters[0]) {
            let residual = characters[1..].concat();
            if has_digit(&residual) {
                return Some((CurrencyCode::new(code), residual, characters[0].to_string()));
            }
        }
        // The sign of income written before the symbol: "+$500" is "+500" in dollars.
        let sign = ExpressionLexer::operator_kind(characters[0]);
        if characters.len() > 2
            && (sign == Some(TokenKind::Plus) || sign == Some(TokenKind::Minus))
            && let Some(code) = currency_symbol(characters[1])
        {
            let residual = format!("{}{}", characters[0], characters[2..].concat());
            if has_digit(&residual) {
                return Some((CurrencyCode::new(code), residual, characters[1].to_string()));
            }
        }
        if let Some(last) = characters.last()
            && let Some(code) = currency_symbol(last)
        {
            let residual = characters[..characters.len() - 1].concat();
            if has_digit(&residual) {
                return Some((CurrencyCode::new(code), residual, last.to_string()));
            }
        }
        let mut cut = characters.len();
        while cut > 0 && character::is_letter(characters[cut - 1]) {
            cut -= 1;
        }
        if cut == 0 || cut >= characters.len() {
            return None;
        }
        let letters = characters[cut..].concat();
        let residual = characters[..cut].concat();
        let code = self.lexicon.currency_words.get(&TextNormalizer::normalized(&letters))?;
        if !has_digit(&residual) {
            return None;
        }
        Some((CurrencyCode::new(code), residual, letters))
    }
}

/// A formula that was read whole but has no acceptable value; `None` for one that cannot be read
/// at all, which is what every too-long candidate of a run is.
fn problem_of(error: &CoreError) -> Option<AmountProblem> {
    match error {
        CoreError::DivisionByZero => Some(AmountProblem::DivisionByZero),
        CoreError::AmountOutOfRange => Some(AmountProblem::TooLarge),
        _ => None,
    }
}

fn all_digits(parts: &[&str]) -> bool {
    !parts.is_empty()
        && parts.iter().all(|p| !p.is_empty() && text::characters(p).iter().all(|c| ExpressionLexer::is_digit(c)))
}

/// "am" or "pm" as a word of its own: `Some(true)` for the afternoon.
fn meridiem(word: &str) -> Option<bool> {
    match word {
        "am" | "a.m" => Some(false),
        "pm" | "p.m" => Some(true),
        _ => None,
    }
}

/// A word written as a time: «18:09» and «9:30» on a 24-hour clock, «6:09pm», «9am», and «6:30»
/// or «6» followed by the word `meridiem` on a 12-hour one. `None` for a word of any other shape.
fn clock_reading(written: &str, meridiem: Option<bool>) -> Option<ClockReading> {
    let mut body = written.to_string();
    let mut afternoon = meridiem;
    if afternoon.is_none() && text::count(&body) > 2 {
        if body.ends_with("am") {
            afternoon = Some(false);
        }
        if body.ends_with("pm") {
            afternoon = Some(true);
        }
        if afternoon.is_some() {
            body.truncate(body.len() - 2);
        }
    }
    let parts: Vec<&str> = body.split(':').collect();
    if !all_digits(&parts) || !(1..=2).contains(&text::count(parts[0])) {
        return None;
    }
    let hour: i64 = parts[0].parse().ok()?;
    let mut minute = 0;
    match parts.len() {
        1 => afternoon?,
        2 => {
            if text::count(parts[1]) != 2 {
                return None;
            }
            minute = parts[1].parse().ok()?;
            false
        }
        _ => return None,
    };
    if !(0..=59).contains(&minute) {
        return Some(ClockReading::Impossible);
    }
    let Some(afternoon) = afternoon else {
        return Some(if (0..=23).contains(&hour) {
            ClockReading::Time(TimeOfDay::new(hour, minute))
        } else {
            ClockReading::Impossible
        });
    };
    if !(1..=12).contains(&hour) {
        return Some(ClockReading::Impossible);
    }
    Some(ClockReading::Time(TimeOfDay::new(hour % 12 + if afternoon { 12 } else { 0 }, minute)))
}

/// A time of day as written: "12:30", "9am", "11:45pm".
fn is_clock_time(written: &str) -> bool {
    let mut body = written;
    let meridiem = body.ends_with("am") || body.ends_with("pm");
    if meridiem {
        body = &body[..body.len() - 2];
    }
    let parts: Vec<&str> = body.split(':').collect();
    if !all_digits(&parts) || !(1..=2).contains(&text::count(parts[0])) {
        return false;
    }
    match parts.len() {
        1 => meridiem,
        2 => text::count(parts[1]) == 2,
        _ => false,
    }
}
