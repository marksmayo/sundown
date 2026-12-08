//! What the UI and tray show: a snapshot of the engine plus friendly text.

use crate::circadian::CircadianResponse;
use crate::disable::DisableReason;
use crate::display::{ApplyReport, BackendError, DisplayOutcome};
use crate::geo::Coordinates;
use crate::preset::{ColorPlan, PlanSlot, Preset};
use crate::ramp::ColorEffect;
use crate::schedule::Period;
use crate::solar::SunTimes;
use crate::time::{WallTime, humanize};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Something the user may need to act on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Warning {
    /// The OS limits how warm colours can go (Windows gamma range).
    RangeLimited {
        display: String,
        strength: f64,
    },
    /// Another program keeps changing colours.
    Conflict {
        display: String,
    },
    DisplayFailed {
        display: String,
        error: BackendError,
    },
    NoDisplays,
    SettingsRecovered,
    /// The night colour is daylight, so nothing will change.
    NoChangeAtNight,
    LocationEstimated,
}

impl Warning {
    pub fn message(&self) -> String {
        match self {
            Warning::RangeLimited { .. } => {
                "Your system limits how warm colours can go. Expand the colour range to go warmer.".into()
            }
            Warning::Conflict { .. } => {
                "Another app keeps changing your screen colours (for example Night Light). Turn it off to avoid flicker.".into()
            }
            Warning::DisplayFailed { display, error } => format!("{display}: {error}"),
            Warning::NoDisplays => "No adjustable displays were found.".into(),
            Warning::SettingsRecovered => {
                "Your settings file was damaged, so defaults are in use. A backup was kept.".into()
            }
            Warning::NoChangeAtNight => {
                "Your evening colours are set to daylight, so the screen won't change.".into()
            }
            Warning::LocationEstimated => {
                "Location is estimated from your time zone. Set it for accurate sunset times.".into()
            }
        }
    }
}

