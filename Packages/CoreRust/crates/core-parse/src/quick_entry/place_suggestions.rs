//! Places of the owner's list for what he types, with the sum he usually pays there.

use std::collections::HashMap;

use core_kit::kit::character;
use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::parsed_input::Entry;
use core_kit::{AmountE4, Decimal, Instant, Money, Uuid};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlacePurchase {
    pub place_id: Uuid,
    pub money: Money,
    pub occurred_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlaceSuggestion {
    pub place_id: Uuid,
    pub name: String,
    pub usual: Option<Money>,
    pub purchases: i64,
}

pub struct PlaceSuggestions;

impl PlaceSuggestions {
    pub const PURCHASES_CONSIDERED: usize = 5;

    /// The median of the last purchases at the place, in the currency of the latest.
    pub fn usual_amount(place_id: Uuid, history: &[PlacePurchase]) -> Option<Money> {
        let mut here: Vec<&PlacePurchase> = history.iter().filter(|p| p.place_id == place_id).collect();
        here.sort_by_key(|p| std::cmp::Reverse(p.occurred_at));
        let latest = *here.first()?;
        let mut amounts: Vec<AmountE4> = here
            .iter()
            .filter(|p| p.money.currency == latest.money.currency)
            .take(Self::PURCHASES_CONSIDERED)
            .map(|p| p.money.amount)
            .collect();
        amounts.sort();
        let middle = amounts.len() / 2;
        let amount = if amounts.len() % 2 == 1 {
            amounts[middle]
        } else {
            let mean = (amounts[middle - 1].decimal() + amounts[middle].decimal()).checked_div(Decimal::from(2));
            mean.and_then(|m| AmountE4::from_decimal(m).ok()).unwrap_or(amounts[middle])
        };
        Some(Money::new(amount, latest.money.currency.clone()))
    }

    pub fn suggest(typed: &str, places: &[Entry], history: &[PlacePurchase], limit: usize) -> Vec<PlaceSuggestion> {
        let query = NameKey::fold(typed);
        if query.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut counts: HashMap<Uuid, i64> = HashMap::new();
        let mut last_used: HashMap<Uuid, Instant> = HashMap::new();
        for purchase in history {
            *counts.entry(purchase.place_id).or_default() += 1;
            let last = last_used.entry(purchase.place_id).or_insert(purchase.occurred_at);
            *last = (*last).max(purchase.occurred_at);
        }
        let mut ranked: Vec<(i64, &Entry)> =
            places.iter().filter_map(|place| Self::match_rank(&query, place).map(|rank| (rank, place))).collect();
        ranked.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| counts.get(&right.1.id).unwrap_or(&0).cmp(counts.get(&left.1.id).unwrap_or(&0)))
                .then_with(|| last_used.get(&right.1.id).cmp(&last_used.get(&left.1.id)))
                .then_with(|| NameKey::fold(&left.1.name).cmp(&NameKey::fold(&right.1.name)))
        });
        ranked
            .into_iter()
            .take(limit)
            .map(|(_, place)| PlaceSuggestion {
                place_id: place.id,
                name: place.name.clone(),
                usual: Self::usual_amount(place.id, history),
                purchases: counts.get(&place.id).copied().unwrap_or(0),
            })
            .collect()
    }

    fn words(name: &str) -> Vec<String> {
        text::split_where(
            &NameKey::fold(name),
            |c| !character::is_letter(c) && !character::is_number(c),
            usize::MAX,
            true,
        )
        .into_iter()
        .map(String::from)
        .collect()
    }

    fn match_rank(query: &str, place: &Entry) -> Option<i64> {
        if NameKey::fold(&place.name).starts_with(query) {
            return Some(0);
        }
        if Self::words(&place.name).iter().any(|w| w.starts_with(query)) {
            return Some(1);
        }
        for alias in &place.aliases {
            if NameKey::fold(alias).starts_with(query) || Self::words(alias).iter().any(|w| w.starts_with(query)) {
                return Some(2);
            }
        }
        None
    }
}
