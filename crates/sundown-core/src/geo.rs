//! Geographic coordinates and offline location estimates.

use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

/// Validation errors for coordinates.
#[derive(Debug, Error, PartialEq)]
pub enum GeoError {
    #[error("latitude {0} is outside -90..=90")]
    Latitude(f64),
    #[error("longitude {0} is outside -180..=180")]
    Longitude(f64),
}

/// A location on Earth in decimal degrees (north and east positive).
///
/// Coordinates are rounded to 0.1° (about 11 km), which keeps sunset timing
/// within about 30 seconds while protecting the user's privacy.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawCoordinates", into = "RawCoordinates")]
pub struct Coordinates {
    latitude: f64,
    longitude: f64,
}

#[derive(Serialize, Deserialize)]
struct RawCoordinates {
    latitude: f64,
    longitude: f64,
}

impl TryFrom<RawCoordinates> for Coordinates {
    type Error = GeoError;
    fn try_from(raw: RawCoordinates) -> Result<Self, GeoError> {
        Coordinates::new(raw.latitude, raw.longitude)
    }
}

impl From<Coordinates> for RawCoordinates {
    fn from(c: Coordinates) -> Self {
        RawCoordinates {
            latitude: c.latitude,
            longitude: c.longitude,
        }
    }
}

fn round_tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

impl Coordinates {
    /// Validates and rounds a location to 0.1°.
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, GeoError> {
        if !(-90.0..=90.0).contains(&latitude) {
            return Err(GeoError::Latitude(latitude));
        }
        if !(-180.0..=180.0).contains(&longitude) {
            return Err(GeoError::Longitude(longitude));
        }
        Ok(Coordinates {
            latitude: round_tenth(latitude) + 0.0,
            longitude: round_tenth(longitude) + 0.0,
        })
    }

    pub fn latitude(&self) -> f64 {
        self.latitude
    }

    pub fn longitude(&self) -> f64 {
        self.longitude
    }
}

impl fmt::Display for Coordinates {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ns = if self.latitude < 0.0 { 'S' } else { 'N' };
        let ew = if self.longitude < 0.0 { 'W' } else { 'E' };
        write!(
            f,
            "{:.1}°{}, {:.1}°{}",
            self.latitude.abs(),
            ns,
            self.longitude.abs(),
            ew
        )
    }
}

/// Representative city coordinates for common IANA time zones. Used as a
/// private, offline first guess before the user sets a location.
const ZONES: &[(&str, f64, f64)] = &[
    ("Africa/Cairo", 30.0, 31.2),
    ("Africa/Johannesburg", -26.2, 28.0),
    ("Africa/Lagos", 6.5, 3.4),
    ("Africa/Nairobi", -1.3, 36.8),
    ("America/Anchorage", 61.2, -149.9),
    ("America/Argentina/Buenos_Aires", -34.6, -58.4),
    ("America/Bogota", 4.7, -74.1),
    ("America/Chicago", 41.9, -87.6),
    ("America/Denver", 39.7, -105.0),
    ("America/Halifax", 44.6, -63.6),
    ("America/Los_Angeles", 34.1, -118.2),
    ("America/Mexico_City", 19.4, -99.1),
    ("America/New_York", 40.7, -74.0),
    ("America/Phoenix", 33.4, -112.1),
    ("America/Santiago", -33.4, -70.7),
    ("America/Sao_Paulo", -23.6, -46.6),
    ("America/Toronto", 43.7, -79.4),
    ("America/Vancouver", 49.3, -123.1),
    ("Asia/Bangkok", 13.8, 100.5),
    ("Asia/Dubai", 25.2, 55.3),
    ("Asia/Hong_Kong", 22.3, 114.2),
    ("Asia/Jakarta", -6.2, 106.8),
    ("Asia/Jerusalem", 31.8, 35.2),
    ("Asia/Kolkata", 22.6, 88.4),
    ("Asia/Manila", 14.6, 121.0),
    ("Asia/Seoul", 37.6, 127.0),
    ("Asia/Shanghai", 31.2, 121.5),
    ("Asia/Singapore", 1.3, 103.8),
    ("Asia/Taipei", 25.0, 121.6),
    ("Asia/Tokyo", 35.7, 139.7),
    ("Atlantic/Reykjavik", 64.1, -21.9),
    ("Australia/Adelaide", -34.9, 138.6),
    ("Australia/Brisbane", -27.5, 153.0),
    ("Australia/Darwin", -12.5, 130.8),
    ("Australia/Hobart", -42.9, 147.3),
    ("Australia/Melbourne", -37.8, 145.0),
    ("Australia/Perth", -32.0, 115.9),
    ("Australia/Sydney", -33.9, 151.2),
    ("Europe/Amsterdam", 52.4, 4.9),
    ("Europe/Athens", 38.0, 23.7),
    ("Europe/Berlin", 52.5, 13.4),
    ("Europe/Dublin", 53.3, -6.3),
    ("Europe/Helsinki", 60.2, 24.9),
    ("Europe/Istanbul", 41.0, 29.0),
    ("Europe/Lisbon", 38.7, -9.1),
    ("Europe/London", 51.5, -0.1),
    ("Europe/Madrid", 40.4, -3.7),
    ("Europe/Moscow", 55.8, 37.6),
    ("Europe/Oslo", 59.9, 10.8),
    ("Europe/Paris", 48.9, 2.4),
    ("Europe/Rome", 41.9, 12.5),
    ("Europe/Stockholm", 59.3, 18.1),
    ("Europe/Warsaw", 52.2, 21.0),
    ("Europe/Zurich", 47.4, 8.5),
    ("Pacific/Auckland", -36.8, 174.8),
    ("Pacific/Honolulu", 21.3, -157.9),
];

