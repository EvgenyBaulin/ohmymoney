//! Port of CoreAccounting/TransferRules.swift.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use core_kit::kit::text;
use core_kit::model::{
    Category, CategoryKind, CategorySource, PaymentMethod, Quality, TransactionDraft, TransactionKind, Transfer,
};
use core_kit::{AmountE4, Uuid};

use crate::category_tree::CategoryTree;
use crate::operation_link::OperationLink;
use crate::quality_resolver::{ManualQualityHistory, QualityResolver};

/// A side of a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransferSide {
    From,
    To,
}

/// Why a transfer cannot be saved as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransferIssue {
    /// From one account and currency to the very same.
    SameKey,
    /// The account does not hold the currency named on that side.
    CurrencyNotHeld(TransferSide),
    /// An account of the transfer is in the archive, or is not there at all.
    ArchivedAccount,
    /// In one currency the money sent is the money received.
    AmountsDiffer,
    /// Nothing, or less than nothing, sent or received.
    NotPositive,
    /// Money would move from one card that is not the owner's to another.
    ToBorrowed,
}

/// Where the fee of a transfer goes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FeeCategoryChoice {
    Existing(Uuid),
    /// The category is in the archive — itself, its parent, or both: it is written live again.
    Revive(Uuid, Option<Uuid>),
    /// No such category: one is made, named by `name_key`, under `parent`, rated `quality`.
    Create {
        name_key: String,
        parent: Option<Uuid>,
        quality: Quality,
    },
}

/// Money moved between accounts, or between two currencies of one account: neither income nor
/// spending; its fee is an ordinary expense keyed `transfer:<id>:fee`.
pub struct TransferRules;

const FEE_NAMES: &[&str] = &["комиссии", "fees"];
const OTHER_NAMES: &[&str] = &["прочее", "other"];

impl TransferRules {
    pub const FEE_CATEGORY_NAME_KEY: &'static str = "category.fees";

    /// The first thing wrong with the transfer, or `None`. An archived account takes no transfer,
    /// except one named in `allowing_archived`.
    pub fn validate(
        transfer: &Transfer,
        accounts: &[PaymentMethod],
        allowing_archived: &HashSet<Uuid>,
    ) -> Option<TransferIssue> {
        if transfer.from_amount_e4.raw <= 0 || transfer.to_amount_e4.raw <= 0 {
            return Some(TransferIssue::NotPositive);
        }
        if transfer.from() == transfer.to() {
            return Some(TransferIssue::SameKey);
        }
        let mut by_id: HashMap<Uuid, &PaymentMethod> = HashMap::new();
        for account in accounts {
            by_id.entry(account.id).or_insert(account);
        }
        let usable = |a: &PaymentMethod| !a.archived || allowing_archived.contains(&a.id);
        let (Some(from), Some(to)) = (by_id.get(&transfer.from_account_id), by_id.get(&transfer.to_account_id)) else {
            return Some(TransferIssue::ArchivedAccount);
        };
        if !usable(from) || !usable(to) {
            return Some(TransferIssue::ArchivedAccount);
        }
        if to.is_borrowed() && from.is_borrowed() {
            return Some(TransferIssue::ToBorrowed);
        }
        if !from.holds(&transfer.from_currency) {
            return Some(TransferIssue::CurrencyNotHeld(TransferSide::From));
        }
        if !to.holds(&transfer.to_currency) {
            return Some(TransferIssue::CurrencyNotHeld(TransferSide::To));
        }
        if !transfer.is_exchange() && transfer.from_amount_e4 != transfer.to_amount_e4 {
            return Some(TransferIssue::AmountsDiffer);
        }
        None
    }