/// Converts per-display outcomes into warnings.
pub fn warnings_from_report(report: &ApplyReport) -> Vec<Warning> {
    report
        .iter()
        .filter_map(|(id, outcome)| match outcome {
            DisplayOutcome::RangeLimited { strength } => Some(Warning::RangeLimited {
                display: id.clone(),
                strength: *strength,
            }),
            DisplayOutcome::Conflict => Some(Warning::Conflict {
                display: id.clone(),
            }),
            DisplayOutcome::Failed { error } => Some(Warning::DisplayFailed {
                display: id.clone(),
                error: error.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// A full snapshot for the UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub now: DateTime<Utc>,
    /// Colour temperature currently applied.
    pub kelvin: u32,
    /// Where the schedule is heading.
    pub target_kelvin: u32,
    pub period: Period,
    /// Badge text such as "Daylight" or "Paused".
    pub period_label: String,
    /// Friendly name of the applied colour, e.g. "Crisp Daylight".
    pub kelvin_name: String,
    /// Name of the routine overriding the preset right now.
    pub routine: Option<String>,
    /// The hour being previewed from the chart, if any.
    pub preview: Option<DateTime<Utc>>,
    pub transition_label: String,
    pub transition_style: String,
    /// Which plan colour the main slider edits right now.
    pub slot: PlanSlot,
    pub plan: ColorPlan,
    pub preset: Preset,
    pub brightness: f64,
    pub effect: ColorEffect,
    pub headline: String,
    pub sun: SunTimes,
    pub next_wake: DateTime<Utc>,
    pub previous_wake: DateTime<Utc>,
    pub bedtime_start: DateTime<Utc>,
    pub wake_time: WallTime,
    pub wake_time_label: String,
    pub circadian: CircadianResponse,
    pub disabled: Vec<DisableReason>,
    pub warnings: Vec<Warning>,
    pub location: Coordinates,
    pub location_label: String,
    pub location_name: Option<String>,
    pub location_is_estimate: bool,
    pub today_sunrise: Option<DateTime<Utc>>,
    pub today_sunset: Option<DateTime<Utc>>,
    /// Hex colour of the current whitepoint, for UI accents.
    pub swatch: String,
}

impl Status {
    /// One-line summary for the tray tooltip.
    pub fn tooltip(&self) -> String {
        let mut s = format!("Sundown · {}K", self.kelvin);
        if let Some(reason) = self.disabled.first() {
            s.push_str(" · ");
            s.push_str(&reason.describe());
        } else if self.period == Period::Bedtime {
            s.push_str(&format!(
                " · Wake in {}",
                humanize(self.next_wake - self.now)
            ));
        } else if let Some(sunset) = self.sun.next_sunset.filter(|_| self.sun.is_up()) {
            s.push_str(&format!(" · Sunset in {}", humanize(sunset - self.now)));
        }
        s
    }
}

/// Inputs to the headline sentence.
pub struct HeadlineInput<'a> {
    pub period: Period,
    pub disabled: &'a [DisableReason],
    pub now: DateTime<Utc>,
    pub next_wake: DateTime<Utc>,
    pub backwards_alarm: bool,
}

/// The sentence at the top of the window.
pub fn headline(input: &HeadlineInput<'_>) -> String {
    if let Some(reason) = input.disabled.first() {
        return format!("{}.", reason.describe());
    }
    match input.period {
        Period::Day => "The sun is up. Daylight now helps you sleep well tonight.".into(),
        Period::Sunrise => "The sun is rising. Colours are cooling to daylight.".into(),
        Period::Sunset => "The sun is setting. Colours are warming up.".into(),
        Period::Night => "The sun has set. Warmer light helps your body wind down.".into(),
        Period::GoingToBed => "Bedtime is near. Colours are getting warmer.".into(),
        Period::Bedtime => {
            if input.backwards_alarm {
                format!(
                    "It's bedtime. You wake in {}.",
                    humanize(input.next_wake - input.now)
                )
            } else {
                "It's bedtime.".into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 22, 0, 0).unwrap()
    }

    fn input(period: Period, disabled: &[DisableReason], alarm: bool) -> String {
        headline(&HeadlineInput {
            period,
            disabled,
            now: now(),
            next_wake: now() + Duration::hours(8),
            backwards_alarm: alarm,
        })
    }

    #[test]
    fn headlines_for_every_period() {
        for p in [
            Period::Day,
            Period::Sunrise,
            Period::Sunset,
            Period::Night,
            Period::GoingToBed,
        ] {
            assert!(input(p, &[], true).ends_with('.'));
        }
        assert_eq!(
            input(Period::Bedtime, &[], true),
            "It's bedtime. You wake in 8 hours."
        );
        assert_eq!(input(Period::Bedtime, &[], false), "It's bedtime.");
        let d = [DisableReason::App { app: "gimp".into() }];
        assert_eq!(input(Period::Day, &d, true), "Disabled for gimp.");
    }

    #[test]
    fn warning_messages() {
        let all = [
            Warning::RangeLimited {
                display: "a".into(),
                strength: 0.5,
            },
            Warning::Conflict {
                display: "a".into(),
            },
            Warning::DisplayFailed {
                display: "a".into(),
                error: BackendError::Rejected,
            },
            Warning::NoDisplays,
            Warning::SettingsRecovered,
            Warning::NoChangeAtNight,
            Warning::LocationEstimated,
        ];
        for w in all {
            assert!(!w.message().is_empty());
        }
    }

    #[test]
    fn report_to_warnings() {
        let mut r = ApplyReport::new();
        r.insert("a".into(), DisplayOutcome::Applied);
        r.insert("b".into(), DisplayOutcome::RangeLimited { strength: 0.4 });
        r.insert("c".into(), DisplayOutcome::Conflict);
        r.insert(
            "d".into(),
            DisplayOutcome::Failed {
                error: BackendError::Rejected,
            },
        );
        r.insert("e".into(), DisplayOutcome::Unchanged);
        assert_eq!(warnings_from_report(&r).len(), 3);
    }
}
