//! What colour the screen *should* be at a given moment.
//!
//! Day vs night follows the sun's elevation (fully day at +3°, fully night at
//! −6°, mired-interpolated between), so it works at any latitude and is
//! immune to time-zone mistakes. The bedtime window is anchored to the user's
//! wake time in local wall-clock time.

use crate::color::{NEUTRAL_KELVIN, lerp_mired};
use crate::geo::Coordinates;
use crate::preset::ColorPlan;
use crate::routines::{self, Routines, SunDays};
use crate::solar;
use crate::time::{TimeZoneProvider, WallTime};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

/// Sun elevation at or above which it is fully day.
pub const DAY_ELEVATION: f64 = 3.0;
/// Sun elevation at or below which it is fully night.
pub const NIGHT_ELEVATION: f64 = -6.0;
/// Bedtime begins this long before the wake time.
pub const DEFAULT_SLEEP_HOURS: f64 = 9.0;
/// How long the blend into bedtime colours takes.
pub const BEDTIME_RAMP_MINUTES: i64 = 30;

/// The part of the day, as shown to the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Period {
    Day,
    Sunrise,
    Sunset,
    Night,
    GoingToBed,
    Bedtime,
}

impl Period {
    /// Badge text, e.g. "Daylight".
    pub fn label(self) -> &'static str {
        match self {
            Period::Day => "Daylight",
            Period::Sunrise => "Sunrise",
            Period::Sunset => "Sunset",
            Period::Night => "Evening",
            Period::GoingToBed => "Wind-down",
            Period::Bedtime => "Bedtime",
        }
    }
}

/// Inputs that do not change from tick to tick.
#[derive(Clone, Copy, Debug)]
pub struct ScheduleConfig {
    pub location: Coordinates,
    pub plan: ColorPlan,
    pub wake: WallTime,
    pub bedtime_mode: bool,
    pub sleep_hours: f64,
}

/// The scheduled colour at an instant.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub kelvin: f64,
    pub period: Period,
    /// 1.0 in full daylight, 0.0 at night.
    pub daylight: f64,
    /// 0.0 outside the bedtime window, 1.0 inside it.
    pub bedtime: f64,
    pub elevation: f64,
    /// Index of the routine overriding the preset, if any.
    pub routine: Option<usize>,
}

/// Fraction of daylight for a solar elevation.
pub fn daylight_factor(elevation: f64) -> f64 {
    ((elevation - NIGHT_ELEVATION) / (DAY_ELEVATION - NIGHT_ELEVATION)).clamp(0.0, 1.0)
}

/// When the bedtime window that ends at the next wake begins.
pub fn bedtime_start(
    now: DateTime<Utc>,
    config: &ScheduleConfig,
    zone: &dyn TimeZoneProvider,
) -> DateTime<Utc> {
    let wake = config.wake.next_after(now, zone);
    wake - sleep_duration(config.sleep_hours)
}

fn sleep_duration(hours: f64) -> Duration {
    let hours = if hours.is_finite() {
        hours.clamp(1.0, 16.0)
    } else {
        DEFAULT_SLEEP_HOURS
    };
    Duration::seconds((hours * 3600.0) as i64)
}

fn bedtime_factor(now: DateTime<Utc>, config: &ScheduleConfig, zone: &dyn TimeZoneProvider) -> f64 {
    if !config.bedtime_mode {
        return 0.0;
    }
    let start = bedtime_start(now, config, zone);
    let ramp = Duration::minutes(BEDTIME_RAMP_MINUTES);
    let ramp_from = start - ramp;
    if now < ramp_from {
        0.0
    } else if now >= start {
        1.0
    } else {
        (now - ramp_from).num_seconds() as f64 / ramp.num_seconds() as f64
    }
}

/// The scheduled colour temperature at `now`.
pub fn target(now: DateTime<Utc>, config: &ScheduleConfig, zone: &dyn TimeZoneProvider) -> Target {
    let elevation = solar::elevation(now, config.location);
    let daylight = daylight_factor(elevation);
    let bedtime = bedtime_factor(now, config, zone);
    let plan = &config.plan;
    let night = lerp_mired(plan.sunset.as_f64(), plan.bedtime.as_f64(), bedtime);
    let kelvin = lerp_mired(night, plan.day.as_f64(), daylight * (1.0 - bedtime));

    let period = if bedtime >= 1.0 {
        Period::Bedtime
    } else if bedtime > 0.0 {
        Period::GoingToBed
    } else if daylight >= 1.0 {
        Period::Day
    } else if daylight <= 0.0 {
        Period::Night
    } else {
        let later = solar::elevation(now + Duration::minutes(1), config.location);
        if later > elevation {
            Period::Sunrise
        } else {
            Period::Sunset
        }
    };
    Target {
        kelvin,
        period,
        daylight,
        bedtime,
        elevation,
        routine: None,
    }
}

