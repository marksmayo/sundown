//! Nightly wind-down history and the trends shown in the analytics card.
//!
//! Sundown cannot see you sleep. It records the longest overnight stretch
//! with no keyboard or mouse input (the "screen-off window", which includes
//! the computer sleeping), how warm the screen was in the evening while you
//! used it, and when warmth first kicked in. Nothing leaves the device.

use crate::time::{TimeZoneProvider, WallTime};
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};

/// An idle stretch at least this long counts as a sleep window.
pub const SLEEP_GAP_HOURS: i64 = 3;
/// A sleep gap's midpoint must fall between these local hours.
pub const OVERNIGHT_FROM_HOUR: u32 = 21;
pub const OVERNIGHT_UNTIL_HOUR: u32 = 10;
/// Evening samples are taken at most this often.
pub const SAMPLE_SECONDS: i64 = 60;
/// Applied colour at or below this counts as "blue-light shielded".
pub const WARM_KELVIN: f64 = 4500.0;
/// Nights kept on disk.
pub const KEEP_NIGHTS: usize = 62;
/// A night of at least this many minutes is "good".
pub const GOOD_SLEEP_MINUTES: u32 = 7 * 60;
/// Minimum shield percentage for a wind-down streak night.
pub const STREAK_SHIELD_PERCENT: u8 = 80;

/// One night (local noon to noon), named by the evening's date.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightRecord {
    pub night: NaiveDate,
    pub screen_off: Option<DateTime<Utc>>,
    pub screen_on: Option<DateTime<Utc>>,
    pub warm_since: Option<DateTime<Utc>>,
    pub kelvin_sum: f64,
    pub samples: u32,
    pub shielded: u32,
}

impl NightRecord {
    fn new(night: NaiveDate) -> Self {
        NightRecord {
            night,
            screen_off: None,
            screen_on: None,
            warm_since: None,
            kelvin_sum: 0.0,
            samples: 0,
            shielded: 0,
        }
    }

    pub fn sleep_minutes(&self) -> Option<u32> {
        match (self.screen_off, self.screen_on) {
            (Some(off), Some(on)) => Some((on - off).num_minutes().max(0) as u32),
            _ => None,
        }
    }

    pub fn avg_kelvin(&self) -> Option<u32> {
        (self.samples > 0).then(|| (self.kelvin_sum / f64::from(self.samples)).round() as u32)
    }

    pub fn shield_percent(&self) -> Option<u8> {
        (self.samples > 0)
            .then(|| ((f64::from(self.shielded) / f64::from(self.samples)) * 100.0).round() as u8)
    }
}

/// The night a local time belongs to: before noon belongs to the previous
/// evening.
pub fn night_of(local: NaiveDateTime) -> NaiveDate {
    if local.hour() < 12 {
        local.date() - Duration::days(1)
    } else {
        local.date()
    }
}

/// Recorded nights plus the running state needed to detect sleep.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct History {
    pub nights: Vec<NightRecord>,
    pub last_active: Option<DateTime<Utc>>,
    pub last_sample: Option<DateTime<Utc>>,
}

impl History {
    fn night_mut(&mut self, night: NaiveDate) -> &mut NightRecord {
        let pos = match self.nights.binary_search_by_key(&night, |n| n.night) {
            Ok(i) => i,
            Err(i) => {
                self.nights.insert(i, NightRecord::new(night));
                if self.nights.len() > KEEP_NIGHTS {
                    self.nights.remove(0);
                    i.saturating_sub(1)
                } else {
                    i
                }
            }
        };
        &mut self.nights[pos]
    }

    pub fn night(&self, night: NaiveDate) -> Option<&NightRecord> {
        self.nights
            .binary_search_by_key(&night, |n| n.night)
            .ok()
            .map(|i| &self.nights[i])
    }

