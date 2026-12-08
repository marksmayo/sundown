//! Sun position (NOAA solar calculator equations) and sunrise/sunset search.
//!
//! Events are found by scanning the elevation curve and bisecting the
//! crossing, which works identically at every latitude: polar day and polar
//! night simply yield no crossing instead of NaN.

use crate::geo::Coordinates;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

/// Elevation of the sun's centre at apparent sunrise/sunset (refraction and
/// solar radius included), in degrees.
pub const HORIZON_DEGREES: f64 = -0.833;

const SCAN_STEP_MINUTES: i64 = 10;
const BISECT_ITERATIONS: u32 = 10; // 600 s / 2^10 < 1 s

/// Solar elevation above the horizon in degrees at instant `t`.
pub fn elevation(t: DateTime<Utc>, at: Coordinates) -> f64 {
    let unix = t.timestamp() as f64 + f64::from(t.timestamp_subsec_millis()) / 1000.0;
    let jd = unix / 86_400.0 + 2_440_587.5;
    let tc = (jd - 2_451_545.0) / 36_525.0;

    let l0 = (280.466_46 + tc * (36_000.769_83 + tc * 0.000_303_2)).rem_euclid(360.0);
    let m = 357.529_11 + tc * (35_999.050_29 - 0.000_153_7 * tc);
    let e = 0.016_708_634 - tc * (0.000_042_037 + 0.000_000_126_7 * tc);
    let m_rad = m.to_radians();
    let c = m_rad.sin() * (1.914_602 - tc * (0.004_817 + 0.000_014 * tc))
        + (2.0 * m_rad).sin() * (0.019_993 - 0.000_101 * tc)
        + (3.0 * m_rad).sin() * 0.000_289;
    let true_long = l0 + c;
    let omega = (125.04 - 1934.136 * tc).to_radians();
    let lambda = (true_long - 0.005_69 - 0.004_78 * omega.sin()).to_radians();
    let eps0 =
        23.0 + (26.0 + (21.448 - tc * (46.815 + tc * (0.000_59 - tc * 0.001_813))) / 60.0) / 60.0;
    let eps = (eps0 + 0.002_56 * omega.cos()).to_radians();
    let decl = (eps.sin() * lambda.sin()).asin();

    let y = (eps / 2.0).tan().powi(2);
    let l0r = l0.to_radians();
    let eq_time = 4.0
        * (y * (2.0 * l0r).sin() - 2.0 * e * m_rad.sin()
            + 4.0 * e * y * m_rad.sin() * (2.0 * l0r).cos()
            - 0.5 * y * y * (4.0 * l0r).sin()
            - 1.25 * e * e * (2.0 * m_rad).sin())
        .to_degrees();

    let minutes = unix.rem_euclid(86_400.0) / 60.0;
    let true_solar = (minutes + eq_time + 4.0 * at.longitude()).rem_euclid(1440.0);
    let hour_angle = (true_solar / 4.0 - 180.0).to_radians();

    let lat = at.latitude().to_radians();
    let cos_zenith =
        (lat.sin() * decl.sin() + lat.cos() * decl.cos() * hour_angle.cos()).clamp(-1.0, 1.0);
    90.0 - cos_zenith.acos().to_degrees()
}

/// Which crossing of the horizon to look for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SunEvent {
    Sunrise,
    Sunset,
}

/// Search direction in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

fn crosses(event: SunEvent, earlier: f64, later: f64) -> bool {
    match event {
        SunEvent::Sunrise => earlier < HORIZON_DEGREES && later >= HORIZON_DEGREES,
        SunEvent::Sunset => earlier >= HORIZON_DEGREES && later < HORIZON_DEGREES,
    }
}