/// The preset schedule plus user routines.
pub struct Planner<'a> {
    pub config: ScheduleConfig,
    pub zone: &'a dyn TimeZoneProvider,
    pub routines: &'a Routines,
    pub sun: &'a SunDays,
}

impl Planner<'_> {
    /// The colour at `now`, with any active routine applied.
    pub fn target(&self, now: DateTime<Utc>) -> Target {
        let mut t = target(now, &self.config, self.zone);
        if let Some(hit) = routines::active(now, t.kelvin, self.routines, self.sun, self.zone) {
            t.kelvin = hit.kelvin;
            t.routine = Some(hit.index);
        }
        t
    }

    /// Samples [`Planner::target`] from `start` for `hours` every `step_minutes`.
    pub fn forecast(
        &self,
        start: DateTime<Utc>,
        hours: u32,
        step_minutes: u32,
    ) -> Vec<ForecastPoint> {
        let step = i64::from(step_minutes.max(1));
        let count = i64::from(hours) * 60 / step;
        (0..=count)
            .map(|i| {
                let at = start + Duration::minutes(i * step);
                let t = self.target(at);
                ForecastPoint {
                    at,
                    kelvin: t.kelvin,
                    elevation: t.elevation,
                    period: t.period,
                }
            })
            .collect()
    }
}

/// One sample of the 24-hour forecast drawn in the UI.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForecastPoint {
    pub at: DateTime<Utc>,
    pub kelvin: f64,
    pub elevation: f64,
    pub period: Period,
}

/// Samples the schedule from `start` for `hours` every `step_minutes`.
pub fn forecast(
    start: DateTime<Utc>,
    hours: u32,
    step_minutes: u32,
    config: &ScheduleConfig,
    zone: &dyn TimeZoneProvider,
) -> Vec<ForecastPoint> {
    let step = i64::from(step_minutes.max(1));
    let count = i64::from(hours) * 60 / step;
    (0..=count)
        .map(|i| {
            let at = start + Duration::minutes(i * step);
            let t = target(at, config, zone);
            ForecastPoint {
                at,
                kelvin: t.kelvin,
                elevation: t.elevation,
                period: t.period,
            }
        })
        .collect()
}

