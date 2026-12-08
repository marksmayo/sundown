//! User routines: timed colour changes anchored to the clock or the sun,
//! layered on top of the preset schedule.

use crate::color::{Kelvin, lerp_mired};
use crate::geo::Coordinates;
use crate::solar::{Direction, SunEvent, find_event};
use crate::time::{TimeZoneProvider, WallTime};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;

/// When a routine starts or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Anchor {
    Clock {
        time: WallTime,
    },
    #[serde(rename_all = "camelCase")]
    Sunrise {
        offset_minutes: i32,
    },
    #[serde(rename_all = "camelCase")]
    Sunset {
        offset_minutes: i32,
    },
}

impl Anchor {
    pub fn clock(hour: u32, minute: u32) -> Self {
        Anchor::Clock {
            time: WallTime::new(hour, minute),
        }
    }

    /// Text such as `9:30 PM`, `Sunset` or `Sunrise + 30m`.
    pub fn label(&self) -> String {
        let with_offset = |name: &str, m: i32| match m {
            0 => name.to_string(),
            m if m > 0 => format!("{name} + {m}m"),
            m => format!("{name} − {}m", -m),
        };
        match self {
            Anchor::Clock { time } => time.to_string(),
            Anchor::Sunrise { offset_minutes } => with_offset("Sunrise", *offset_minutes),
            Anchor::Sunset { offset_minutes } => with_offset("Sunset", *offset_minutes),
        }
    }
}

/// Icon shown next to a routine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RoutineIcon {
    #[default]
    Sun,
    Sunset,
    Candle,
    Moon,
}

/// A timed colour change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Routine {
    pub id: String,
    pub name: String,
    pub icon: RoutineIcon,
    pub start: Anchor,
    pub end: Anchor,
    /// Starting colour; `None` fades from whatever the schedule shows.
    pub from: Option<Kelvin>,
    pub to: Kelvin,
    pub fade_minutes: u32,
    pub enabled: bool,
}

impl Routine {
    /// `6:30 AM – 8:00 AM · 45m fade`
    pub fn window_label(&self) -> String {
        format!(
            "{} – {} · {}m fade",
            self.start.label(),
            self.end.label(),
            self.fade_minutes
        )
    }

    /// `3400K → 6500K` or `1900K`
    pub fn kelvin_label(&self) -> String {
        match self.from {
            Some(from) => format!("{from} → {}", self.to),
            None => self.to.to_string(),
        }
    }
}

/// The routine list and the days it runs on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Routines {
    /// Monday first.
    pub days: [bool; 7],
    pub items: Vec<Routine>,
}

impl Default for Routines {
    fn default() -> Self {
        Routines {
            days: [true; 7],
            items: vec![
                Routine {
                    id: "morning".into(),
                    name: "Morning Daylight Ramp".into(),
                    icon: RoutineIcon::Sun,
                    start: Anchor::clock(6, 30),
                    end: Anchor::clock(8, 0),
                    from: Some(Kelvin::new(3400)),
                    to: Kelvin::new(6500),
                    fade_minutes: 45,
                    enabled: true,
                },
                Routine {
                    id: "golden-hour".into(),
                    name: "Golden Hour Wind-Down".into(),
                    icon: RoutineIcon::Sunset,
                    start: Anchor::Sunset { offset_minutes: 0 },
                    end: Anchor::clock(21, 30),
                    from: Some(Kelvin::new(6500)),
                    to: Kelvin::new(3400),
                    fade_minutes: 60,
                    enabled: true,
                },
                Routine {
                    id: "deep-night".into(),
                    name: "Deep Night Candlelight".into(),
                    icon: RoutineIcon::Candle,
                    start: Anchor::clock(21, 30),
                    end: Anchor::clock(6, 30),
                    from: None,
                    to: Kelvin::new(1900),
                    fade_minutes: 30,
                    enabled: true,
                },
            ],
        }
    }
}

impl Routines {
    /// No routines at all.
    pub fn none() -> Self {
        Routines {
            days: [true; 7],
            items: Vec::new(),
        }
    }

    /// Adds a routine with a fresh id and returns that id.
    pub fn add(&mut self, mut routine: Routine) -> String {
        let mut n = self.items.len() + 1;
        while self.items.iter().any(|r| r.id == format!("routine-{n}")) {
            n += 1;
        }
        routine.id = format!("routine-{n}");
        self.items.push(routine);
        self.items.last().map(|r| r.id.clone()).unwrap_or_default()
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|r| r.id != id);
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        if let Some(r) = self.items.iter_mut().find(|r| r.id == id) {
            r.enabled = enabled;
        }
    }
}