/// Estimates coordinates from an IANA time-zone name, if known.
pub fn estimate_from_timezone(zone: &str) -> Option<Coordinates> {
    ZONES
        .iter()
        .find(|(name, _, _)| name.eq_ignore_ascii_case(zone))
        .and_then(|&(_, lat, lon)| Coordinates::new(lat, lon).ok())
}

/// Last-resort estimate from a UTC offset: equator-ish latitude is wrong, so
/// assume mid-northern latitude and derive longitude from the offset.
pub fn estimate_from_offset(offset_seconds: i32) -> Coordinates {
    let lon = (f64::from(offset_seconds) / 3600.0 * 15.0).clamp(-180.0, 180.0);
    Coordinates::new(40.0, lon).expect("clamped longitude is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_to_a_tenth_of_a_degree() {
        let c = Coordinates::new(34.0522, -118.2437).unwrap();
        assert_eq!(c.latitude(), 34.1);
        assert_eq!(c.longitude(), -118.2);
    }

    #[test]
    fn rejects_out_of_range() {
        assert_eq!(Coordinates::new(91.0, 0.0), Err(GeoError::Latitude(91.0)));
        assert_eq!(Coordinates::new(0.0, -181.0), Err(GeoError::Longitude(-181.0)));
        assert!(Coordinates::new(f64::NAN, 0.0).is_err());
        assert!(GeoError::Latitude(91.0).to_string().contains("latitude"));
        assert!(GeoError::Longitude(200.0).to_string().contains("longitude"));
    }

    #[test]
    fn displays_like_a_compass() {
        assert_eq!(Coordinates::new(34.0, -118.5).unwrap().to_string(), "34.0°N, 118.5°W");
        assert_eq!(Coordinates::new(-33.9, 151.2).unwrap().to_string(), "33.9°S, 151.2°E");
        assert_eq!(Coordinates::new(-0.01, 0.0).unwrap().to_string(), "0.0°N, 0.0°E");
    }

    #[test]
    fn serde_round_trip_validates() {
        let c = Coordinates::new(51.5, -0.1).unwrap();
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Coordinates>(&json).unwrap(), c);
        assert!(serde_json::from_str::<Coordinates>(r#"{"latitude":100,"longitude":0}"#).is_err());
    }

    #[test]
    fn timezone_estimates() {
        let la = estimate_from_timezone("america/los_angeles").unwrap();
        assert_eq!(la.latitude(), 34.1);
        assert!(estimate_from_timezone("Mars/Olympus_Mons").is_none());
        for (name, _, _) in ZONES {
            assert!(estimate_from_timezone(name).is_some(), "{name}");
        }
    }

    #[test]
    fn offset_estimate() {
        assert_eq!(estimate_from_offset(10 * 3600).longitude(), 150.0);
        assert_eq!(estimate_from_offset(-14 * 3600).longitude(), -180.0);
    }
}
