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

/// A named place with its time zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub name: &'static str,
    pub zone: &'static str,
    pub latitude: f64,
    pub longitude: f64,
}

impl Place {
    pub fn coordinates(&self) -> Coordinates {
        Coordinates::new(self.latitude, self.longitude).expect("built-in places are valid")
    }
}

const fn p(name: &'static str, zone: &'static str, latitude: f64, longitude: f64) -> Place {
    Place {
        name,
        zone,
        latitude,
        longitude,
    }
}

/// Built-in places for offline search and time-zone estimates. The first
/// place listed for a zone is that zone's estimate.
pub const PLACES: &[Place] = &[
    p("Cairo, Egypt", "Africa/Cairo", 30.0, 31.2),
    p(
        "Johannesburg, South Africa",
        "Africa/Johannesburg",
        -26.2,
        28.0,
    ),
    p("Lagos, Nigeria", "Africa/Lagos", 6.5, 3.4),
    p("Nairobi, Kenya", "Africa/Nairobi", -1.3, 36.8),
    p("Anchorage, AK", "America/Anchorage", 61.2, -149.9),
    p(
        "Buenos Aires, Argentina",
        "America/Argentina/Buenos_Aires",
        -34.6,
        -58.4,
    ),
    p("Bogotá, Colombia", "America/Bogota", 4.7, -74.1),
    p("Chicago, IL", "America/Chicago", 41.9, -87.6),
    p("Austin, TX", "America/Chicago", 30.3, -97.7),
    p("Dallas, TX", "America/Chicago", 32.8, -96.8),
    p("Houston, TX", "America/Chicago", 29.8, -95.4),
    p("Denver, CO", "America/Denver", 39.7, -105.0),
    p("Halifax, Canada", "America/Halifax", 44.6, -63.6),
    p("Los Angeles, CA", "America/Los_Angeles", 34.0, -118.5),
    p("San Francisco, CA", "America/Los_Angeles", 37.8, -122.4),
    p("Seattle, WA", "America/Los_Angeles", 47.6, -122.3),
    p("Portland, OR", "America/Los_Angeles", 45.5, -122.7),
    p("San Diego, CA", "America/Los_Angeles", 32.7, -117.2),
    p("Mexico City, Mexico", "America/Mexico_City", 19.4, -99.1),
    p("New York, NY", "America/New_York", 40.7, -74.0),
    p("Boston, MA", "America/New_York", 42.4, -71.1),
    p("Washington, DC", "America/New_York", 38.9, -77.0),
    p("Atlanta, GA", "America/New_York", 33.7, -84.4),
    p("Miami, FL", "America/New_York", 25.8, -80.2),
    p("Phoenix, AZ", "America/Phoenix", 33.4, -112.1),
    p("Santiago, Chile", "America/Santiago", -33.4, -70.7),
    p("São Paulo, Brazil", "America/Sao_Paulo", -23.6, -46.6),
    p("Toronto, Canada", "America/Toronto", 43.7, -79.4),
    p("Montreal, Canada", "America/Toronto", 45.5, -73.6),
    p("Vancouver, Canada", "America/Vancouver", 49.3, -123.1),
    p("Bangkok, Thailand", "Asia/Bangkok", 13.8, 100.5),
    p("Dubai, UAE", "Asia/Dubai", 25.2, 55.3),
    p("Hong Kong", "Asia/Hong_Kong", 22.3, 114.2),
    p("Jakarta, Indonesia", "Asia/Jakarta", -6.2, 106.8),
    p("Jerusalem, Israel", "Asia/Jerusalem", 31.8, 35.2),
    p("Kolkata, India", "Asia/Kolkata", 22.6, 88.4),
    p("Mumbai, India", "Asia/Kolkata", 19.1, 72.9),
    p("Delhi, India", "Asia/Kolkata", 28.6, 77.2),
    p("Bengaluru, India", "Asia/Kolkata", 13.0, 77.6),
    p("Manila, Philippines", "Asia/Manila", 14.6, 121.0),
    p("Seoul, South Korea", "Asia/Seoul", 37.6, 127.0),
    p("Shanghai, China", "Asia/Shanghai", 31.2, 121.5),
    p("Beijing, China", "Asia/Shanghai", 39.9, 116.4),
    p("Singapore", "Asia/Singapore", 1.3, 103.8),
    p("Taipei, Taiwan", "Asia/Taipei", 25.0, 121.6),
    p("Tokyo, Japan", "Asia/Tokyo", 35.7, 139.7),
    p("Reykjavík, Iceland", "Atlantic/Reykjavik", 64.1, -21.9),
    p("Adelaide, SA", "Australia/Adelaide", -34.9, 138.6),
    p("Brisbane, QLD", "Australia/Brisbane", -27.5, 153.0),
    p("Darwin, NT", "Australia/Darwin", -12.5, 130.8),
    p("Hobart, TAS", "Australia/Hobart", -42.9, 147.3),
    p("Melbourne, VIC", "Australia/Melbourne", -37.8, 145.0),
    p("Perth, WA", "Australia/Perth", -32.0, 115.9),
    p("Sydney, NSW", "Australia/Sydney", -33.9, 151.2),
    p("Canberra, ACT", "Australia/Sydney", -35.3, 149.1),
    p("Amsterdam, Netherlands", "Europe/Amsterdam", 52.4, 4.9),
    p("Athens, Greece", "Europe/Athens", 38.0, 23.7),
    p("Berlin, Germany", "Europe/Berlin", 52.5, 13.4),
    p("Munich, Germany", "Europe/Berlin", 48.1, 11.6),
    p("Dublin, Ireland", "Europe/Dublin", 53.3, -6.3),
    p("Helsinki, Finland", "Europe/Helsinki", 60.2, 24.9),
    p("Istanbul, Türkiye", "Europe/Istanbul", 41.0, 29.0),
    p("Lisbon, Portugal", "Europe/Lisbon", 38.7, -9.1),
    p("London, UK", "Europe/London", 51.5, -0.1),
    p("Edinburgh, UK", "Europe/London", 56.0, -3.2),
    p("Madrid, Spain", "Europe/Madrid", 40.4, -3.7),
    p("Barcelona, Spain", "Europe/Madrid", 41.4, 2.2),
    p("Moscow, Russia", "Europe/Moscow", 55.8, 37.6),
    p("Oslo, Norway", "Europe/Oslo", 59.9, 10.8),
    p("Paris, France", "Europe/Paris", 48.9, 2.4),
    p("Rome, Italy", "Europe/Rome", 41.9, 12.5),
    p("Stockholm, Sweden", "Europe/Stockholm", 59.3, 18.1),
    p("Warsaw, Poland", "Europe/Warsaw", 52.2, 21.0),
    p("Zürich, Switzerland", "Europe/Zurich", 47.4, 8.5),
    p("Auckland, New Zealand", "Pacific/Auckland", -36.8, 174.8),
    p("Wellington, New Zealand", "Pacific/Auckland", -41.3, 174.8),
    p("Honolulu, HI", "Pacific/Honolulu", 21.3, -157.9),
];

