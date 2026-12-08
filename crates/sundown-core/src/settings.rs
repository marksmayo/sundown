//! User settings and their persistence.

use crate::geo::Coordinates;
use crate::hotkeys::HotkeySettings;
use crate::preset::{ColorPlan, Preset};
use crate::ramp::ColorEffect;
use crate::routines::Routines;
use crate::schedule::DEFAULT_SLEEP_HOURS;
use crate::time::WallTime;
use crate::transition::TransitionSpeed;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Current settings file format.
pub const SETTINGS_VERSION: u32 = 1;

/// Everything the user can configure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    /// `None` until set; a time-zone estimate is used meanwhile.
    pub location: Option<Coordinates>,
    /// Display name for the location, e.g. "Los Angeles, CA".
    pub location_name: Option<String>,
    pub wake_time: WallTime,
    pub preset: Preset,
    /// Colours used when `preset` is `Custom`.
    pub custom_plan: ColorPlan,
    pub bedtime_mode: bool,
    pub sleep_hours: f64,
    pub transition_speed: TransitionSpeed,
    /// User dimming, 0.1–1.0.
    pub brightness: f64,
    pub effect: ColorEffect,
    pub disable_fullscreen: bool,
    pub disabled_apps: Vec<String>,
    pub hotkeys: HotkeySettings,
    pub start_minimized: bool,
    pub launch_at_login: bool,
    pub dark_mode_at_sunset: bool,
    pub backwards_alarm: bool,
    /// Re-apply colours when another program resets them.
    pub watchdog: bool,
    /// Use a software cursor so the pointer is tinted too.
    pub match_cursor_warmth: bool,
    /// Record the nightly screen-off window and evening warmth (on device).
    pub sleep_insights: bool,
    pub routines: Routines,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: SETTINGS_VERSION,
            location: None,
            location_name: None,
            wake_time: WallTime::default(),
            preset: Preset::Recommended,
            custom_plan: Preset::Recommended.plan().expect("built-in plan"),
            bedtime_mode: true,
            sleep_hours: DEFAULT_SLEEP_HOURS,
            transition_speed: TransitionSpeed::SMOOTH,
            brightness: 1.0,
            effect: ColorEffect::None,
            disable_fullscreen: false,
            disabled_apps: Vec::new(),
            hotkeys: HotkeySettings::default(),
            start_minimized: true,
            launch_at_login: true,
            dark_mode_at_sunset: false,
            backwards_alarm: true,
            watchdog: true,
            match_cursor_warmth: false,
            sleep_insights: true,
            routines: Routines::default(),
        }
    }
}

impl Settings {
    /// The colour plan in effect.
    pub fn plan(&self) -> ColorPlan {
        self.preset.plan().unwrap_or(self.custom_plan)
    }
}

/// Persistence errors.
#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("could not read or write settings: {0}")]
    Io(#[from] std::io::Error),
    #[error("settings file is not valid: {0}")]
    Parse(#[from] serde_json::Error),
}

/// What happened when loading.
#[derive(Clone, Debug, PartialEq)]
pub enum LoadOutcome {
    Loaded,
    /// No file yet; defaults returned.
    FirstRun,
    /// The file was unreadable; it was kept at `backup` and defaults returned.
    Recovered {
        backup: PathBuf,
    },
}

/// Loads and saves settings.
pub trait SettingsStore: Send {
    fn load(&self) -> Result<(Settings, LoadOutcome), SettingsError>;
    fn save(&self, settings: &Settings) -> Result<(), SettingsError>;
}

/// JSON file store.
#[derive(Clone, Debug)]
pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        FileStore { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn sibling(&self, extension: &str) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(extension);
        self.path.with_file_name(name)
    }
}

impl FileStore {
    /// Loads any JSON document, recovering from damage like settings do.
    pub fn load_json<T: serde::de::DeserializeOwned + Default>(
        &self,
    ) -> Result<(T, LoadOutcome), SettingsError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok((T::default(), LoadOutcome::FirstRun));
            }
            Err(e) => return Err(e.into()),
        };
        match serde_json::from_str(&text) {
            Ok(v) => Ok((v, LoadOutcome::Loaded)),
            Err(_) => {
                // Keep the damaged file for the user; never overwrite it.
                let backup = self.sibling("bak");
                fs::rename(&self.path, &backup)?;
                Ok((T::default(), LoadOutcome::Recovered { backup }))
            }
        }
    }

    /// Saves any JSON document atomically.
    pub fn save_json<T: Serialize>(&self, value: &T) -> Result<(), SettingsError> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Write to a temporary file and rename over the original, so a crash
        // or power loss mid-write never leaves a truncated file.
        let tmp = self.sibling("tmp");
        fs::write(&tmp, serde_json::to_string_pretty(value)?)?;
        if let Err(e) = fs::rename(&tmp, &self.path) {
            let _ = fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(())
    }
}

impl SettingsStore for FileStore {
    fn load(&self) -> Result<(Settings, LoadOutcome), SettingsError> {
        self.load_json()
    }

    fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        self.save_json(settings)
    }
}

/// In-memory store for tests.
#[derive(Debug, Default)]
pub struct MemoryStore {
    pub saved: std::sync::Mutex<Option<Settings>>,
}

impl SettingsStore for MemoryStore {
    fn load(&self) -> Result<(Settings, LoadOutcome), SettingsError> {
        Ok(match self.saved.lock().unwrap().clone() {
            Some(s) => (s, LoadOutcome::Loaded),
            None => (Settings::default(), LoadOutcome::FirstRun),
        })
    }

    fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        *self.saved.lock().unwrap() = Some(settings.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sensible() {
        let s = Settings::default();
        assert_eq!(s.plan(), Preset::Recommended.plan().unwrap());
        assert!(s.hotkeys.enabled);
        assert_eq!(s.brightness, 1.0);
    }

    #[test]
    fn custom_preset_uses_custom_plan() {
        let s = Settings {
            preset: Preset::Custom,
            custom_plan: ColorPlan::new(6000, 3000, 2000),
            ..Settings::default()
        };
        assert_eq!(s.plan(), ColorPlan::new(6000, 3000, 2000));
    }

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str(r#"{"wakeTime": 390}"#).unwrap();
        assert_eq!(s.wake_time, WallTime::new(6, 30));
        assert!(s.bedtime_mode);
    }

    #[test]
    fn file_store_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileStore::new(dir.path().join("nested").join("settings.json"));
        let (s, outcome) = store.load().unwrap();
        assert_eq!(outcome, LoadOutcome::FirstRun);
        let changed = Settings {
            wake_time: WallTime::new(5, 45),
            ..s
        };
        store.save(&changed).unwrap();
        let (loaded, outcome) = store.load().unwrap();
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert_eq!(loaded, changed);
        assert!(store.path().ends_with("settings.json"));
    }

    #[test]
    fn memory_store_round_trip() {
        let store = MemoryStore::default();
        assert_eq!(store.load().unwrap().1, LoadOutcome::FirstRun);
        store.save(&Settings::default()).unwrap();
        assert_eq!(store.load().unwrap().1, LoadOutcome::Loaded);
    }

    #[test]
    fn errors_display() {
        let e = SettingsError::from(std::io::Error::other("boom"));
        assert!(e.to_string().contains("boom"));
        let p = SettingsError::from(serde_json::from_str::<Settings>("{").unwrap_err());
        assert!(p.to_string().contains("not valid"));
    }
}
