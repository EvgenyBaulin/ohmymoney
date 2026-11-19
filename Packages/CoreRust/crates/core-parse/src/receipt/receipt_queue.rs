//! Receipts scanned one after another: what became of each, and what the queue does with a
//! proposal without asking.

use core_kit::Uuid;
use core_kit::model::TransactionKind;

use super::receipt_match::ReceiptProposal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiptQueueOutcome {
    Recorded,
    Repeated,
    Unread,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ReceiptQueueTally {
    pub recorded: usize,
    pub repeated: usize,
    pub unread: usize,
    pub left: usize,
}

impl ReceiptQueueTally {
    pub fn total(&self) -> usize {
        self.recorded + self.repeated + self.unread + self.left
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptQueue {
    pub total: usize,
    tally: ReceiptQueueTally,
}

impl ReceiptQueue {
    pub fn new(total: i64) -> Self {
        ReceiptQueue { total: total.max(0) as usize, tally: ReceiptQueueTally::default() }
    }

    pub fn tally(&self) -> ReceiptQueueTally {
        self.tally
    }

    pub fn position(&self) -> usize {
        self.tally.total()
    }

    pub fn is_finished(&self) -> bool {
        self.position() >= self.total
    }

    pub fn settle(&mut self, outcome: ReceiptQueueOutcome) {
        if self.is_finished() {
            return;
        }
        match outcome {
            ReceiptQueueOutcome::Recorded => self.tally.recorded += 1,
            ReceiptQueueOutcome::Repeated => self.tally.repeated += 1,
            ReceiptQueueOutcome::Unread => self.tally.unread += 1,
            ReceiptQueueOutcome::Left => self.tally.left += 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiptQueueAction {
    Repeated,
    Supplement(Uuid),
    Create,
    Ask,
}

pub struct ReceiptQueuePolicy;

impl ReceiptQueuePolicy {
    /// A receipt already recorded is a repeat; a printed one (read from paper, not a code) is
    /// always shown; one operation that fits is supplemented; a new purchase with nothing near
    /// it is created; anything in doubt is asked about.
    pub fn action(proposal: &ReceiptProposal, printed: bool) -> ReceiptQueueAction {
        if matches!(proposal, ReceiptProposal::AlreadyRecorded(_)) {
            return ReceiptQueueAction::Repeated;
        }
        if printed {
            return ReceiptQueueAction::Ask;
        }
        match proposal {
            ReceiptProposal::AlreadyRecorded(_) => ReceiptQueueAction::Repeated,
            ReceiptProposal::Supplement { found, others, .. } => {
                if others.is_empty() {
                    ReceiptQueueAction::Supplement(found.id)
                } else {
                    ReceiptQueueAction::Ask
                }
            }
            ReceiptProposal::New(draft) => {
                if draft.kind == TransactionKind::Refund {
                    return ReceiptQueueAction::Ask;
                }
                let doubtful = !draft.nearby.is_empty()
                    || !draft.similar.is_empty()
                    || !draft.same_day.is_empty()
                    || !draft.split_parts.is_empty();
                if doubtful { ReceiptQueueAction::Ask } else { ReceiptQueueAction::Create }
            }
        }
    }
}
