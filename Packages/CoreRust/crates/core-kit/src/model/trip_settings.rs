//! Port of CoreKit/Model/TripSettings.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The trip mode («Я в поездке»), kept in the `settings` table under these keys. A key that is
/// not there means no trip, so nothing is inserted up front; they travel inside the database of
/// the archive and in `settings.csv`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TripSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_event_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_card_event_id: Option<Uuid>,
}

impl Default for TripSettings {
    fn default() -> Self {
        TripSettings { active_event_id: None, return_card_event_id: None }
    }
}

impl TripSettings {
    pub const ACTIVE_EVENT_KEY: &'static str = "trip.activeEventId";
    pub const RETURN_CARD_KEY: &'static str = "trip.returnCardEventId";
    pub const STORAGE_KEYS: [&'static str; 2] = [Self::ACTIVE_EVENT_KEY, Self::RETURN_CARD_KEY];

    pub fn off() -> Self {
        Self::default()
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        TripSettings {
            active_event_id: values.get(Self::ACTIVE_EVENT_KEY).and_then(|v| Uuid::parse(v)),
            return_card_event_id: values.get(Self::RETURN_CARD_KEY).and_then(|v| Uuid::parse(v)),
        }
    }

    pub fn stored_values(&self) -> BTreeMap<String, Option<String>> {
        BTreeMap::from([
            (Self::ACTIVE_EVENT_KEY.to_string(), self.active_event_id.map(|id| id.uuid_string())),
            (Self::RETURN_CARD_KEY.to_string(), self.return_card_event_id.map(|id| id.uuid_string())),
        ])
    }
}
