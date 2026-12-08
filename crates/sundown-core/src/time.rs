//! Clocks, time zones and local wall-clock times.

use chrono::{
    DateTime, Duration, Local, LocalResult, NaiveDateTime, NaiveTime, Offset, TimeZone, Utc,
};

/// Longest DST gap we step across when resolving a local time.
const MAX_GAP_MINUTES: u32 = 180;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Source of the current instant.
pub trait Clock: Send {
    fn now(&self) -> DateTime<Utc>;
}

/// The operating-system clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// A clock that only moves when told to (tests, benchmarks, previews).
#[derive(Clone, Debug)]
pub struct ManualClock(std::sync::Arc<std::sync::Mutex<DateTime<Utc>>>);

impl ManualClock {
    pub fn new(start: DateTime<Utc>) -> Self {
        ManualClock(std::sync::Arc::new(std::sync::Mutex::new(start)))
    }

    pub fn set(&self, t: DateTime<Utc>) {
        *self.0.lock().expect("clock lock") = t;
    }

    pub fn advance(&self, d: Duration) {
        let mut t = self.0.lock().expect("clock lock");
        *t += d;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("clock lock")
    }
}

/// Converts between UTC instants and local wall-clock time.
pub trait TimeZoneProvider: Send {
    /// Local wall-clock time at instant `t`.
    fn to_local(&self, t: DateTime<Utc>) -> NaiveDateTime;
    /// The instant at which local wall-clock time is `local`.
    fn to_utc(&self, local: NaiveDateTime) -> DateTime<Utc>;
    /// The UTC offset in seconds at instant `t`.
    fn offset_seconds(&self, t: DateTime<Utc>) -> i32;
}

/// Adapts any `chrono` time zone (e.g. `Local`, `chrono_tz::Tz`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Zone<Z>(pub Z);

/// The system's local time zone.
pub fn local_zone() -> Zone<Local> {
    Zone(Local)
}

impl<Z> TimeZoneProvider for Zone<Z>
where
    Z: TimeZone + Send,
{
    fn to_local(&self, t: DateTime<Utc>) -> NaiveDateTime {
        t.with_timezone(&self.0).naive_local()
    }

    fn to_utc(&self, local: NaiveDateTime) -> DateTime<Utc> {
        // Resolve through the zone's rules so DST is honoured. A time that
        // happens twice (fall back) uses the first; a time that never
        // happens (spring forward) moves to the first valid minute after.
        let mut probe = local;
        for _ in 0..=MAX_GAP_MINUTES {
            match self.0.from_local_datetime(&probe) {
                LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => {
                    return t.with_timezone(&Utc);
                }
                LocalResult::None => probe += Duration::minutes(1),
            }
        }
        // Unreachable for real zones: fall back to the current offset.
        let offset = self.0.offset_from_utc_datetime(&local).fix();
        (local - Duration::seconds(i64::from(offset.local_minus_utc()))).and_utc()
    }

    fn offset_seconds(&self, t: DateTime<Utc>) -> i32 {
        self.0
            .offset_from_utc_datetime(&t.naive_utc())
            .fix()
            .local_minus_utc()
    }
}

/// A local time of day with minute precision (e.g. a wake time).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "u16", into = "u16")]
pub struct WallTime(u16);

const MINUTES_PER_DAY: i32 = 1440;

impl WallTime {
    /// Creates a time from hours and minutes, wrapping past midnight.
    pub fn new(hour: u32, minute: u32) -> Self {
        Self::from_minutes((hour * 60 + minute) as i32)
    }

    /// Creates a time from minutes after midnight, wrapping in both directions.
    pub fn from_minutes(minutes: i32) -> Self {
        WallTime(minutes.rem_euclid(MINUTES_PER_DAY) as u16)
    }

    pub fn minutes(self) -> u16 {
        self.0
    }

    pub fn hour(self) -> u32 {
        u32::from(self.0 / 60)
    }

    pub fn minute(self) -> u32 {
        u32::from(self.0 % 60)
    }

    /// Adds (or subtracts) minutes, wrapping around midnight.
    pub fn step(self, minutes: i32) -> Self {
        Self::from_minutes(i32::from(self.0) + minutes)
    }

    fn naive(self) -> NaiveTime {
        NaiveTime::from_hms_opt(self.hour(), self.minute(), 0).expect("valid wall time")
    }

    /// The next instant at or after `now` (exclusive) when the local clock
    /// reads this time.
    pub fn next_after(self, now: DateTime<Utc>, zone: &dyn TimeZoneProvider) -> DateTime<Utc> {
        let local = zone.to_local(now);
        let mut candidate = zone.to_utc(local.date().and_time(self.naive()));
        let mut day = 0;
        while candidate <= now && day < 3 {
            day += 1;
            let date = local.date() + Duration::days(day);
            candidate = zone.to_utc(date.and_time(self.naive()));
        }
        candidate
    }

    /// The most recent instant at or before `now` when the local clock read
    /// this time.
    pub fn previous_before(self, now: DateTime<Utc>, zone: &dyn TimeZoneProvider) -> DateTime<Utc> {
        let local = zone.to_local(now);
        let mut candidate = zone.to_utc(local.date().and_time(self.naive()));
        let mut day = 0;
        while candidate > now && day < 3 {
            day += 1;
            let date = local.date() - Duration::days(day);
            candidate = zone.to_utc(date.and_time(self.naive()));
        }
        candidate
    }
}