/// Sunrise and sunset instants for one local day.
pub type DayEvents = (Option<DateTime<Utc>>, Option<DateTime<Utc>>);

/// Memoised sunrise/sunset per local date (anchors need them often).
pub struct SunDays {
    location: Coordinates,
    cache: RefCell<HashMap<NaiveDate, DayEvents>>,
}

impl SunDays {
    pub fn new(location: Coordinates) -> Self {
        SunDays {
            location,
            cache: RefCell::new(HashMap::new()),
        }
    }

    pub fn location(&self) -> Coordinates {
        self.location
    }

    /// Sunrise and sunset on local `date`.
    pub fn get(&self, date: NaiveDate, zone: &dyn TimeZoneProvider) -> DayEvents {
        if let Some(v) = self.cache.borrow().get(&date) {
            return *v;
        }
        let midnight = zone.to_utc(date.and_time(NaiveTime::MIN));
        let day = Duration::hours(24);
        let v = (
            find_event(
                midnight,
                self.location,
                SunEvent::Sunrise,
                Direction::Forward,
                day,
            ),
            find_event(
                midnight,
                self.location,
                SunEvent::Sunset,
                Direction::Forward,
                day,
            ),
        );
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 32 {
            cache.clear();
        }
        cache.insert(date, v);
        v
    }

    fn resolve(
        &self,
        anchor: Anchor,
        date: NaiveDate,
        zone: &dyn TimeZoneProvider,
    ) -> Option<DateTime<Utc>> {
        match anchor {
            Anchor::Clock { time } => {
                let t = NaiveTime::from_hms_opt(time.hour(), time.minute(), 0)?;
                Some(zone.to_utc(date.and_time(t)))
            }
            Anchor::Sunrise { offset_minutes } => self
                .get(date, zone)
                .0
                .map(|t| t + Duration::minutes(i64::from(offset_minutes))),
            Anchor::Sunset { offset_minutes } => self
                .get(date, zone)
                .1
                .map(|t| t + Duration::minutes(i64::from(offset_minutes))),
        }
    }
}

/// A routine in effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoutineHit {
    pub index: usize,
    pub kelvin: f64,
    pub started: DateTime<Utc>,
}

