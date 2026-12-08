//! Everything the UI, tray and hotkeys can ask of Sundown, independent of
//! Tauri. The Tauri layer (`commands`, `runtime`) is a thin adapter over
//! this type, so the behaviour here is unit tested without a window.

use chrono::{DateTime, Duration, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sundown_core::disable::normalize_app_name;
use sundown_core::geo::{self, Coordinates, Place};
use sundown_core::history::{History, Trends};
use sundown_core::hotkeys::HotkeyAction;
use sundown_core::preset::Preset;
use sundown_core::routines::Routines;
use sundown_core::schedule::ForecastPoint;
use sundown_core::settings::{LoadOutcome, Settings, SettingsStore};
use sundown_core::solar::{self, Direction, SunEvent};
use sundown_core::status::{Status, Warning};
use sundown_core::time::{TimeZoneProvider, WallTime};
use sundown_core::{Engine, Kelvin};

/// Minutes between forecast samples sent to the chart.
pub const FORECAST_STEP_MINUTES: u32 = 10;
/// Maximum place suggestions returned by a search.
pub const SEARCH_LIMIT: usize = 6;
/// Executable name of Sundown itself, ignored as a "foreground app".
pub const SELF_APP: &str = "sundown";

/// Persists the sleep history between runs.
pub trait HistoryStore: Send {
    fn load(&self) -> History;
    fn save(&self, history: &History) -> Result<(), String>;
}

impl HistoryStore for sundown_core::settings::FileStore {
    fn load(&self) -> History {
        self.load_json().map(|(h, _)| h).unwrap_or_default()
    }

    fn save(&self, history: &History) -> Result<(), String> {
        self.save_json(history).map_err(|e| e.to_string())
    }
}

/// A preset tile for the UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetTile {
    pub id: Preset,
    pub label: String,
    pub summary: String,
    pub tagline: String,
}

/// A search result: a named place or parsed coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceResult {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub label: String,
}

impl PlaceResult {
    fn from_place(p: &Place) -> Self {
        PlaceResult {
            name: p.name.to_string(),
            latitude: p.latitude,
            longitude: p.longitude,
            label: p.coordinates().to_string(),
        }
    }

    fn from_coordinates(c: Coordinates) -> Self {
        let label = c.to_string();
        PlaceResult {
            name: label.clone(),
            latitude: c.latitude(),
            longitude: c.longitude(),
            label,
        }
    }
}

/// Today's local sunrise and sunset (either may be absent near the poles).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolarWindow {
    pub sunrise: Option<DateTime<Utc>>,
    pub sunset: Option<DateTime<Utc>>,
}

/// Everything the UI needs on start.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub status: Status,
    pub settings: Settings,
    pub forecast: Vec<ForecastPoint>,
    pub presets: Vec<PresetTile>,
}

pub struct Controller {
    engine: Engine,
    settings_store: Box<dyn SettingsStore>,
    history_store: Box<dyn HistoryStore>,
    zone: Box<dyn TimeZoneProvider>,
    zone_name: Option<String>,
    last_status: Option<Status>,
    last_other_app: Option<String>,
}

impl Controller {
    /// Loads settings and history and builds the engine with `make_engine`.
    ///
    /// The fallback location comes from the time zone until the user picks
    /// one, so the first run already follows roughly the right sun.
    pub fn start(
        settings_store: Box<dyn SettingsStore>,
        history_store: Box<dyn HistoryStore>,
        zone: Box<dyn TimeZoneProvider>,
        zone_name: Option<String>,
        make_engine: impl FnOnce(Settings, Coordinates) -> Engine,
    ) -> Self {
        let (settings, outcome) = settings_store
            .load()
            .unwrap_or_else(|_| (Settings::default(), LoadOutcome::FirstRun));
        let fallback = Self::estimate(zone_name.as_deref(), zone.as_ref());
        let mut engine = make_engine(settings, fallback);
        if matches!(outcome, LoadOutcome::Recovered { .. }) {
            engine.add_warning(Warning::SettingsRecovered);
        }
        engine.set_history(history_store.load());
        Controller {
            engine,
            settings_store,
            history_store,
            zone,
            zone_name,
            last_status: None,
            last_other_app: None,
        }
    }