impl Default for WallTime {
    fn default() -> Self {
        WallTime::new(7, 0)
    }
}

impl From<u16> for WallTime {
    fn from(m: u16) -> Self {
        WallTime::from_minutes(i32::from(m))
    }
}

impl From<WallTime> for u16 {
    fn from(w: WallTime) -> Self {
        w.0
    }
}

impl fmt::Display for WallTime {
    /// 12-hour clock, e.g. `6:30 AM`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let h = self.hour();
        let (h12, suffix) = match h {
            0 => (12, "AM"),
            1..=11 => (h, "AM"),
            12 => (12, "PM"),
            _ => (h - 12, "PM"),
        };
        write!(f, "{}:{:02} {}", h12, self.minute(), suffix)
    }
}

/// Human-friendly duration such as "4 hours", "25 minutes", "1 hour".
pub fn humanize(d: Duration) -> String {
    let secs = d.num_seconds().abs();
    let plural = |n: i64, unit: &str| {
        if n == 1 {
            format!("1 {unit}")
        } else {
            format!("{n} {unit}s")
        }
    };
    if secs < 60 {
        "less than a minute".to_string()
    } else if secs < 3600 {
        plural((secs + 30) / 60, "minute")
    } else {
        plural((secs + 1800) / 3600, "hour")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, NaiveDate};

    fn zone(hours: i32) -> Zone<FixedOffset> {
        Zone(FixedOffset::east_opt(hours * 3600).unwrap())
    }

    fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
    }

    #[test]
    fn system_clock_is_close_to_now() {
        let delta = SystemClock.now() - Utc::now();
        assert!(delta.num_seconds().abs() < 2);
        let _ = local_zone().offset_seconds(Utc::now());
    }

    #[test]
    fn manual_clock_moves_on_request() {
        let c = ManualClock::new(utc(2026, 1, 1, 0, 0));
        c.advance(Duration::minutes(5));
        assert_eq!(c.now(), utc(2026, 1, 1, 0, 5));
        c.set(utc(2027, 1, 1, 0, 0));
        assert_eq!(c.clone().now(), utc(2027, 1, 1, 0, 0));
    }

    #[test]
    fn wall_time_wraps() {
        assert_eq!(WallTime::new(25, 0), WallTime::new(1, 0));
        assert_eq!(WallTime::from_minutes(-30), WallTime::new(23, 30));
        assert_eq!(WallTime::new(23, 45).step(30), WallTime::new(0, 15));
        assert_eq!(WallTime::new(0, 15).step(-30), WallTime::new(23, 45));
        assert_eq!(WallTime::new(6, 30).minutes(), 390);
        assert_eq!(WallTime::from(390u16), WallTime::new(6, 30));
        assert_eq!(u16::from(WallTime::new(6, 30)), 390);
        assert_eq!(WallTime::default(), WallTime::new(7, 0));
    }

    #[test]
    fn wall_time_displays_twelve_hour() {
        assert_eq!(WallTime::new(6, 30).to_string(), "6:30 AM");
        assert_eq!(WallTime::new(0, 5).to_string(), "12:05 AM");
        assert_eq!(WallTime::new(12, 0).to_string(), "12:00 PM");
        assert_eq!(WallTime::new(18, 45).to_string(), "6:45 PM");
    }

    #[test]
    fn next_and_previous_in_fixed_zone() {
        let z = zone(10);
        let now = utc(2026, 1, 1, 0, 0); // 10:00 local
        let wake = WallTime::new(6, 30);
        assert_eq!(wake.next_after(now, &z), utc(2026, 1, 1, 20, 30));
        assert_eq!(wake.previous_before(now, &z), utc(2025, 12, 31, 20, 30));
        let later = WallTime::new(11, 0);
        assert_eq!(later.next_after(now, &z), utc(2026, 1, 1, 1, 0));
        assert_eq!(later.previous_before(now, &z), utc(2025, 12, 31, 1, 0));
    }

    #[test]
    fn exact_match_is_previous_not_next() {
        let z = zone(0);
        let now = utc(2026, 1, 1, 7, 0);
        let wake = WallTime::new(7, 0);
        assert_eq!(wake.previous_before(now, &z), now);
        assert_eq!(wake.next_after(now, &z), utc(2026, 1, 2, 7, 0));
    }

    #[test]
    fn zone_conversions() {
        let z = zone(-5);
        let t = utc(2026, 1, 1, 12, 0);
        assert_eq!(z.offset_seconds(t), -5 * 3600);
        let local = NaiveDate::from_ymd_opt(2026, 1, 1)
            .unwrap()
            .and_hms_opt(7, 0, 0)
            .unwrap();
        assert_eq!(z.to_local(t), local);
        assert_eq!(z.to_utc(local), t);
    }

    #[test]
    fn humanize_durations() {
        assert_eq!(humanize(Duration::seconds(20)), "less than a minute");
        assert_eq!(humanize(Duration::minutes(1)), "1 minute");
        assert_eq!(humanize(Duration::minutes(25)), "25 minutes");
        assert_eq!(humanize(Duration::minutes(-90)), "2 hours");
        assert_eq!(humanize(Duration::minutes(61)), "1 hour");
    }
}
