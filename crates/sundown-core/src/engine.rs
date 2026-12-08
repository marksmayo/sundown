//! Orchestrates schedule, transitions, disables and displays.

use crate::circadian;
use crate::color::{whitepoint, Kelvin, NEUTRAL_KELVIN};
use crate::disable::{DisableReason, DisableState, MOVIE_MODE_KELVIN};
use crate::display::{Applier, ApplyReport, GammaBackend};
use crate::geo::Coordinates;
use crate::preset::{PlanSlot, Preset};
use crate::ramp::{ColorEffect, Look, MIN_BRIGHTNESS};
use crate::schedule::{self, ForecastPoint, Period, ScheduleConfig, Target};
use crate::settings::Settings;
use crate::solar::{find_event, Direction, SunEvent, SunTimes};
use crate::status::{headline, warnings_from_report, HeadlineInput, Status, Warning};
use crate::system::{ForegroundApps, ThemeSwitcher};
use crate::time::{Clock, TimeZoneProvider};
use crate::transition::{Smoother, TransitionSpeed};
use chrono::{DateTime, Duration, Utc};

/// How often displays are re-enumerated (hot-plug, resolution changes).
pub const DISPLAY_REFRESH_SECONDS: i64 = 10;
/// How often applied ramps are verified.
pub const WATCHDOG_SECONDS: i64 = 5;
/// Kelvin change per warmer/cooler hotkey press.
pub const NUDGE_KELVIN: i32 = 100;
/// Brightness change per dim/brighten hotkey press.
pub const NUDGE_BRIGHTNESS: f64 = 0.1;
const SUN_CACHE_MINUTES: i64 = 10;

/// The platform services the engine needs (dependency inversion).
pub struct Services {
    pub backend: Box<dyn GammaBackend>,
    pub clock: Box<dyn Clock>,
    pub zone: Box<dyn TimeZoneProvider>,
    pub foreground: Box<dyn ForegroundApps>,
    pub theme: Box<dyn ThemeSwitcher>,
}

/// The heart of Sundown. Call [`Engine::tick`] about once a second.
pub struct Engine {
    settings: Settings,
    applier: Applier,
    clock: Box<dyn Clock>,
    zone: Box<dyn TimeZoneProvider>,
    foreground: Box<dyn ForegroundApps>,
    theme: Box<dyn ThemeSwitcher>,
    smoother: Smoother,
    disable: DisableState,
    fallback_location: Coordinates,
    extra_warnings: Vec<Warning>,
    last_disabled: bool,
    last_dark: Option<bool>,
    last_refresh: Option<DateTime<Utc>>,
    last_watchdog: Option<DateTime<Utc>>,
    snap_next: bool,
    sun_cache: Option<(DateTime<Utc>, Coordinates, SunTimes)>,
    last_report: ApplyReport,
}

impl Engine {
    /// Creates an engine. `fallback_location` is used until the user sets one.
    pub fn new(settings: Settings, services: Services, fallback_location: Coordinates) -> Self {
        Engine {
            settings,
            applier: Applier::new(services.backend),
            clock: services.clock,
            zone: services.zone,
            foreground: services.foreground,
            theme: services.theme,
            smoother: Smoother::new(),
            disable: DisableState::new(),
            fallback_location,
            extra_warnings: Vec::new(),
            last_disabled: false,
            last_dark: None,
            last_refresh: None,
            last_watchdog: None,
            snap_next: false,
            sun_cache: None,
            last_report: ApplyReport::new(),
        }
    }

    /// Adds a warning shown until restart (e.g. settings recovered).
    pub fn add_warning(&mut self, w: Warning) {
        self.extra_warnings.push(w);
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes settings; colour changes are applied immediately (no fade).
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.settings.brightness = self.settings.brightness.clamp(MIN_BRIGHTNESS, 1.0);
        self.snap_next = true;
    }

    pub fn location(&self) -> Coordinates {
        self.settings.location.unwrap_or(self.fallback_location)
    }

