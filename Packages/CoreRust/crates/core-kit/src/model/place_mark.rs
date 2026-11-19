//! Port of CoreKit/Model/PlaceMark.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A point on the globe as whole numbers of 1e-7 degree (about a centimetre): coordinates never
/// pass through a floating-point type in the books. Latitude −90…90, longitude −180…180.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeoPoint {
    pub latitude_e7: i64,
    pub longitude_e7: i64,
}

impl Default for GeoPoint {
    fn default() -> Self {
        GeoPoint { latitude_e7: Default::default(), longitude_e7: Default::default() }
    }
}

/// A place the owner marked on the map, to be reminded of the best way to pay when near it.
///
/// It lives only in the database of the device it was made on: it is neither sent to the other
/// devices nor written into a copy, and no coordinate goes into a log.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceMark {
    pub id: Uuid,
    pub name: String,
    pub point: GeoPoint,
    pub radius_meters: i64,
    /// The place of the books the mark stands for; the advice reads its history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_id: Option<Uuid>,
    /// What the owner buys here, when the place has no history to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    pub enabled: bool,
}

impl Default for PlaceMark {
    fn default() -> Self {
        PlaceMark {
            id: Uuid::new_v4(),
            name: Default::default(),
            point: Default::default(),
            radius_meters: PlaceMark::DEFAULT_RADIUS,
            place_id: None,
            category_id: None,
            enabled: true,
        }
    }
}

/// Which marks the system watches: it watches only so many regions at once.
pub struct PlaceGeofencing;

impl PlaceGeofencing {
    pub const SYSTEM_LIMIT: usize = 20;
    /// Seconds between two notifications of one mark.
    pub const PAUSE_SECONDS: i64 = 6 * 3600;

    /// The enabled marks nearest to `point`, at most `limit`; of equal distance the one with
    /// the smaller identifier first.
    pub fn regions(marks: &[PlaceMark], point: GeoPoint, limit: usize) -> Vec<PlaceMark> {
        if limit == 0 {
            return Vec::new();
        }
        let mut ranked: Vec<(PlaceMark, i64)> =
            marks.iter().filter(|m| m.enabled).map(|m| (m.clone(), m.point.distance_meters(point))).collect();
        ranked.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.id.cmp(&b.0.id)));
        ranked.into_iter().take(limit).map(|r| r.0).collect()
    }

    pub fn should_notify(mark_id: Uuid, last_notified: &BTreeMap<Uuid, Instant>, now: Instant) -> bool {
        match last_notified.get(&mark_id) {
            Some(last) => now.millis_since(*last) >= Self::PAUSE_SECONDS * 1000,
            None => true,
        }
    }
}

impl GeoPoint {
    pub const SCALE: i64 = 10_000_000;

    /// A point in 1e-7 degrees; `None` off the globe.
    pub fn new(latitude_e7: i64, longitude_e7: i64) -> Option<Self> {
        if latitude_e7.unsigned_abs() > (90 * Self::SCALE) as u64
            || longitude_e7.unsigned_abs() > (180 * Self::SCALE) as u64
        {
            return None;
        }
        Some(GeoPoint { latitude_e7, longitude_e7 })
    }

    // Degrees and metres of a map, never money: floating point is allowed here, as `stats-only`
    // allows it in Swift.
    #[allow(clippy::float_arithmetic)]
    pub fn from_degrees(latitude: f64, longitude: f64) -> Option<Self> {
        if !latitude.is_finite() || !longitude.is_finite() {
            return None;
        }
        let factor = Self::SCALE as f64;
        let scaled_latitude = (latitude * factor).round();
        let scaled_longitude = (longitude * factor).round();
        if scaled_latitude.abs() > 90.0 * factor || scaled_longitude.abs() > 180.0 * factor {
            return None;
        }
        Self::new(scaled_latitude as i64, scaled_longitude as i64)
    }

    #[allow(clippy::float_arithmetic)]
    pub fn latitude(&self) -> f64 {
        self.latitude_e7 as f64 / Self::SCALE as f64
    }

    #[allow(clippy::float_arithmetic)]
    pub fn longitude(&self) -> f64 {
        self.longitude_e7 as f64 / Self::SCALE as f64
    }

    /// The great-circle distance in metres, rounded.
    #[allow(clippy::float_arithmetic)]
    pub fn distance_meters(&self, other: GeoPoint) -> i64 {
        let radius = 6_371_000.0_f64;
        let lat1 = self.latitude() * std::f64::consts::PI / 180.0;
        let lat2 = other.latitude() * std::f64::consts::PI / 180.0;
        let d_lat = lat2 - lat1;
        let d_lon = (other.longitude() - self.longitude()) * std::f64::consts::PI / 180.0;
        let half_lat = (d_lat / 2.0).sin();
        let half_lon = (d_lon / 2.0).sin();
        let a = half_lat * half_lat + lat1.cos() * lat2.cos() * half_lon * half_lon;
        (2.0 * radius * a.sqrt().min(1.0).asin()).round() as i64
    }
}

impl PlaceMark {
    pub const MIN_RADIUS: i64 = 50;
    pub const MAX_RADIUS: i64 = 1_000;
    pub const DEFAULT_RADIUS: i64 = 150;

    pub fn new(name: &str, point: GeoPoint, radius_meters: i64) -> Self {
        PlaceMark {
            name: name.to_string(),
            point,
            radius_meters: radius_meters.clamp(Self::MIN_RADIUS, Self::MAX_RADIUS),
            ..Default::default()
        }
    }
}