    /// The fee of the transfer: an expense of `fee` in the currency the money left in, from the
    /// account it left, at the moment of the transfer, in `category_id`, rated as that category is.
    pub fn fee_draft(transfer: &Transfer, fee: AmountE4, category_id: Uuid, tree: &CategoryTree) -> TransactionDraft {
        let mut draft = TransactionDraft {
            kind: TransactionKind::Expense,
            occurred_at: transfer.occurred_at,
            currency: transfer.from_currency.clone(),
            amount: fee,
            payment_method_id: Some(transfer.from_account_id),
            ..Default::default()
        };
        draft.normalize_single_part();
        draft.parts[0].category_id = Some(category_id);
        draft.parts[0].category_source = CategorySource::System;
        let decision = QualityResolver::resolve(None, Some(category_id), None, tree, &ManualQualityHistory::default());
        draft.parts[0].quality = Some(decision.quality);
        draft.parts[0].quality_source = Some(decision.source);
        draft
    }

    /// The key the fee of a transfer keeps in `external_id`.
    pub fn fee_key(transfer_id: Uuid) -> String {
        OperationLink::TransferFee(transfer_id).external_id()
    }

    /// The category the fees go to: the one remembered while live; a live «Комиссии»/"Fees"
    /// (under «Прочее»/"Other" first); the one remembered in the archive; one of that name in the
    /// archive; else a new one under a live «Прочее», rated bad.
    pub fn fee_category(categories: &[Category], remembered: Option<Uuid>) -> FeeCategoryChoice {
        let tree = CategoryTree::new(categories);
        let is_owners = |c: &Category| c.kind == CategoryKind::Expense && tree.system_role(Some(c.id)).is_none();
        let is_live =
            |c: &Category| is_owners(c) && !c.archived && !tree.parent(Some(c.id)).is_some_and(|p| p.archived);
        let revival = |c: &Category| {
            let parent = tree.parent(Some(c.id));
            FeeCategoryChoice::Revive(c.id, parent.filter(|p| p.archived).map(|p| p.id))
        };
        if let Some(remembered) = remembered
            && let Some(category) = tree.get(remembered)
            && is_live(category)
        {
            return FeeCategoryChoice::Existing(remembered);
        }
        let roots: Vec<&Category> = categories
            .iter()
            .filter(|c| c.parent_id.is_none() && is_owners(c) && Self::named(c, OTHER_NAMES))
            .collect();
        let mut others: Vec<&Category> = roots.iter().copied().filter(|c| is_live(c)).collect();
        others.sort_by(|l, r| Self::by_order(l, r));
        let under_other_first = |parents: &[&Category], l: &Category, r: &Category| -> Ordering {
            let lu = parents.iter().any(|p| Some(p.id) == l.parent_id);
            let ru = parents.iter().any(|p| Some(p.id) == r.parent_id);
            ru.cmp(&lu).then_with(|| Self::by_order(l, r))
        };
        let fees: Vec<&Category> = categories.iter().filter(|c| is_owners(c) && Self::named(c, FEE_NAMES)).collect();
        let mut live_fees: Vec<&Category> = fees.iter().copied().filter(|c| is_live(c)).collect();
        live_fees.sort_by(|l, r| under_other_first(&others, l, r));
        if let Some(found) = live_fees.first() {
            return FeeCategoryChoice::Existing(found.id);
        }
        if let Some(remembered) = remembered
            && let Some(category) = tree.get(remembered)
            && is_owners(category)
        {
            return revival(category);
        }
        let mut all_fees = fees.clone();
        all_fees.sort_by(|l, r| under_other_first(&roots, l, r));
        if let Some(found) = all_fees.first() {
            return revival(found);
        }
        FeeCategoryChoice::Create {
            name_key: Self::FEE_CATEGORY_NAME_KEY.to_string(),
            parent: others.first().map(|c| c.id),
            quality: Quality::Bad,
        }
    }

    fn named(category: &Category, names: &[&str]) -> bool {
        let name = text::trimmed_spaces(&category.name).to_lowercase();
        names.contains(&name.as_str())
    }

    fn by_order(left: &Category, right: &Category) -> Ordering {
        left.sort.cmp(&right.sort).then_with(|| left.id.cmp(&right.id))
    }
}
