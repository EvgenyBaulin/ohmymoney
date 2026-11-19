//! Port of CoreKit/Model/ThingValuation.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A manual market valuation (`thing_valuations`). Its currency belongs to the observation, not
/// to its owner; each is its own row, so two devices adding one never meet.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThingValuation {
    pub id: Uuid,
    pub owner: Owner,
    pub owner_id: Uuid,
    pub day: DateOnly,
    pub amount_e4: AmountE4,
    pub currency: CurrencyCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Disambiguates observations on the same day without depending on database row order.
    pub recorded_at: Instant,
}

impl Default for ThingValuation {
    fn default() -> Self {
        ThingValuation {
            id: Uuid::new_v4(),
            owner: Default::default(),
            owner_id: Default::default(),
            day: Default::default(),
            amount_e4: Default::default(),
            currency: Default::default(),
            note: None,
            recorded_at: Instant::now(),
        }
    }
}

string_enum! {
    pub enum Owner {
        Asset = "asset",
        OwnedItem = "owned_item",
    }
}

impl ThingValuation {
    /// `Date.distantPast` of Foundation, to the second: 1 January of year 1 in the Julian
    /// calendar Foundation counts before 1582 (two days before the proleptic Gregorian one).
    pub const DISTANT_PAST: Instant = Instant::from_seconds(-62_135_769_600);

    /// The valuations of one thing, oldest day first; of one day the one recorded first, then
    /// by identifier.
    pub fn history(values: &[ThingValuation], owner: Owner, id: Uuid) -> Vec<ThingValuation> {
        let mut found: Vec<ThingValuation> =
            values.iter().filter(|v| v.owner == owner && v.owner_id == id).cloned().collect();
        found.sort_by(|a, b| a.day.cmp(&b.day).then(a.recorded_at.cmp(&b.recorded_at)).then(a.id.cmp(&b.id)));
        found
    }

    /// The valuations of an asset: the ones kept before valuations had their own table, then
    /// the updates.
    pub fn asset_history(asset: &Asset, legacy: &[AssetValuation], updates: &[ThingValuation]) -> Vec<ThingValuation> {
        let mut all: Vec<ThingValuation> = legacy
            .iter()
            .filter(|v| v.asset_id == asset.id)
            .map(|v| ThingValuation {
                id: v.id,
                owner: Owner::Asset,
                owner_id: asset.id,
                day: v.day,
                amount_e4: v.value_e4,
                currency: asset.currency.clone(),
                note: v.note.clone(),
                recorded_at: Self::DISTANT_PAST,
            })
            .collect();
        all.extend(updates.iter().cloned());
        Self::history(&all, Owner::Asset, asset.id)
    }

    pub fn latest(values: &[ThingValuation], owner: Owner, id: Uuid, through: DateOnly) -> Option<ThingValuation> {
        Self::history(values, owner, id).into_iter().rev().find(|v| v.day <= through)
    }
}
