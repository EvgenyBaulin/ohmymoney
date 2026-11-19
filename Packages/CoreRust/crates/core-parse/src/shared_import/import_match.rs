//! A recognised purchase against the operations of the books: what to offer, and what the
//! owner's choice comes to. Nothing is ever chosen or merged for the owner.

use std::collections::HashSet;

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::{character, text};
use core_kit::model::{PaymentCard, TransactionKind};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Uuid};

use crate::screenshot_match::{ScreenshotCandidate, ScreenshotMatch, ScreenshotQuery};
use crate::text_normalizer::lowercased;

/// The file a purchase was read from, kept with the operation it ends up on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecognizedFile {
    pub data: Vec<u8>,
    pub file_name: String,
    pub media_type: Option<String>,
}

/// What a recogniser read off a screenshot of a bank app or a receipt, after the owner checked
/// it: the sum, the day, perhaps the time, the shop, and which account paid.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecognizedPurchase {
    pub kind: TransactionKind,
    pub amount: AmountE4,
    pub currency: CurrencyCode,
    pub day: DateOnly,
    /// The time the picture shows; `None` when it shows none.
    pub time: Option<TimeOfDay>,
    /// The shop or the payee as the picture names it.
    pub merchant: Option<String>,
    /// The merchant category code, when a bank shows it.
    pub mcc: Option<String>,
    /// The last four digits of the card the picture names.
    pub card_last4: Option<String>,
    /// The account that paid: chosen by the owner or named by the card's digits. Nothing is
    /// matched without it.
    pub account_id: Option<Uuid>,
    pub file: Option<RecognizedFile>,
}

impl RecognizedPurchase {
    pub fn new(amount: AmountE4, day: DateOnly) -> Self {
        RecognizedPurchase {
            kind: TransactionKind::Expense,
            amount,
            currency: CurrencyCode::rub(),
            day,
            time: None,
            merchant: None,
            mcc: None,
            card_last4: None,
            account_id: None,
            file: None,
        }
    }
}

/// What the import offers for a recognised purchase.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImportMatchOutcome {
    /// No account is known yet: the owner picks one before anything is looked for or written.
    NeedsAccount,
    /// This very file is already attached to an operation: the purchase was imported before.
    AlreadyAttached(ScreenshotCandidate),
    /// One operation fits; `is_similar`: only within the receipt's tolerances, not exactly.
    One { candidate: ScreenshotCandidate, is_similar: bool },
    /// Several fit, ordered by how close their time is; none is chosen for the owner.
    Several { candidates: Vec<ScreenshotCandidate>, is_similar: bool },
    /// Nothing fits: a new operation.
    None,
}

impl ImportMatchOutcome {
    /// The operations the owner may pick from.
    pub fn offered(&self) -> Vec<ScreenshotCandidate> {
        match self {
            Self::NeedsAccount | Self::None => Vec::new(),
            Self::AlreadyAttached(holder) => vec![holder.clone()],
            Self::One { candidate, .. } => vec![candidate.clone()],
            Self::Several { candidates, .. } => candidates.clone(),
        }
    }
}

/// What the import offers, and what a new operation would have to be confirmed against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportProposal {
    pub outcome: ImportMatchOutcome,
    /// Offered operations a new one would most likely repeat: the one already holding the
    /// file, every exact match, and a similar one whose note names the same shop.
    pub duplicates: HashSet<Uuid>,
    /// Operations of the same kind, sum and day on another account. Not offered, but a new
    /// operation is written only after «всё равно создать».
    pub other_account: Vec<ScreenshotCandidate>,
}

impl ImportProposal {
    pub fn new(outcome: ImportMatchOutcome) -> Self {
        ImportProposal { outcome, duplicates: HashSet::new(), other_account: Vec::new() }
    }

    /// «Это другая покупка» asks «точно создать ещё одну?» first.
    pub fn needs_duplicate_confirmation(&self) -> bool {
        !self.duplicates.is_empty()
    }

    /// A new operation asks «Похоже на операцию на другом счёте — всё равно создать?» first.
    pub fn needs_other_account_confirmation(&self) -> bool {
        !self.other_account.is_empty()
    }
}

/// What the owner pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportChoice {
    /// «Дополнить эту операцию».
    Supplement(Uuid),
    /// «Это другая покупка — создать новую», with the second yes a probable duplicate asks
    /// for and the yes to «Похоже на операцию на другом счёте — всё равно создать?».
    CreateNew { confirmed_duplicate: bool, confirmed_other_account: bool },
}

/// What to do about the choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportStep {
    /// Fill the operation's empty fields and attach the file.
    Supplement(Uuid),
    /// Nothing to write: show the operation (a transfer, or the one already holding the file).
    Open(Uuid),
    /// Write a new operation.
    Create,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportRefusal {
    NotOffered,
    NeedsAccount,
    DuplicateNeedsConfirmation,
    OtherAccountNeedsConfirmation,
}

pub struct ImportMatch;

