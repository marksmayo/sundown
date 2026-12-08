//! Orchestrates schedule, routines, transitions, disables and displays.

use crate::circadian;
use crate::color::{Kelvin, NEUTRAL_KELVIN, describe, whitepoint};
use crate::disable::{AppInfo, DisableReason, DisableState, MOVIE_MODE_KELVIN, normalize_app_name};
use crate::display::{Applier, ApplyReport, BackendError, GammaBackend};
use crate::geo::{self, Coordinates};
use crate::history::{self, History, Trends};
use crate::preset::{PlanSlot, Preset};
use crate::ramp::{ColorEffect, Look, MIN_BRIGHTNESS};
use crate::routines::SunDays;
use crate::schedule::{ForecastPoint, Period, Planner, ScheduleConfig, Target};
use crate::settings::Settings;
use crate::solar::{Direction, SunEvent, SunTimes, find_event};
use crate::status::{HeadlineInput, Status, Warning, headline, warnings_from_report};
use crate::system::{ActivityMonitor, CursorWarmth, ForegroundApps, ThemeSwitcher};
use crate::time::{Clock, TimeZoneProvider};
use crate::transition::{Smoother, TransitionSpeed};
use chrono::{DateTime, Duration, NaiveTime, Utc};

/// How often displays are re-enumerated (hot-plug, resolution changes).
pub const DISPLAY_REFRESH_SECONDS: i64 = 10;
/// How often applied ramps are verified.
pub const WATCHDOG_SECONDS: i64 = 5;
/// Kelvin change per warmer/cooler hotkey press.
pub const NUDGE_KELVIN: i32 = 100;
/// Brightness change per dim/brighten hotkey press.
pub const NUDGE_BRIGHTNESS: f64 = 0.1;
/// A chart preview reverts after this long without a refresh.
pub const PREVIEW_SECONDS: i64 = 15;
/// No input for this long means the user is away.
pub const IDLE_SECONDS: u64 = 120;
const SUN_CACHE_MINUTES: i64 = 10;

/// The platform services the engine needs (dependency inversion).
pub struct Services {
    pub backend: Box<dyn GammaBackend>,
    pub clock: Box<dyn Clock>,
    pub zone: Box<dyn TimeZoneProvider>,
    pub foreground: Box<dyn ForegroundApps>,
    pub theme: Box<dyn ThemeSwitcher>,
    pub activity: Box<dyn ActivityMonitor>,
    pub cursor: Box<dyn CursorWarmth>,
}

/// The heart of Sundown. Call [`Engine::tick`] about once a second.
pub struct Engine {
    settings: Settings,
    applier: Applier,
    clock: Box<dyn Clock>,
    zone: Box<dyn TimeZoneProvider>,
    foreground: Box<dyn ForegroundApps>,
    theme: Box<dyn ThemeSwitcher>,
    activity: Box<dyn ActivityMonitor>,
    cursor: Box<dyn CursorWarmth>,
    smoother: Smoother,
    disable: DisableState,
    fallback_location: Coordinates,
    extra_warnings: Vec<Warning>,
    last_disabled: bool,
    last_dark: Option<bool>,
    last_cursor: Option<bool>,
    last_refresh: Option<DateTime<Utc>>,
    last_watchdog: Option<DateTime<Utc>>,
    snap_next: bool,
    sun_cache: Option<(DateTime<Utc>, Coordinates, SunTimes)>,
    sun_days: SunDays,
    last_report: ApplyReport,
    history: History,
    history_dirty: bool,
    preview: Option<(DateTime<Utc>, DateTime<Utc>)>,
}