    pub fn schedule_config(&self) -> ScheduleConfig {
        ScheduleConfig {
            location: self.location(),
            plan: self.settings.plan(),
            wake: self.settings.wake_time,
            bedtime_mode: self.settings.bedtime_mode,
            sleep_hours: self.settings.sleep_hours,
        }
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    fn target(&self, now: DateTime<Utc>) -> Target {
        schedule::target(now, &self.schedule_config(), self.zone.as_ref())
    }

    /// The plan colour the slider edits for a period.
    pub fn slot_for(period: Period) -> PlanSlot {
        match period {
            Period::Day | Period::Sunrise => PlanSlot::Day,
            Period::Sunset | Period::Night => PlanSlot::Sunset,
            Period::GoingToBed | Period::Bedtime => PlanSlot::Bedtime,
        }
    }

    /// Sets one plan colour, switching to the Custom preset.
    pub fn set_slot_kelvin(&mut self, slot: PlanSlot, kelvin: Kelvin) {
        let plan = self.settings.plan().with(slot, kelvin);
        self.update_settings(|s| {
            s.custom_plan = plan;
            s.preset = Preset::Custom;
        });
    }

    /// Warmer (negative) or cooler (positive) for the current period.
    pub fn nudge_kelvin(&mut self, steps: i32) {
        let now = self.now();
        let slot = Self::slot_for(self.target(now).period);
        let current = self.settings.plan().get(slot).get() as i32;
        let next = (current + steps * NUDGE_KELVIN).max(0) as u32;
        self.set_slot_kelvin(slot, Kelvin::new(next));
    }

    /// Dims (negative) or brightens (positive).
    pub fn nudge_brightness(&mut self, steps: i32) {
        let b = self.settings.brightness + f64::from(steps) * NUDGE_BRIGHTNESS;
        self.update_settings(|s| s.brightness = (b * 10.0).round() / 10.0);
    }

    pub fn toggle_darkroom(&mut self) {
        self.update_settings(|s| {
            s.effect = match s.effect {
                ColorEffect::Darkroom => ColorEffect::None,
                ColorEffect::None => ColorEffect::Darkroom,
            }
        });
    }

    /// Disables for `duration`.
    pub fn pause_for(&mut self, duration: Duration) {
        let now = self.now();
        self.disable.pause_for(now, duration);
    }

    /// Disables until the next sunrise (or 12 hours in polar night).
    pub fn pause_until_sunrise(&mut self) {
        let now = self.now();
        let sunrise = find_event(now, self.location(), SunEvent::Sunrise, Direction::Forward, Duration::hours(48))
            .unwrap_or(now + Duration::hours(12));
        self.disable.pause_until(sunrise);
    }

    pub fn resume(&mut self) {
        self.disable.resume();
    }

    /// Starts movie mode, or stops it if running.
    pub fn toggle_movie_mode(&mut self) {
        let now = self.now();
        let movie = self
            .disable
            .active(now, None, &[], false)
            .iter()
            .any(|r| matches!(r, DisableReason::MovieMode { .. }));
        if movie {
            self.disable.stop_movie();
        } else {
            self.disable.start_movie(now);
        }
    }

    /// Adds or removes an app from the disable list.
    pub fn toggle_app(&mut self, app: &str) {
        let name = crate::disable::normalize_app_name(app);
        self.update_settings(|s| {
            let before = s.disabled_apps.len();
            s.disabled_apps.retain(|a| crate::disable::normalize_app_name(a) != name);
            if s.disabled_apps.len() == before {
                s.disabled_apps.push(name);
            }
        });
    }

    /// The application in front right now.
    pub fn foreground_app(&mut self) -> Option<crate::disable::AppInfo> {
        self.foreground.foreground()
    }

    /// The 24-hour schedule for the chart.
    pub fn forecast(&self, hours: u32, step_minutes: u32) -> Vec<ForecastPoint> {
        let start = self.now();
        schedule::forecast(start, hours, step_minutes, &self.schedule_config(), self.zone.as_ref())
    }

    fn sun_times(&mut self, now: DateTime<Utc>) -> SunTimes {
        let loc = self.location();
        if let Some((at, cached_loc, times)) = self.sun_cache {
            let fresh = cached_loc == loc
                && now >= at
                && now - at < Duration::minutes(SUN_CACHE_MINUTES)
                && times.next_sunrise.is_none_or(|t| now < t)
                && times.next_sunset.is_none_or(|t| now < t);
            if fresh {
                return SunTimes {
                    elevation: crate::solar::elevation(now, loc),
                    ..times
                };
            }
        }
        let times = SunTimes::around(now, loc);
        self.sun_cache = Some((now, loc, times));
        times
    }

    /// Advances one step: computes the colour and writes it to the displays.
    pub fn tick(&mut self) -> Status {
        let now = self.now();
        let mut warnings = self.extra_warnings.clone();

        if self.last_refresh.is_none_or(|t| (now - t).num_seconds().abs() >= DISPLAY_REFRESH_SECONDS) {
            if let Err(e) = self.applier.refresh_displays() {
                warnings.push(Warning::DisplayFailed {
                    display: "all".into(),
                    error: e,
                });
            }
            self.last_refresh = Some(now);
        }

        let target = self.target(now);
        let reasons = self.active_reasons(now);
        let fully_disabled = reasons.iter().any(DisableReason::is_full_disable);
        let movie = reasons.iter().any(|r| !r.is_full_disable());

        let desired = if fully_disabled {
            f64::from(NEUTRAL_KELVIN)
        } else if movie {
            target.kelvin.max(MOVIE_MODE_KELVIN)
        } else {
            target.kelvin
        };
        let speed = if fully_disabled != self.last_disabled {
            TransitionSpeed::Fast.min_with(self.settings.transition_speed)
        } else {
            self.settings.transition_speed
        };
        self.last_disabled = fully_disabled;

        let kelvin = if std::mem::take(&mut self.snap_next) {
            self.smoother.snap(desired, now)
        } else {
            self.smoother.step(desired, now, speed)
        };

        let look = if fully_disabled {
            Look::new(kelvin, 1.0, ColorEffect::None)
        } else {
            Look::new(kelvin, self.settings.brightness, self.settings.effect)
        };

        let mut report = self.applier.apply(&look, now);
        if self.settings.watchdog
            && self.last_watchdog.is_none_or(|t| (now - t).num_seconds().abs() >= WATCHDOG_SECONDS)
        {
            report.extend(self.applier.check_drift(now));
            self.last_watchdog = Some(now);
        }
        if self.applier.display_ids().is_empty() {
            warnings.push(Warning::NoDisplays);
        }
        warnings.extend(warnings_from_report(&report));
        self.last_report = report;

        self.update_theme(&target);
        self.build_status(now, target, kelvin, look, reasons, warnings)
    }

    fn active_reasons(&mut self, now: DateTime<Utc>) -> Vec<DisableReason> {
        let wants_app = self.settings.disable_fullscreen || !self.settings.disabled_apps.is_empty();
        let fg = if wants_app { self.foreground.foreground() } else { None };
        self.disable.active(
            now,
            fg.as_ref(),
            &self.settings.disabled_apps,
            self.settings.disable_fullscreen,
        )
    }

    fn update_theme(&mut self, target: &Target) {
        if !self.settings.dark_mode_at_sunset {
            self.last_dark = None;
            return;
        }
        let dark = target.daylight < 0.5;
        if self.last_dark != Some(dark) && self.theme.set_dark(dark).is_ok() {
            self.last_dark = Some(dark);
        }
    }

    fn build_status(
        &mut self,
        now: DateTime<Utc>,
        target: Target,
        kelvin: f64,
        look: Look,
        disabled: Vec<DisableReason>,
        warnings: Vec<Warning>,
    ) -> Status {
        let cfg = self.schedule_config();
        let zone = self.zone.as_ref();
        let next_wake = cfg.wake.next_after(now, zone);
        let previous_wake = cfg.wake.previous_before(now, zone);
        let bedtime_start = schedule::bedtime_start(now, &cfg, zone);
        let sun = self.sun_times(now);
        let location = self.location();
        let mut warnings = warnings;
        if self.settings.location.is_none() {
            warnings.push(Warning::LocationEstimated);
        }
        let neutral = Kelvin::NEUTRAL;
        if cfg.plan.sunset == neutral && (cfg.plan.bedtime == neutral || !cfg.bedtime_mode) {
            warnings.push(Warning::NoChangeAtNight);
        }
        Status {
            now,
            kelvin: Kelvin::from_f64(kelvin).get(),
            target_kelvin: Kelvin::from_f64(target.kelvin).get(),
            period: target.period,
            slot: Self::slot_for(target.period),
            plan: cfg.plan,
            preset: self.settings.preset,
            brightness: look.brightness,
            effect: look.effect,
            headline: headline(&HeadlineInput {
                period: target.period,
                disabled: &disabled,
                now,
                next_wake,
                backwards_alarm: self.settings.backwards_alarm,
            }),
            sun,
            next_wake,
            previous_wake,
            bedtime_start,
            wake_time: cfg.wake,
            wake_time_label: cfg.wake.to_string(),
            circadian: circadian::response(kelvin, look.brightness, look.effect),
            disabled,
            warnings,
            location,
            location_label: location.to_string(),
            location_is_estimate: self.settings.location.is_none(),
            swatch: whitepoint(kelvin).to_hex(),
        }
    }

    /// The last per-display outcomes.
    pub fn last_report(&self) -> &ApplyReport {
        &self.last_report
    }

    /// Forgets learned colour-range limits (after expanding the range).
    pub fn reset_limits(&mut self) {
        self.applier.reset_limits();
        self.snap_next = true;
    }

    /// Restores every display. Call on exit.
    pub fn shutdown(&mut self) -> Vec<crate::display::BackendError> {
        self.applier.restore()
    }
}

impl TransitionSpeed {
    /// The faster of two speeds.
    pub fn min_with(self, other: TransitionSpeed) -> TransitionSpeed {
        if self.seconds() <= other.seconds() {
            self
        } else {
            other
        }
    }
}