impl ImportMatch {
    /// The account the card's last four digits name: the one live card with them. Two accounts
    /// with the same digits, or none, name nothing — the owner picks.
    pub fn account_for_card(last4: Option<&str>, cards: &[PaymentCard]) -> Option<Uuid> {
        let digits: Vec<&str> = text::characters(last4?).into_iter().filter(|c| character::is_number(c)).collect();
        let tail: String = digits[digits.len().saturating_sub(4)..].concat();
        if text::count(&tail) != 4 {
            return None;
        }
        let accounts: HashSet<Uuid> = cards
            .iter()
            .filter(|c| !c.archived && c.last4.as_deref() == Some(tail.as_str()))
            .map(|c| c.account_id)
            .collect();
        if accounts.len() == 1 { accounts.into_iter().next() } else { None }
    }

    /// Matches a purchase against the operations of the books: first the operation already
    /// holding the very file, then exact matches by account, sum and day, then — without one —
    /// the receipt's tolerances, marked similar.
    pub fn propose(
        item: &RecognizedPurchase,
        candidates: &[ScreenshotCandidate],
        holding_file: &HashSet<Uuid>,
        calendar: &CalendarContext,
    ) -> ImportProposal {
        if let Some(holder) =
            candidates.iter().filter(|c| holding_file.contains(&c.id) && !c.is_transfer).min_by_key(|c| c.occurred_at)
        {
            return ImportProposal {
                duplicates: HashSet::from([holder.id]),
                ..ImportProposal::new(ImportMatchOutcome::AlreadyAttached(holder.clone()))
            };
        }
        let Some(account) = item.account_id else { return ImportProposal::new(ImportMatchOutcome::NeedsAccount) };
        let query = ScreenshotQuery {
            amount: item.amount,
            kind: item.kind,
            currency: item.currency.clone(),
            account_id: account,
            day: item.day,
            time: item.time,
        };
        let proposal = ScreenshotMatch::propose(&query, candidates, calendar);
        // A transfer has both sides on the list of candidates; one id is one offer.
        let mut seen = HashSet::new();
        let matches: Vec<ScreenshotCandidate> = proposal.matches.into_iter().filter(|m| seen.insert(m.id)).collect();
        let is_similar = proposal.is_similar;
        let duplicates: HashSet<Uuid> = matches
            .iter()
            .filter(|m| !is_similar || Self::is_same_merchant(item.merchant.as_deref(), m.note.as_deref()))
            .map(|m| m.id)
            .collect();
        let outcome = match matches.len() {
            0 => ImportMatchOutcome::None,
            1 => ImportMatchOutcome::One { candidate: matches[0].clone(), is_similar },
            _ => ImportMatchOutcome::Several { candidates: matches, is_similar },
        };
        let mut elsewhere: Vec<ScreenshotCandidate> = candidates
            .iter()
            .filter(|c| {
                c.account_id != account
                    && !c.is_transfer
                    && c.kind == item.kind
                    && c.amount_in(&item.currency) == Some(item.amount)
                    && calendar.day_of_recorded(c.occurred_at, c.time_zone_id.as_deref()) == item.day
            })
            .cloned()
            .collect();
        elsewhere.sort_by(|a, b| {
            a.occurred_at.cmp(&b.occurred_at).then_with(|| a.id.uuid_string().cmp(&b.id.uuid_string()))
        });
        ImportProposal { outcome, duplicates, other_account: elsewhere }
    }

    /// Whether the shop a picture names is the one an operation's note names: the same words
    /// regardless of case, «ё» and spaces, one holding the other. Fewer than three letters say
    /// nothing.
    pub fn is_same_merchant(merchant: Option<&str>, note: Option<&str>) -> bool {
        let plain = |written: Option<&str>| -> String {
            let lowered = lowercased(written.unwrap_or("")).replace('ё', "е");
            text::split_where(&lowered, character::is_whitespace, usize::MAX, true).join(" ")
        };
        let shop = plain(merchant);
        let written = plain(note);
        if text::count(&shop).min(text::count(&written)) < 3 {
            return false;
        }
        written.contains(&shop) || shop.contains(&written)
    }

    /// Checks the owner's choice against what was offered. A new operation asks the questions
    /// in order: first about a probable duplicate, then about the same purchase on another
    /// account.
    pub fn resolve(choice: ImportChoice, proposal: &ImportProposal) -> Result<ImportStep, ImportRefusal> {
        let outcome = &proposal.outcome;
        if *outcome == ImportMatchOutcome::NeedsAccount {
            return Err(ImportRefusal::NeedsAccount);
        }
        match choice {
            ImportChoice::CreateNew { confirmed_duplicate, confirmed_other_account } => {
                if proposal.needs_duplicate_confirmation() && !confirmed_duplicate {
                    return Err(ImportRefusal::DuplicateNeedsConfirmation);
                }
                if proposal.needs_other_account_confirmation() && !confirmed_other_account {
                    return Err(ImportRefusal::OtherAccountNeedsConfirmation);
                }
                Ok(ImportStep::Create)
            }
            ImportChoice::Supplement(id) => {
                let chosen = outcome.offered().into_iter().find(|c| c.id == id).ok_or(ImportRefusal::NotOffered)?;
                if matches!(outcome, ImportMatchOutcome::AlreadyAttached(_)) {
                    return Ok(ImportStep::Open(id));
                }
                Ok(if chosen.is_transfer { ImportStep::Open(id) } else { ImportStep::Supplement(id) })
            }
        }
    }
}