impl Engine {
    /// Creates an engine. `fallback_location` is used until the user sets one.
    pub fn new(settings: Settings, services: Services, fallback_location: Coordinates) -> Self {
        let location = settings.location.unwrap_or(fallback_location);
        Engine {
            settings,
            applier: Applier::new(services.backend),
            clock: services.clock,
            zone: services.zone,
            foreground: services.foreground,
            theme: services.theme,
            activity: services.activity,
            cursor: services.cursor,
            smoother: Smoother::new(),
            disable: DisableState::new(),
            fallback_location,
            extra_warnings: Vec::new(),
            last_disabled: false,
            last_dark: None,
            last_cursor: None,
            last_refresh: None,
            last_watchdog: None,
            snap_next: false,
            sun_cache: None,
            sun_days: SunDays::new(location),
            last_report: ApplyReport::new(),
            history: History::default(),
            history_dirty: false,
            preview: None,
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
        let location = self.location();
        if self.sun_days.location() != location {
            self.sun_days = SunDays::new(location);
        }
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

    fn planner(&self) -> Planner<'_> {
        Planner {
            config: self.schedule_config(),
            zone: self.zone.as_ref(),
            routines: &self.settings.routines,
            sun: &self.sun_days,
        }
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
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

    /// Sets the colour for right now: the active routine's target if one is
    /// running, otherwise the current period's plan colour.
    pub fn set_current_kelvin(&mut self, kelvin: Kelvin) {
        let target = self.planner().target(self.now());
        match target.routine {
            Some(i) => self.update_settings(|s| s.routines.items[i].to = kelvin),
            None => self.set_slot_kelvin(Self::slot_for(target.period), kelvin),
        }
    }

    /// Warmer (negative) or cooler (positive) for right now.
    pub fn nudge_kelvin(&mut self, steps: i32) {
        let target = self.planner().target(self.now());
        let current = match target.routine {
            Some(i) => self.settings.routines.items[i].to.get(),
            None => self
                .settings
                .plan()
                .get(Self::slot_for(target.period))
                .get(),
        } as i32;
        let next = (current + steps * NUDGE_KELVIN).max(0) as u32;
        self.set_current_kelvin(Kelvin::new(next));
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
        let sunrise = find_event(
            now,
            self.location(),
            SunEvent::Sunrise,
            Direction::Forward,
            Duration::hours(48),
        )
        .unwrap_or(now + Duration::hours(12));
        self.disable.pause_until(sunrise);
    }

    pub fn resume(&mut self) {
        self.disable.resume();
    }

    pub fn is_paused(&self) -> bool {
        self.disable.is_paused()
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

    /// Adds or removes an app from the exclusion list.
    pub fn toggle_app(&mut self, app: &str) {
        let name = normalize_app_name(app);
        if name.is_empty() {
            return;
        }
        let label = app.trim().to_string();
        self.update_settings(|s| {
            let before = s.disabled_apps.len();
            s.disabled_apps.retain(|a| normalize_app_name(a) != name);
            if s.disabled_apps.len() == before {
                s.disabled_apps.push(label);
            }
        });
    }

    /// The application in front right now.
    pub fn foreground_app(&mut self) -> Option<AppInfo> {
        self.foreground.foreground()
    }

    /// Shows the colour of another moment (from the chart) for a few
    /// seconds; `None` ends the preview.
    pub fn preview(&mut self, at: Option<DateTime<Utc>>) {
        let now = self.now();
        self.preview = at.map(|t| (t, now));
        self.snap_next = at.is_some();
    }

    /// The schedule from `start` for `hours`, every `step_minutes`.
    pub fn forecast_from(
        &self,
        start: DateTime<Utc>,
        hours: u32,
        step_minutes: u32,
    ) -> Vec<ForecastPoint> {
        self.planner().forecast(start, hours, step_minutes)
    }

    /// The schedule for the next `hours`.
    pub fn forecast(&self, hours: u32, step_minutes: u32) -> Vec<ForecastPoint> {
        self.forecast_from(self.now(), hours, step_minutes)
    }

    /// Today's schedule from local midnight to midnight.
    pub fn forecast_today(&self, step_minutes: u32) -> Vec<ForecastPoint> {
        let local = self.zone.to_local(self.now());
        let midnight = self.zone.to_utc(local.date().and_time(NaiveTime::MIN));
        self.forecast_from(midnight, 24, step_minutes)
    }

    /// Sleep and wind-down trends for the last `days` nights.
    pub fn trends(&self, days: u32) -> Trends {
        let night = history::night_of(self.zone.to_local(self.now()));
        history::trends(&self.history, night, days, self.zone.as_ref())
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn set_history(&mut self, history: History) {
        self.history = history;
    }

    /// True once after the history changed (time to save it).
    pub fn take_history_dirty(&mut self) -> bool {
        std::mem::take(&mut self.history_dirty)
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

        if self
            .last_refresh
            .is_none_or(|t| (now - t).num_seconds().abs() >= DISPLAY_REFRESH_SECONDS)
        {
            if let Err(e) = self.applier.refresh_displays() {
                warnings.push(Warning::DisplayFailed {
                    display: "all".into(),
                    error: e,
                });
            }
            self.last_refresh = Some(now);
        }

        let target = self.planner().target(now);
        let reasons = self.active_reasons(now);
        let fully_disabled = reasons.iter().any(DisableReason::is_full_disable);
        let movie = reasons.iter().any(|r| !r.is_full_disable());

        if self
            .preview
            .is_some_and(|(_, set)| (now - set).num_seconds().abs() >= PREVIEW_SECONDS)
        {
            self.preview = None;
        }
        let previewing = self.preview.map(|(at, _)| at);

        let desired = if let Some(at) = previewing {
            self.planner().target(at).kelvin
        } else if fully_disabled {
            f64::from(NEUTRAL_KELVIN)
        } else if movie {
            target.kelvin.max(MOVIE_MODE_KELVIN)
        } else {
            target.kelvin
        };
        let speed = if fully_disabled != self.last_disabled {
            TransitionSpeed::FAST.min_with(self.settings.transition_speed)
        } else {
            self.settings.transition_speed
        };
        self.last_disabled = fully_disabled;

        let kelvin = if std::mem::take(&mut self.snap_next) || previewing.is_some() {
            self.smoother.snap(desired, now)
        } else {
            self.smoother.step(desired, now, speed)
        };

        let look = if fully_disabled && previewing.is_none() {
            Look::new(kelvin, 1.0, ColorEffect::None)
        } else {
            Look::new(kelvin, self.settings.brightness, self.settings.effect)
        };

        let mut report = self.applier.apply(&look, now);
        if self.settings.watchdog
            && self
                .last_watchdog
                .is_none_or(|t| (now - t).num_seconds().abs() >= WATCHDOG_SECONDS)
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
        self.update_cursor();
        self.record_history(now, kelvin, &target);
        self.build_status(now, target, kelvin, look, reasons, warnings, previewing)
    }

    fn active_reasons(&mut self, now: DateTime<Utc>) -> Vec<DisableReason> {
        let wants_app = self.settings.disable_fullscreen || !self.settings.disabled_apps.is_empty();
        let fg = if wants_app {
            self.foreground.foreground()
        } else {
            None
        };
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

    fn update_cursor(&mut self) {
        let want = self.settings.match_cursor_warmth;
        // Only touch the system setting once we have turned it on ourselves.
        if self.last_cursor.is_none() && !want {
            return;
        }
        if self.last_cursor != Some(want) && self.cursor.set_software_cursor(want).is_ok() {
            self.last_cursor = Some(want);
        }
    }

    fn record_history(&mut self, now: DateTime<Utc>, kelvin: f64, target: &Target) {
        if !self.settings.sleep_insights {
            return;
        }
        let active = self
            .activity
            .idle_seconds()
            .is_none_or(|idle| idle < IDLE_SECONDS);
        let evening = target.daylight < 1.0 || target.bedtime > 0.0;
        if self
            .history
            .record(now, self.zone.as_ref(), kelvin, active, evening)
        {
            self.history_dirty = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_status(
        &mut self,
        now: DateTime<Utc>,
        target: Target,
        kelvin: f64,
        look: Look,
        disabled: Vec<DisableReason>,
        warnings: Vec<Warning>,
        preview: Option<DateTime<Utc>>,
    ) -> Status {
        let cfg = self.schedule_config();
        let zone = self.zone.as_ref();
        let next_wake = cfg.wake.next_after(now, zone);
        let previous_wake = cfg.wake.previous_before(now, zone);
        let bedtime_start = crate::schedule::bedtime_start(now, &cfg, zone);
        let (today_sunrise, today_sunset) = self.sun_days.get(zone.to_local(now).date(), zone);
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
        let applied = Kelvin::from_f64(kelvin).get();
        let paused = disabled.iter().any(DisableReason::is_full_disable);
        let speed = self.settings.transition_speed;
        Status {
            now,
            kelvin: applied,
            target_kelvin: Kelvin::from_f64(target.kelvin).get(),
            period: target.period,
            period_label: if paused {
                "Paused".into()
            } else {
                target.period.label().into()
            },
            kelvin_name: describe(applied).into(),
            routine: target
                .routine
                .map(|i| self.settings.routines.items[i].name.clone()),
            preview,
            transition_label: speed.label(),
            transition_style: speed.style().into(),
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
            location_name: self
                .settings
                .location_name
                .clone()
                .or_else(|| geo::nearest(location).map(|p| p.name.to_string())),
            location_is_estimate: self.settings.location.is_none(),
            today_sunrise,
            today_sunset,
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

    /// Restores every display and the cursor. Call on exit.
    pub fn shutdown(&mut self) -> Vec<BackendError> {
        if self.last_cursor == Some(true) {
            let _ = self.cursor.set_software_cursor(false);
            self.last_cursor = Some(false);
        }
        self.applier.restore()
    }
}