fn bisect(
    event: SunEvent,
    mut lo: DateTime<Utc>,
    mut hi: DateTime<Utc>,
    at: Coordinates,
) -> DateTime<Utc> {
    let before = |t| elevation(t, at) >= HORIZON_DEGREES;
    let lo_up = match event {
        SunEvent::Sunrise => false,
        SunEvent::Sunset => true,
    };
    for _ in 0..BISECT_ITERATIONS {
        let mid = lo + (hi - lo) / 2;
        if before(mid) == lo_up {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

/// Finds the nearest `event` from `from` in `direction`, looking at most
/// `within` away. Returns `None` during polar day/night.
pub fn find_event(
    from: DateTime<Utc>,
    at: Coordinates,
    event: SunEvent,
    direction: Direction,
    within: Duration,
) -> Option<DateTime<Utc>> {
    let step = Duration::minutes(SCAN_STEP_MINUTES);
    let steps = (within.num_minutes() / SCAN_STEP_MINUTES).max(1);
    let mut a = from;
    let mut ea = elevation(a, at);
    for _ in 0..steps {
        let b = match direction {
            Direction::Forward => a + step,
            Direction::Backward => a - step,
        };
        let eb = elevation(b, at);
        let (t0, e0, t1, e1) = match direction {
            Direction::Forward => (a, ea, b, eb),
            Direction::Backward => (b, eb, a, ea),
        };
        if crosses(event, e0, e1) {
            return Some(bisect(event, t0, t1, at));
        }
        a = b;
        ea = eb;
    }
    None
}

/// The sun's daily situation around an instant.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SunTimes {
    pub previous_sunrise: Option<DateTime<Utc>>,
    pub previous_sunset: Option<DateTime<Utc>>,
    pub next_sunrise: Option<DateTime<Utc>>,
    pub next_sunset: Option<DateTime<Utc>>,
    pub elevation: f64,
}

impl SunTimes {
    /// Computes sun events within 36 hours either side of `now`.
    pub fn around(now: DateTime<Utc>, at: Coordinates) -> Self {
        let window = Duration::hours(36);
        SunTimes {
            previous_sunrise: find_event(now, at, SunEvent::Sunrise, Direction::Backward, window),
            previous_sunset: find_event(now, at, SunEvent::Sunset, Direction::Backward, window),
            next_sunrise: find_event(now, at, SunEvent::Sunrise, Direction::Forward, window),
            next_sunset: find_event(now, at, SunEvent::Sunset, Direction::Forward, window),
            elevation: elevation(now, at),
        }
    }

    /// Whether the sun is above the horizon.
    pub fn is_up(&self) -> bool {
        self.elevation >= HORIZON_DEGREES
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn la() -> Coordinates {
        Coordinates::new(34.0, -118.5).unwrap()
    }

    fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
    }

    #[test]
    fn noon_is_high_midnight_is_low() {
        // Solar noon in LA ≈ 19:54 UTC in June.
        let noon = elevation(utc(2026, 6, 21, 19, 54), la());
        assert!((78.0..80.5).contains(&noon), "{noon}");
        let midnight = elevation(utc(2026, 6, 21, 7, 54), la());
        assert!(midnight < -30.0, "{midnight}");
    }

    #[test]
    fn equinox_equator_noon_is_near_zenith() {
        let eq = Coordinates::new(0.0, 0.0).unwrap();
        let e = elevation(utc(2026, 3, 20, 12, 7), eq);
        assert!(e > 88.0, "{e}");
    }

    #[test]
    fn la_summer_sunrise_and_sunset_match_almanac() {
        // NOAA: LA (34.0N 118.5W) 2026-06-21 sunrise ≈ 12:42 UTC, sunset ≈ 03:08 UTC (+1d).
        let start = utc(2026, 6, 21, 8, 0);
        let rise = find_event(
            start,
            la(),
            SunEvent::Sunrise,
            Direction::Forward,
            Duration::hours(24),
        )
        .unwrap();
        let set = find_event(
            start,
            la(),
            SunEvent::Sunset,
            Direction::Forward,
            Duration::hours(24),
        )
        .unwrap();
        assert!(
            (rise - utc(2026, 6, 21, 12, 42)).num_minutes().abs() <= 3,
            "{rise}"
        );
        assert!(
            (set - utc(2026, 6, 22, 3, 8)).num_minutes().abs() <= 3,
            "{set}"
        );
    }

    #[test]
    fn backward_search_finds_previous_event() {
        let now = utc(2026, 6, 21, 18, 0);
        let rise = find_event(
            now,
            la(),
            SunEvent::Sunrise,
            Direction::Backward,
            Duration::hours(24),
        )
        .unwrap();
        assert!(rise < now && (now - rise).num_hours() < 6, "{rise}");
        let set = find_event(
            now,
            la(),
            SunEvent::Sunset,
            Direction::Backward,
            Duration::hours(24),
        )
        .unwrap();
        assert!(set < rise);
    }

    #[test]
    fn polar_day_and_night_have_no_events() {
        let svalbard = Coordinates::new(78.2, 15.6).unwrap();
        let summer = SunTimes::around(utc(2026, 6, 21, 0, 0), svalbard);
        assert!(summer.next_sunset.is_none() && summer.next_sunrise.is_none());
        assert!(summer.is_up());
        let winter = SunTimes::around(utc(2026, 12, 21, 12, 0), svalbard);
        assert!(winter.previous_sunrise.is_none() && winter.next_sunrise.is_none());
        assert!(!winter.is_up());
    }

    #[test]
    fn sun_times_around_noon() {
        let t = SunTimes::around(utc(2026, 6, 21, 19, 54), la());
        assert!(t.is_up());
        assert!(t.previous_sunrise.unwrap() < t.next_sunset.unwrap());
        assert!(t.previous_sunset.unwrap() < t.previous_sunrise.unwrap());
        assert!(t.next_sunrise.unwrap() > t.next_sunset.unwrap());
    }

    #[test]
    fn short_window_still_scans_once() {
        let r = find_event(
            utc(2026, 6, 21, 12, 40),
            la(),
            SunEvent::Sunrise,
            Direction::Forward,
            Duration::seconds(1),
        );
        assert!(r.is_some());
    }
}