/// Whether the plan changes the screen at all at night.
pub fn plan_changes_anything(plan: &ColorPlan) -> bool {
    let n = NEUTRAL_KELVIN;
    plan.sunset.get() != n || plan.bedtime.get() != n || plan.day.get() != n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Zone;
    use chrono::{FixedOffset, TimeZone};

    fn la_zone() -> Zone<FixedOffset> {
        Zone(FixedOffset::west_opt(7 * 3600).unwrap()) // PDT
    }

    fn config() -> ScheduleConfig {
        ScheduleConfig {
            location: Coordinates::new(34.0, -118.5).unwrap(),
            plan: ColorPlan::new(6500, 3400, 2300),
            wake: WallTime::new(7, 0),
            bedtime_mode: true,
            sleep_hours: DEFAULT_SLEEP_HOURS,
        }
    }

    fn local(h: u32, m: u32) -> DateTime<Utc> {
        // 2026-06-21 local PDT → UTC
        Utc.with_ymd_and_hms(2026, 6, 21, 0, 0, 0).unwrap()
            + Duration::hours(i64::from(h) + 7)
            + Duration::minutes(i64::from(m))
    }

    #[test]
    fn midday_is_day_colour() {
        let t = target(local(13, 0), &config(), &la_zone());
        assert_eq!(t.period, Period::Day);
        assert!((t.kelvin - 6500.0).abs() < 1e-6);
        assert_eq!(t.daylight, 1.0);
        assert_eq!(t.bedtime, 0.0);
    }

    #[test]
    fn evening_after_sunset_is_sunset_colour() {
        let t = target(local(21, 0), &config(), &la_zone());
        assert_eq!(t.period, Period::Night);
        assert!((t.kelvin - 3400.0).abs() < 1e-6, "{}", t.kelvin);
    }

    #[test]
    fn bedtime_window_is_bedtime_colour() {
        // wake 07:00 − 9 h = 22:00 bedtime.
        let t = target(local(23, 0), &config(), &la_zone());
        assert_eq!(t.period, Period::Bedtime);
        assert!((t.kelvin - 2300.0).abs() < 1e-6);
        let going = target(local(21, 45), &config(), &la_zone());
        assert_eq!(going.period, Period::GoingToBed);
        assert!(going.kelvin < 3400.0 && going.kelvin > 2300.0);
    }

    #[test]
    fn after_waking_before_sunrise_uses_sunset_colour() {
        let mut c = config();
        c.wake = WallTime::new(4, 0);
        let t = target(local(4, 30), &c, &la_zone());
        assert_eq!(t.period, Period::Night);
        assert!((t.kelvin - 3400.0).abs() < 1e-6);
    }

    #[test]
    fn twilight_is_between_and_directional() {
        // LA sunset ≈ 20:08 PDT; −6° about 30 min later.
        let set = target(local(20, 15), &config(), &la_zone());
        assert_eq!(set.period, Period::Sunset);
        assert!(set.kelvin < 6500.0 && set.kelvin > 3400.0);
        let mut early = config();
        early.wake = WallTime::new(5, 0);
        let rise = target(local(5, 40), &early, &la_zone());
        assert_eq!(rise.period, Period::Sunrise);
    }

    #[test]
    fn bedtime_mode_off_never_uses_bedtime() {
        let mut c = config();
        c.bedtime_mode = false;
        let t = target(local(23, 0), &c, &la_zone());
        assert_eq!(t.period, Period::Night);
        assert!((t.kelvin - 3400.0).abs() < 1e-6);
    }

    #[test]
    fn sleep_hours_are_sanitised() {
        assert_eq!(sleep_duration(f64::NAN), Duration::hours(9));
        assert_eq!(sleep_duration(100.0), Duration::hours(16));
        assert_eq!(sleep_duration(0.0), Duration::hours(1));
    }

    #[test]
    fn forecast_samples_inclusive_range() {
        let f = forecast(local(12, 0), 24, 15, &config(), &la_zone());
        assert_eq!(f.len(), 24 * 4 + 1);
        assert!(f.iter().any(|p| p.period == Period::Bedtime));
        assert!(f.iter().any(|p| p.period == Period::Day));
        assert_eq!(
            forecast(local(12, 0), 1, 0, &config(), &la_zone()).len(),
            61
        );
    }

    #[test]
    fn planner_applies_routines() {
        let routines = Routines::default();
        let sun = SunDays::new(config().location);
        let zone = la_zone();
        let p = Planner {
            config: config(),
            zone: &zone,
            routines: &routines,
            sun: &sun,
        };
        let t = p.target(local(23, 0));
        assert_eq!(t.routine, Some(2));
        assert!((t.kelvin - 1900.0).abs() < 1e-6);
        assert_eq!(p.target(local(13, 0)).routine, None);
        let f = p.forecast(local(12, 0), 24, 60);
        assert_eq!(f.len(), 25);
        assert!(f.iter().any(|x| (x.kelvin - 1900.0).abs() < 1e-6));
    }

    #[test]
    fn period_labels() {
        let all = [
            Period::Day,
            Period::Sunrise,
            Period::Sunset,
            Period::Night,
            Period::GoingToBed,
            Period::Bedtime,
        ];
        let labels: Vec<_> = all.iter().map(|p| p.label()).collect();
        assert_eq!(
            labels,
            [
                "Daylight",
                "Sunrise",
                "Sunset",
                "Evening",
                "Wind-down",
                "Bedtime"
            ]
        );
    }

    #[test]
    fn daylight_factor_bounds() {
        assert_eq!(daylight_factor(10.0), 1.0);
        assert_eq!(daylight_factor(-10.0), 0.0);
        assert!((daylight_factor(-1.5) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn neutral_plan_changes_nothing() {
        assert!(!plan_changes_anything(&ColorPlan::new(6500, 6500, 6500)));
        assert!(plan_changes_anything(&ColorPlan::new(6500, 3400, 6500)));
    }
}
