//! Port of PlaceMarkTests.swift.
#![allow(non_snake_case)]
#![allow(clippy::float_arithmetic)]

use std::collections::BTreeMap;

use core_kit::model::{GeoPoint, PlaceGeofencing, PlaceMark};
use core_kit::{Instant, Uuid};

// Synthetic points near the equator and the meridian, where a degree is easy to count.
fn point(latitude: f64, longitude: f64) -> GeoPoint {
    GeoPoint::from_degrees(latitude, longitude).unwrap()
}

#[test]
fn aPointKeepsSevenDecimalsAsAnInteger() {
    let place = point(55.7558123, 37.6173456);
    assert_eq!(place.latitude_e7, 557_558_123);
    assert_eq!(place.longitude_e7, 376_173_456);
    assert_eq!(place.latitude(), 55.7558123);
}

#[test]
fn aPointOutsideTheGlobeIsRefused() {
    assert_eq!(GeoPoint::from_degrees(91.0, 0.0), None);
    assert_eq!(GeoPoint::from_degrees(0.0, 181.0), None);
    assert_eq!(GeoPoint::from_degrees(f64::NAN, 0.0), None);
    assert_eq!(GeoPoint::new(-900_000_001, 0), None);
}

#[test]
fn oneThousandthOfADegreeOfLatitudeIsAboutOneHundredElevenMetres() {
    let meters = point(0.0, 0.0).distance_meters(point(0.001, 0.0));
    assert!((110..=112).contains(&meters), "{meters}");
}

#[test]
fn distanceIsSymmetricAndZeroToItself() {
    let a = point(55.75, 37.61);
    let b = point(55.76, 37.63);
    assert_eq!(a.distance_meters(a), 0);
    assert_eq!(a.distance_meters(b), b.distance_meters(a));
}

#[test]
fn theRadiusStaysWithinWhatARegionCanBe() {
    let here = point(0.0, 0.0);
    assert_eq!(PlaceMark::new("A", here, 5).radius_meters, PlaceMark::MIN_RADIUS);
    assert_eq!(PlaceMark::new("A", here, 99_999).radius_meters, PlaceMark::MAX_RADIUS);
    assert_eq!(PlaceMark::new("A", here, PlaceMark::DEFAULT_RADIUS).radius_meters, PlaceMark::DEFAULT_RADIUS);
}

#[test]
fn theNearestMarksAreWatchedAndOnlyEnabledOnes() {
    let me = point(0.0, 0.0);
    let mut marks: Vec<PlaceMark> = (1..=30)
        .map(|step| PlaceMark::new(&format!("M{step}"), point(0.001 * f64::from(step), 0.0), PlaceMark::DEFAULT_RADIUS))
        .collect();
    marks[0].enabled = false;
    let watched = PlaceGeofencing::regions(&marks, me, 20);
    assert_eq!(watched.len(), 20);
    assert!(!watched.iter().any(|m| m.id == marks[0].id));
    assert_eq!(watched.first().map(|m| m.id), Some(marks[1].id));
    assert_eq!(watched.last().map(|m| m.id), Some(marks[20].id));
}

#[test]
fn fewerMarksThanTheLimitAreAllWatched() {
    let me = point(0.0, 0.0);
    let marks = [PlaceMark::new("A", point(0.01, 0.0), PlaceMark::DEFAULT_RADIUS)];
    assert_eq!(PlaceGeofencing::regions(&marks, me, 20).len(), 1);
    assert!(PlaceGeofencing::regions(&[], me, 20).is_empty());
    assert!(PlaceGeofencing::regions(&marks, me, 0).is_empty());
}

#[test]
fn aPlaceIsNotNotifiedTwiceWithinThePause() {
    let id = Uuid::new_v4();
    let now = Instant::from_seconds(1_800_000_000);
    assert!(PlaceGeofencing::should_notify(id, &BTreeMap::new(), now));
    let soon = BTreeMap::from([(id, now.adding_seconds(-3600))]);
    assert!(!PlaceGeofencing::should_notify(id, &soon, now));
    let long = BTreeMap::from([(id, now.adding_seconds(-PlaceGeofencing::PAUSE_SECONDS - 1))]);
    assert!(PlaceGeofencing::should_notify(id, &long, now));
    // Another place is not held back by this one.
    assert!(PlaceGeofencing::should_notify(Uuid::new_v4(), &soon, now));
}

#[test]
fn theMarkSurvivesAnEncodeAndDecode() {
    let mark = PlaceMark {
        place_id: Some(Uuid::new_v4()),
        category_id: Some(Uuid::new_v4()),
        ..PlaceMark::new("Shop", point(1.5, 2.5), 200)
    };
    let text = serde_json::to_string(&mark).unwrap();
    assert_eq!(serde_json::from_str::<PlaceMark>(&text).unwrap(), mark);
}
