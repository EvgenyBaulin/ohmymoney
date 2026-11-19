//! Port of CoreAccounting/Cards/CardsMigration.swift.

use std::collections::HashSet;

use core_kit::Uuid;
use core_kit::kit::text;
use core_kit::model::{PaymentCard, PaymentMethodKind};

use crate::accounts::reconcile_difference_ids::MaskedId;

/// An account as the update reads it, before any card exists.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MigratingCardAccount {
    pub id: Uuid,
    pub name: String,
    /// `None`: a kind this build does not know.
    pub kind: Option<PaymentMethodKind>,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct CardsMigrationPlan {
    pub cards: Vec<PaymentCard>,
    pub skipped: i64,
}

/// A card for every live account of the kind «card» an older build left.
pub struct CardsMigration;

impl CardsMigration {
    pub const ID_MASK: &'static [u8; 16] = b"cardcardcardcard";

    pub fn card_id(account: Uuid) -> Uuid {
        MaskedId::xor(account, Self::ID_MASK)
    }

    pub fn plan(accounts: &[MigratingCardAccount]) -> CardsMigrationPlan {
        let mut plan = CardsMigrationPlan::default();
        let mut seen = HashSet::new();
        for account in accounts.iter().filter(|a| a.kind == Some(PaymentMethodKind::Card) && !a.archived) {
            if !seen.insert(account.id) {
                continue;
            }
            let name = text::trimmed(&account.name);
            if name.is_empty() {
                plan.skipped += 1;
                continue;
            }
            plan.cards.push(PaymentCard {
                id: Self::card_id(account.id),
                account_id: account.id,
                name: name.to_string(),
                ..Default::default()
            });
        }
        plan
    }
}