    /// Records one observation. `active` means the user touched the
    /// keyboard or mouse recently; `evening` means the sun is down.
    /// Returns true when something worth saving changed.
    pub fn record(
        &mut self,
        now: DateTime<Utc>,
        zone: &dyn TimeZoneProvider,
        kelvin: f64,
        active: bool,
        evening: bool,
    ) -> bool {
        let mut changed = false;
        if active {
            if let Some(last) = self.last_active {
                let mid_local = zone.to_local(last + (now - last) / 2);
                // Only overnight absences count; a day out is not sleep.
                let overnight = mid_local.hour() >= OVERNIGHT_FROM_HOUR
                    || mid_local.hour() < OVERNIGHT_UNTIL_HOUR;
                if now - last >= Duration::hours(SLEEP_GAP_HOURS) && overnight {
                    let rec = self.night_mut(night_of(mid_local));
                    let longer = rec
                        .sleep_minutes()
                        .is_none_or(|m| (now - last).num_minutes() > i64::from(m));
                    if longer {
                        rec.screen_off = Some(last);
                        rec.screen_on = Some(now);
                        changed = true;
                    }
                }
            }
            self.last_active = Some(now);
        }
        let due = self
            .last_sample
            .is_none_or(|t| (now - t).num_seconds().abs() >= SAMPLE_SECONDS);
        if active && evening && due {
            self.last_sample = Some(now);
            let rec = self.night_mut(night_of(zone.to_local(now)));
            rec.samples += 1;
            rec.kelvin_sum += kelvin;
            if kelvin <= WARM_KELVIN {
                rec.shielded += 1;
                rec.warm_since.get_or_insert(now);
            }
            changed = true;
        }
        changed
    }
}

/// How a night went, for bar colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NightQuality {
    Good,
    Short,
    NoData,
}

/// One bar in the chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightSummary {
    pub night: NaiveDate,
    pub sleep_minutes: Option<u32>,
    pub avg_kelvin: Option<u32>,
    pub shield_percent: Option<u8>,
    pub quality: NightQuality,
}

/// The analytics card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trends {
    pub days: u32,
    /// Oldest first; one entry per night, including nights without data.
    pub nights: Vec<NightSummary>,
    pub avg_sleep_minutes: Option<u32>,
    /// Change versus the period before.
    pub sleep_delta_minutes: Option<i32>,
    pub shield_percent: Option<u8>,
    /// Typical local time warmth started.
    pub warm_by: Option<WallTime>,
    pub streak_nights: u32,
}

fn summarize(history: &History, night: NaiveDate) -> NightSummary {
    match history.night(night) {
        Some(r) => {
            let sleep = r.sleep_minutes();
            NightSummary {
                night,
                sleep_minutes: sleep,
                avg_kelvin: r.avg_kelvin(),
                shield_percent: r.shield_percent(),
                quality: match sleep {
                    Some(m) if m >= GOOD_SLEEP_MINUTES => NightQuality::Good,
                    Some(_) => NightQuality::Short,
                    None => NightQuality::NoData,
                },
            }
        }
        None => NightSummary {
            night,
            sleep_minutes: None,
            avg_kelvin: None,
            shield_percent: None,
            quality: NightQuality::NoData,
        },
    }
}

fn mean(values: impl Iterator<Item = u32>) -> Option<u32> {
    let (sum, n) = values.fold((0u64, 0u64), |(s, n), v| (s + u64::from(v), n + 1));
    (n > 0).then(|| (sum as f64 / n as f64).round() as u32)
}