/// The routine active at `now`, if any. `baseline` is the scheduled colour,
/// used by routines without a starting colour. The latest-starting routine
/// wins when several overlap.
pub fn active(
    now: DateTime<Utc>,
    baseline: f64,
    routines: &Routines,
    sun: &SunDays,
    zone: &dyn TimeZoneProvider,
) -> Option<RoutineHit> {
    let today = zone.to_local(now).date();
    let mut best: Option<RoutineHit> = None;
    for (index, r) in routines.items.iter().enumerate().filter(|(_, r)| r.enabled) {
        for back in 0..=1 {
            let date = today - Duration::days(back);
            if !routines.days[date.weekday().num_days_from_monday() as usize] {
                continue;
            }
            let Some(start) = sun.resolve(r.start, date, zone) else {
                continue;
            };
            let Some(mut end) = sun.resolve(r.end, date, zone) else {
                continue;
            };
            if end <= start {
                let next = date + Duration::days(1);
                match sun.resolve(r.end, next, zone) {
                    Some(e) => end = e,
                    None => continue,
                }
            }
            if now < start || now >= end {
                continue;
            }
            let fade = Duration::minutes(i64::from(r.fade_minutes.max(1)));
            let progress = (now - start).num_seconds() as f64 / fade.num_seconds() as f64;
            let from = r.from.map_or(baseline, Kelvin::as_f64);
            let kelvin = lerp_mired(from, r.to.as_f64(), progress);
            if best.is_none_or(|b| start > b.started) {
                best = Some(RoutineHit {
                    index,
                    kelvin,
                    started: start,
                });
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Zone;
    use chrono::{FixedOffset, TimeZone};

    fn zone() -> Zone<FixedOffset> {
        Zone(FixedOffset::west_opt(8 * 3600).unwrap())
    }

    fn la() -> Coordinates {
        Coordinates::new(34.0, -118.5).unwrap()
    }

    /// Friday 2026-01-02 local (UTC−8).
    fn local(h: u32, m: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 2, 8, 0, 0).unwrap()
            + Duration::hours(i64::from(h))
            + Duration::minutes(i64::from(m))
    }

    fn hit(now: DateTime<Utc>, r: &Routines) -> Option<RoutineHit> {
        active(now, 5000.0, r, &SunDays::new(la()), &zone())
    }

    #[test]
    fn labels() {
        let r = Routines::default();
        assert_eq!(r.items[0].window_label(), "6:30 AM – 8:00 AM · 45m fade");
        assert_eq!(r.items[1].window_label(), "Sunset – 9:30 PM · 60m fade");
        assert_eq!(r.items[2].window_label(), "9:30 PM – 6:30 AM · 30m fade");
        assert_eq!(r.items[0].kelvin_label(), "3400K → 6500K");
        assert_eq!(r.items[2].kelvin_label(), "1900K");
        assert_eq!(
            Anchor::Sunrise { offset_minutes: 30 }.label(),
            "Sunrise + 30m"
        );
        assert_eq!(
            Anchor::Sunset {
                offset_minutes: -15
            }
            .label(),
            "Sunset − 15m"
        );
    }

    #[test]
    fn morning_ramp_fades_up() {
        let r = Routines::default();
        let start = hit(local(6, 30), &r).unwrap();
        assert_eq!(start.index, 0);
        assert!((start.kelvin - 3400.0).abs() < 1e-6);
        let mid = hit(local(6, 52), &r).unwrap().kelvin;
        assert!(mid > 3400.0 && mid < 6500.0);
        assert!((hit(local(7, 30), &r).unwrap().kelvin - 6500.0).abs() < 1e-6);
        assert!(hit(local(8, 0), &r).is_none());
    }

    #[test]
    fn sunset_anchor_and_overnight_routine() {
        let r = Routines::default();
        // LA sunset in early January ≈ 4:55 PM.
        assert!(hit(local(16, 0), &r).is_none());
        let golden = hit(local(17, 30), &r).unwrap();
        assert_eq!(golden.index, 1);
        assert!(golden.kelvin < 6500.0 && golden.kelvin > 3400.0);
        let night = hit(local(23, 0), &r).unwrap();
        assert_eq!(night.index, 2);
        assert!((night.kelvin - 1900.0).abs() < 1e-6);
        // Starts from the baseline, then fades over 30 minutes.
        assert!((hit(local(21, 30), &r).unwrap().kelvin - 5000.0).abs() < 1e-6);
        // Still active after midnight (started the previous day).
        assert_eq!(hit(local(3, 0), &r).unwrap().index, 2);
    }

    #[test]
    fn days_and_enabled_flags_filter() {
        let mut r = Routines::default();
        r.days[4] = false; // Friday
        assert!(hit(local(7, 0), &r).is_none());
        // The overnight routine that started Thursday still runs Friday 3 AM.
        assert_eq!(hit(local(3, 0), &r).unwrap().index, 2);
        r.days[4] = true;
        r.set_enabled("morning", false);
        assert!(hit(local(7, 0), &r).is_none());
        r.set_enabled("nope", true);
    }

    #[test]
    fn add_and_remove() {
        let mut r = Routines::none();
        let template = Routines::default().items[0].clone();
        let a = r.add(template.clone());
        let b = r.add(template);
        assert_ne!(a, b);
        r.remove(&a);
        assert_eq!(r.items.len(), 1);
        r.items[0].id = "routine-1".into();
        assert_eq!(r.add(Routines::default().items[1].clone()), "routine-2");
    }

    #[test]
    fn polar_night_sun_anchor_is_skipped() {
        let mut r = Routines::none();
        let mut golden = Routines::default().items[1].clone();
        golden.end = Anchor::Sunrise { offset_minutes: 0 };
        r.items.push(golden);
        let svalbard = SunDays::new(Coordinates::new(78.2, 15.6).unwrap());
        let now = Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap();
        assert!(active(now, 5000.0, &r, &svalbard, &Zone(Utc)).is_none());
        assert_eq!(svalbard.location().latitude(), 78.2);
        // Clock start with a sun end that never comes.
        r.items[0].start = Anchor::clock(0, 0);
        assert!(active(now, 5000.0, &r, &svalbard, &Zone(Utc)).is_none());
    }

    #[test]
    fn sun_cache_is_bounded() {
        let s = SunDays::new(la());
        let z = zone();
        let d = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        for i in 0..40 {
            s.get(d + Duration::days(i), &z);
        }
        assert!(s.cache.borrow().len() <= 33);
        assert_eq!(s.get(d, &z), s.get(d, &z));
    }

    #[test]
    fn serde_shape() {
        let json = serde_json::to_string(&Anchor::Sunset { offset_minutes: 5 }).unwrap();
        assert_eq!(json, r#"{"kind":"sunset","offsetMinutes":5}"#);
        let r: Routines = serde_json::from_str("{}").unwrap();
        assert_eq!(r, Routines::default());
    }
}