/// Estimates coordinates from an IANA time-zone name, if known.
pub fn estimate_from_timezone(zone: &str) -> Option<Place> {
    PLACES
        .iter()
        .find(|p| p.zone.eq_ignore_ascii_case(zone))
        .copied()
}

fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'ã' | 'â' => 'a',
            'é' | 'è' => 'e',
            'í' => 'i',
            'ó' | 'ö' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

/// Places whose name contains `query` (accent- and case-insensitive),
/// prefix matches first, at most `limit`.
pub fn search(query: &str, limit: usize) -> Vec<Place> {
    let q = fold(query.trim());
    if q.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(bool, Place)> = PLACES
        .iter()
        .filter_map(|p| {
            let name = fold(p.name);
            name.contains(&q).then(|| (!name.starts_with(&q), *p))
        })
        .collect();
    hits.sort_by_key(|(not_prefix, _)| *not_prefix);
    hits.into_iter().take(limit).map(|(_, p)| p).collect()
}

/// The closest built-in place within about 100 km.
pub fn nearest(c: Coordinates) -> Option<Place> {
    PLACES
        .iter()
        .map(|p| {
            let dlat = p.latitude - c.latitude();
            let dlon = (p.longitude - c.longitude()) * c.latitude().to_radians().cos();
            (dlat * dlat + dlon * dlon, *p)
        })
        .filter(|(d2, _)| *d2 <= 1.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

/// Parses `34.0, -118.5`, `34.0°N, 118.5°W` or `34N 118.5W`.
pub fn parse_coordinates(text: &str) -> Option<Coordinates> {
    let cleaned = text.replace(['°', ','], " ");
    let parts: Vec<&str> = cleaned.split_whitespace().collect();
    let mut values = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let token = parts[i];
        let (num, mut hemi) = match token.find(|c: char| c.is_ascii_alphabetic()) {
            Some(pos) => (&token[..pos], Some(&token[pos..])),
            None => (token, None),
        };
        if hemi.is_none()
            && let Some(next) = parts
                .get(i + 1)
                .filter(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_alphabetic()))
        {
            hemi = Some(next);
            i += 1;
        }
        let mut v: f64 = num.parse().ok()?;
        match hemi.map(|h| h.to_ascii_uppercase()) {
            Some(h) if h == "S" || h == "W" => v = -v.abs(),
            Some(h) if h == "N" || h == "E" => v = v.abs(),
            Some(_) => return None,
            None => {}
        }
        values.push(v);
        i += 1;
    }
    match values.as_slice() {
        [lat, lon] => Coordinates::new(*lat, *lon).ok(),
        _ => None,
    }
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
        assert_eq!(
            Coordinates::new(0.0, -181.0),
            Err(GeoError::Longitude(-181.0))
        );
        assert!(Coordinates::new(f64::NAN, 0.0).is_err());
        assert!(GeoError::Latitude(91.0).to_string().contains("latitude"));
        assert!(GeoError::Longitude(200.0).to_string().contains("longitude"));
    }

    #[test]
    fn displays_like_a_compass() {
        assert_eq!(
            Coordinates::new(34.0, -118.5).unwrap().to_string(),
            "34.0°N, 118.5°W"
        );
        assert_eq!(
            Coordinates::new(-33.9, 151.2).unwrap().to_string(),
            "33.9°S, 151.2°E"
        );
        assert_eq!(
            Coordinates::new(-0.01, 0.0).unwrap().to_string(),
            "0.0°N, 0.0°E"
        );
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
        assert_eq!(la.name, "Los Angeles, CA");
        assert_eq!(la.coordinates().to_string(), "34.0°N, 118.5°W");
        assert!(estimate_from_timezone("Mars/Olympus_Mons").is_none());
        for p in PLACES {
            assert!(estimate_from_timezone(p.zone).is_some(), "{}", p.name);
            assert!(Coordinates::new(p.latitude, p.longitude).is_ok());
        }
    }

    #[test]
    fn city_search() {
        assert_eq!(search("los", 5)[0].name, "Los Angeles, CA");
        assert_eq!(search("sao paulo", 5)[0].name, "São Paulo, Brazil");
        let york = search("york", 5);
        assert_eq!(york[0].name, "New York, NY");
        let a = search("a", 3);
        assert_eq!(a.len(), 3);
        assert!(a.iter().all(|p| p.name.to_lowercase().starts_with('a')));
        assert!(search("  ", 5).is_empty());
        assert!(search("zzzz", 5).is_empty());
    }

    #[test]
    fn nearest_place() {
        assert_eq!(
            nearest(Coordinates::new(34.05, -118.3).unwrap())
                .unwrap()
                .name,
            "Los Angeles, CA"
        );
        assert!(nearest(Coordinates::new(0.0, -140.0).unwrap()).is_none());
    }

    #[test]
    fn parses_coordinates() {
        let la = Coordinates::new(34.0, -118.5).unwrap();
        assert_eq!(parse_coordinates("34.0, -118.5"), Some(la));
        assert_eq!(parse_coordinates("34.0°N, 118.5°W"), Some(la));
        assert_eq!(parse_coordinates("34N 118.5W"), Some(la));
        assert_eq!(parse_coordinates("34 N 118.5 W"), Some(la));
        assert_eq!(
            parse_coordinates("33.9S 151.2E"),
            Some(Coordinates::new(-33.9, 151.2).unwrap())
        );
        assert_eq!(parse_coordinates("34X 118W"), None);
        assert_eq!(parse_coordinates("Los Angeles"), None);
        assert_eq!(parse_coordinates("1 2 3"), None);
        assert_eq!(parse_coordinates("95, 0"), None);
    }

    #[test]
    fn offset_estimate() {
        assert_eq!(estimate_from_offset(10 * 3600).longitude(), 150.0);
        assert_eq!(estimate_from_offset(-14 * 3600).longitude(), -180.0);
    }
}