    fn estimate(zone_name: Option<&str>, zone: &dyn TimeZoneProvider) -> Coordinates {
        zone_name
            .and_then(geo::estimate_from_timezone)
            .map(|p| p.coordinates())
            .unwrap_or_else(|| geo::estimate_from_offset(zone.offset_seconds(Utc::now())))
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Advances the engine; call about once a second.
    pub fn tick(&mut self) -> Status {
        let status = self.engine.tick();
        if let Some(app) = self.engine.foreground_app()
            && normalize_app_name(&app.name) != SELF_APP
        {
            self.last_other_app = Some(app.label.clone());
        }
        if self.engine.take_history_dirty() {
            // History is a nice-to-have; a failed save is retried next change.
            let _ = self.history_store.save(self.engine.history());
        }
        self.last_status = Some(status.clone());
        status
    }

    /// The latest status, ticking once if there is none yet.
    pub fn status(&mut self) -> Status {
        match &self.last_status {
            Some(s) => s.clone(),
            None => self.tick(),
        }
    }

    pub fn snapshot(&mut self) -> Snapshot {
        Snapshot {
            status: self.status(),
            settings: self.engine.settings().clone(),
            forecast: self.forecast(),
            presets: self.presets(),
        }
    }

    pub fn forecast(&self) -> Vec<ForecastPoint> {
        self.engine.forecast_today(FORECAST_STEP_MINUTES)
    }

    pub fn trends(&self, days: u32) -> Trends {
        self.engine.trends(days.clamp(1, 60))
    }

    pub fn presets(&self) -> Vec<PresetTile> {
        Preset::BUILT_IN
            .iter()
            .map(|&p| PresetTile {
                id: p,
                label: p.label().into(),
                summary: p.plan().expect("built-in").summary(p),
                tagline: p.tagline().into(),
            })
            .collect()
    }

    /// Applies a settings change, saves it and refreshes the status.
    fn change(&mut self, edit: impl FnOnce(&mut Settings)) -> Result<(), String> {
        self.engine.update_settings(edit);
        self.persist()
    }

    fn persist(&mut self) -> Result<(), String> {
        let saved = self.settings_store.save(self.engine.settings());
        self.tick();
        saved.map_err(|e| e.to_string())
    }

    pub fn set_preset(&mut self, preset: Preset) -> Result<(), String> {
        self.change(|s| s.preset = preset)
    }

    /// Sets the colour for what is showing now (the active routine or slot).
    pub fn set_kelvin(&mut self, kelvin: u32) -> Result<(), String> {
        self.engine.set_current_kelvin(Kelvin::new(kelvin));
        self.persist()
    }

    pub fn set_wake_time(&mut self, minutes: i32) -> Result<(), String> {
        self.change(|s| s.wake_time = WallTime::from_minutes(minutes))
    }

    pub fn save_settings(&mut self, settings: Settings) -> Result<Settings, String> {
        settings.hotkeys.active().map_err(|e| e.to_string())?;
        self.change(|s| *s = settings)?;
        Ok(self.engine.settings().clone())
    }

    pub fn update_routines(&mut self, routines: Routines) -> Result<(), String> {
        self.change(|s| s.routines = routines)
    }

    pub fn toggle_darkroom(&mut self) -> Result<(), String> {
        self.engine.toggle_darkroom();
        self.persist()
    }

    pub fn pause(&mut self, minutes: u32) {
        self.engine
            .pause_for(Duration::minutes(minutes.clamp(1, 24 * 60) as i64));
        self.tick();
    }

    pub fn pause_until_sunrise(&mut self) {
        self.engine.pause_until_sunrise();
        self.tick();
    }

    pub fn resume(&mut self) {
        self.engine.resume();
        self.tick();
    }

    /// Pauses for an hour, or resumes if already paused.
    pub fn toggle_pause(&mut self) {
        if self.engine.is_paused() {
            self.resume();
        } else {
            self.pause(60);
        }
    }

    pub fn toggle_movie_mode(&mut self) {
        self.engine.toggle_movie_mode();
        self.tick();
    }

    pub fn preview(&mut self, at: Option<DateTime<Utc>>) {
        self.engine.preview(at);
        self.tick();
    }

    /// Runs a hotkey action.
    pub fn hotkey(&mut self, action: HotkeyAction) -> Result<(), String> {
        match action {
            HotkeyAction::DisableForHour => {
                self.toggle_pause();
                return Ok(());
            }
            HotkeyAction::Dimmer => self.engine.nudge_brightness(-1),
            HotkeyAction::Brighter => self.engine.nudge_brightness(1),
            HotkeyAction::Warmer => self.engine.nudge_kelvin(-1),
            HotkeyAction::Cooler => self.engine.nudge_kelvin(1),
            HotkeyAction::ToggleDarkroom => self.engine.toggle_darkroom(),
        }
        self.persist()
    }

    /// Places by name, or the typed coordinates.
    pub fn search_places(&self, query: &str) -> Vec<PlaceResult> {
        if let Some(c) = geo::parse_coordinates(query) {
            return vec![PlaceResult::from_coordinates(c)];
        }
        geo::search(query, SEARCH_LIMIT)
            .iter()
            .map(PlaceResult::from_place)
            .collect()
    }

    /// A best guess from the system time zone (no network, no permissions).
    pub fn auto_detect(&self) -> Option<PlaceResult> {
        if let Some(p) = self
            .zone_name
            .as_deref()
            .and_then(geo::estimate_from_timezone)
        {
            return Some(PlaceResult::from_place(&p));
        }
        let c = geo::estimate_from_offset(self.zone.offset_seconds(self.engine.now()));
        Some(match geo::nearest(c) {
            Some(p) => PlaceResult::from_place(&p),
            None => PlaceResult::from_coordinates(c),
        })
    }

    /// Sunrise and sunset during today's local calendar day.
    pub fn solar_window(&self, latitude: f64, longitude: f64) -> Result<SolarWindow, String> {
        let at = Coordinates::new(latitude, longitude).map_err(|e| e.to_string())?;
        let local = self.zone.to_local(self.engine.now());
        let midnight = self.zone.to_utc(local.date().and_time(NaiveTime::MIN));
        let find =
            |event| solar::find_event(midnight, at, event, Direction::Forward, Duration::hours(24));
        Ok(SolarWindow {
            sunrise: find(SunEvent::Sunrise),
            sunset: find(SunEvent::Sunset),
        })
    }

    /// The most recent app focused other than Sundown (for "Add Blender").
    pub fn foreground_app(&self) -> Option<String> {
        self.last_other_app.clone()
    }

    pub fn reset_limits(&mut self) {
        self.engine.reset_limits();
        self.tick();
    }

    /// Restores the displays; call before exit.
    pub fn shutdown(&mut self) {
        let _ = self.history_store.save(self.engine.history());
        let _ = self.engine.shutdown();
    }
}