/// Trends for the `days` nights ending with `last_night`.
pub fn trends(
    history: &History,
    last_night: NaiveDate,
    days: u32,
    zone: &dyn TimeZoneProvider,
) -> Trends {
    let days = days.max(1);
    let span = |end: NaiveDate| -> Vec<NightSummary> {
        (0..days)
            .rev()
            .map(|i| summarize(history, end - Duration::days(i64::from(i))))
            .collect()
    };
    let nights = span(last_night);
    let prior = span(last_night - Duration::days(i64::from(days)));
    let avg = mean(nights.iter().filter_map(|n| n.sleep_minutes));
    let prior_avg = mean(prior.iter().filter_map(|n| n.sleep_minutes));
    let shield = mean(
        nights
            .iter()
            .filter_map(|n| n.shield_percent.map(u32::from)),
    )
    .map(|v| v as u8);

    let mut warm: Vec<u16> = nights
        .iter()
        .filter_map(|n| history.night(n.night)?.warm_since)
        .map(|t| {
            let l = zone.to_local(t);
            // Minutes after noon, so evenings sort naturally across midnight.
            ((l.hour() * 60 + l.minute() + 720) % 1440) as u16
        })
        .collect();
    warm.sort_unstable();
    let warm_by = warm
        .get(warm.len() / 2)
        .map(|m| WallTime::from_minutes(i32::from(*m) - 720));

    // Streak: consecutive recent nights with a sleep window and good shield.
    // The current night may still be in progress, so it may be skipped.
    let mut streak = 0;
    let mut night = last_night;
    let mut first = true;
    loop {
        let s = summarize(history, night);
        let ok = s.sleep_minutes.is_some()
            && s.shield_percent.is_some_and(|p| p >= STREAK_SHIELD_PERCENT);
        if ok {
            streak += 1;
        } else if !(first && s.sleep_minutes.is_none()) {
            break;
        }
        first = false;
        night -= Duration::days(1);
        if streak > KEEP_NIGHTS as u32 || last_night - night > Duration::days(KEEP_NIGHTS as i64) {
            break;
        }
    }

    Trends {
        days,
        nights,
        avg_sleep_minutes: avg,
        sleep_delta_minutes: avg.zip(prior_avg).map(|(a, b)| a as i32 - b as i32),
        shield_percent: shield,
        warm_by,
        streak_nights: streak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Zone;
    use chrono::{FixedOffset, TimeZone};

    fn zone() -> Zone<FixedOffset> {
        Zone(FixedOffset::east_opt(0).unwrap())
    }

    fn at(d: u32, h: u32, m: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, d, h, m, 0).unwrap()
    }

    fn date(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 1, d).unwrap()
    }

    /// Simulates a night: active evening at `kelvin` from 19:00 to `off`,
    /// then idle until `on` the next morning.
    fn simulate(h: &mut History, d: u32, off_h: u32, on_h: u32, kelvin: f64) {
        let z = zone();
        let mut t = at(d, 19, 0);
        while t <= at(d, off_h, 0) {
            h.record(t, &z, kelvin, true, true);
            t += Duration::minutes(5);
        }
        h.record(at(d + 1, on_h, 0), &z, 6500.0, true, false);
    }

    #[test]
    fn night_boundaries() {
        assert_eq!(night_of(at(2, 23, 0).naive_utc()), date(2));
        assert_eq!(night_of(at(3, 6, 0).naive_utc()), date(2));
        assert_eq!(night_of(at(3, 12, 0).naive_utc()), date(3));
    }

    #[test]
    fn records_sleep_window_and_evening_warmth() {
        let mut h = History::default();
        simulate(&mut h, 2, 23, 7, 3000.0);
        let r = h.night(date(2)).unwrap();
        assert_eq!(r.sleep_minutes(), Some(8 * 60));
        assert_eq!(r.avg_kelvin(), Some(3000));
        assert_eq!(r.shield_percent(), Some(100));
        assert_eq!(r.warm_since, Some(at(2, 19, 0)));
    }

    #[test]
    fn short_gaps_are_not_sleep_and_longest_gap_wins() {
        let mut h = History::default();
        let z = zone();
        assert!(h.record(at(2, 20, 0), &z, 3000.0, true, true));
        assert!(
            !h.record(at(2, 20, 0), &z, 3000.0, true, true),
            "sampled once a minute"
        );
        h.record(at(2, 22, 0), &z, 3000.0, true, false); // 2 h gap: no
        assert!(h.night(date(2)).unwrap().sleep_minutes().is_none());
        h.record(at(3, 2, 0), &z, 3000.0, true, false); // 4 h gap
        h.record(at(3, 9, 0), &z, 3000.0, true, false); // 7 h gap wins
        assert_eq!(h.night(date(2)).unwrap().sleep_minutes(), Some(7 * 60));
        h.record(at(3, 9, 30), &z, 3000.0, false, true); // idle: nothing
        assert_eq!(h.last_active, Some(at(3, 9, 0)));
    }

    #[test]
    fn a_day_away_is_not_sleep() {
        let mut h = History::default();
        let z = zone();
        h.record(at(2, 8, 0), &z, 6500.0, true, false);
        h.record(at(2, 19, 0), &z, 6500.0, true, false);
        assert!(h.night(date(2)).is_none_or(|n| n.sleep_minutes().is_none()));
    }

    #[test]
    fn keeps_a_bounded_number_of_nights() {
        let mut h = History::default();
        let z = zone();
        let start = at(1, 20, 0);
        for i in 0..(KEEP_NIGHTS as i64 + 10) {
            h.record(start + Duration::days(i), &z, 3000.0, true, true);
        }
        assert_eq!(h.nights.len(), KEEP_NIGHTS);
        assert!(h.nights.windows(2).all(|w| w[0].night < w[1].night));
    }

    #[test]
    fn trends_summarise_a_week() {
        let mut h = History::default();
        for d in 1..=7 {
            simulate(&mut h, d, 22, 6, 2300.0); // 8 h, warm
        }
        simulate(&mut h, 8, 23, 4, 6500.0); // 5 h, not shielded
        let t = trends(&h, date(8), 7, &zone());
        assert_eq!(t.nights.len(), 7);
        assert_eq!(t.nights[6].quality, NightQuality::Short);
        assert_eq!(t.nights[0].quality, NightQuality::Good);
        assert_eq!(t.nights[0].avg_kelvin, Some(2300));
        assert_eq!(t.avg_sleep_minutes, Some((6 * 480 + 300) / 7));
        assert_eq!(t.streak_nights, 0, "last night broke the streak");
        assert_eq!(t.warm_by, Some(WallTime::new(19, 0)));
        let t = trends(&h, date(7), 7, &zone());
        assert_eq!(t.streak_nights, 7);
        assert_eq!(t.shield_percent, Some(100));
        assert_eq!(t.sleep_delta_minutes, None, "no prior week");
        let t = trends(&h, date(8), 4, &zone());
        assert_eq!(
            t.sleep_delta_minutes,
            Some(t.avg_sleep_minutes.unwrap() as i32 - 480)
        );
    }

    #[test]
    fn in_progress_night_does_not_break_streak() {
        let mut h = History::default();
        for d in 1..=3 {
            simulate(&mut h, d, 22, 6, 2300.0);
        }
        h.record(at(4, 20, 0), &zone(), 2300.0, true, true);
        assert_eq!(trends(&h, date(4), 7, &zone()).streak_nights, 3);
    }

    #[test]
    fn empty_history() {
        let t = trends(&History::default(), date(8), 0, &zone());
        assert_eq!(t.days, 1);
        assert_eq!(t.nights[0].quality, NightQuality::NoData);
        assert_eq!(t.avg_sleep_minutes, None);
        assert_eq!(t.warm_by, None);
        assert_eq!(t.streak_nights, 0);
        let r = NightRecord::new(date(1));
        assert_eq!((r.avg_kelvin(), r.shield_percent()), (None, None));
    }

    #[test]
    fn warm_by_handles_after_midnight() {
        let mut h = History::default();
        let z = zone();
        h.record(at(3, 1, 0), &z, 3000.0, true, true);
        let t = trends(&h, date(2), 1, &z);
        assert_eq!(t.warm_by, Some(WallTime::new(1, 0)));
    }

    #[test]
    fn serde_round_trip() {
        let mut h = History::default();
        simulate(&mut h, 2, 23, 7, 3000.0);
        let json = serde_json::to_string(&h).unwrap();
        assert_eq!(serde_json::from_str::<History>(&json).unwrap(), h);
    }
}
