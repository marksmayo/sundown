//! Behaviour of the app controller behind every command, tray item and
//! hotkey, with fake platform services.

use chrono::{DateTime, Duration, FixedOffset, TimeZone, Utc};
use std::sync::{Arc, Mutex};
use sundown_app::controller::{Controller, HistoryStore, SELF_APP};
use sundown_core::disable::AppInfo;
use sundown_core::display::mock::{FakeDisplay, MockBackend};
use sundown_core::engine::{Engine, Services};
use sundown_core::geo::Coordinates;
use sundown_core::history::History;
use sundown_core::hotkeys::HotkeyAction;
use sundown_core::preset::Preset;
use sundown_core::ramp::ColorEffect;
use sundown_core::routines::Routines;
use sundown_core::settings::{
    FileStore, LoadOutcome, MemoryStore, Settings, SettingsError, SettingsStore,
};
use sundown_core::status::Warning;
use sundown_core::system::{ManualForeground, NoActivity, NoCursor, NoTheme};
use sundown_core::time::{ManualClock, WallTime, Zone};

/// 10:30 AM in Los Angeles (UTC−8) on 8 Dec 2026.
fn morning() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 8, 18, 30, 0).unwrap()
}

fn la_zone() -> Zone<FixedOffset> {
    Zone(FixedOffset::west_opt(8 * 3600).unwrap())
}

#[derive(Clone, Default)]
struct MemoryHistory(Arc<Mutex<Option<History>>>, Arc<Mutex<usize>>);

impl HistoryStore for MemoryHistory {
    fn load(&self) -> History {
        self.0.lock().unwrap().clone().unwrap_or_default()
    }
    fn save(&self, h: &History) -> Result<(), String> {
        *self.1.lock().unwrap() += 1;
        *self.0.lock().unwrap() = Some(h.clone());
        Ok(())
    }
}

/// A settings store whose saves fail, e.g. a read-only disk.
struct ReadOnly(Settings, LoadOutcome);

impl SettingsStore for ReadOnly {
    fn load(&self) -> Result<(Settings, LoadOutcome), SettingsError> {
        Ok((self.0.clone(), self.1.clone()))
    }
    fn save(&self, _: &Settings) -> Result<(), SettingsError> {
        Err(SettingsError::Io(std::io::Error::other("read-only")))
    }
}

struct Rig {
    c: Controller,
    clock: ManualClock,
    backend: MockBackend,
    fg: ManualForeground,
    store: Arc<MemoryStore>,
    history: MemoryHistory,
}

struct Shared(Arc<MemoryStore>);
impl SettingsStore for Shared {
    fn load(&self) -> Result<(Settings, LoadOutcome), SettingsError> {
        self.0.load()
    }
    fn save(&self, s: &Settings) -> Result<(), SettingsError> {
        self.0.save(s)
    }
}

fn la_settings() -> Settings {
    Settings {
        location: Some(Coordinates::new(34.0, -118.5).unwrap()),
        location_name: Some("Los Angeles, CA".into()),
        routines: Routines::none(),
        ..Settings::default()
    }
}

fn rig_with(
    store: Box<dyn SettingsStore>,
    zone_name: Option<&str>,
) -> (
    Controller,
    ManualClock,
    MockBackend,
    ManualForeground,
    MemoryHistory,
) {
    let clock = ManualClock::new(morning());
    let backend = MockBackend::with_displays(vec![FakeDisplay::new("main", 256)]);
    let fg = ManualForeground::default();
    let history = MemoryHistory::default();
    let (b, c2, f) = (backend.clone(), clock.clone(), fg.clone());
    let controller = Controller::start(
        store,
        Box::new(history.clone()),
        Box::new(la_zone()),
        zone_name.map(String::from),
        move |settings, fallback| {
            Engine::new(
                settings,
                Services {
                    backend: Box::new(b),
                    clock: Box::new(c2),
                    zone: Box::new(la_zone()),
                    foreground: Box::new(f),
                    theme: Box::new(NoTheme),
                    activity: Box::new(NoActivity),
                    cursor: Box::new(NoCursor),
                },
                fallback,
            )
        },
    );
    (controller, clock, backend, fg, history)
}

fn rig() -> Rig {
    let store = Arc::new(MemoryStore::default());
    store.save(&la_settings()).unwrap();
    let (c, clock, backend, fg, history) =
        rig_with(Box::new(Shared(store.clone())), Some("America/Los_Angeles"));
    Rig {
        c,
        clock,
        backend,
        fg,
        store,
        history,
    }
}

fn saved(r: &Rig) -> Settings {
    r.store.saved.lock().unwrap().clone().unwrap()
}

#[test]
fn snapshot_has_everything_the_ui_needs() {
    let mut r = rig();
    let snap = r.c.snapshot();
    assert_eq!(snap.status.kelvin, 6500);
    assert_eq!(
        snap.settings.location_name.as_deref(),
        Some("Los Angeles, CA")
    );
    assert_eq!(snap.forecast.len(), 24 * 6 + 1);
    let tiles: Vec<_> = snap
        .presets
        .iter()
        .map(|p| (p.label.as_str(), p.summary.as_str()))
        .collect();
    assert_eq!(
        tiles,
        [
            ("Recommended", "6500K → 3400K"),
            ("Studio Focus", "5500K"),
            ("Golden Sunset", "3400K"),
            ("Candlelight", "1900K"),
        ]
    );
    // The serialised shape matches the TypeScript types.
    let json = serde_json::to_value(&snap).unwrap();
    assert!(json["status"]["kelvinName"].is_string());
    assert_eq!(json["presets"][1]["id"], "studioFocus");
    assert!(json["settings"]["disabledApps"].is_array());
}

#[test]
fn status_ticks_once_then_reuses_the_latest() {
    let mut r = rig();
    let first = r.c.status();
    r.clock.advance(Duration::minutes(1));
    assert_eq!(r.c.status().now, first.now);
    assert_ne!(r.c.tick().now, first.now);
}

#[test]
fn changes_are_saved_and_applied() {
    let mut r = rig();
    r.c.set_preset(Preset::Candlelight).unwrap();
    assert_eq!(saved(&r).preset, Preset::Candlelight);
    r.c.set_wake_time(420).unwrap();
    assert_eq!(saved(&r).wake_time, WallTime::new(7, 0));
    r.c.set_kelvin(5000).unwrap();
    assert_eq!(saved(&r).preset, Preset::Custom);
    r.c.toggle_darkroom().unwrap();
    assert_eq!(saved(&r).effect, ColorEffect::Darkroom);
    r.c.update_routines(Routines::default()).unwrap();
    assert_eq!(saved(&r).routines, Routines::default());
}

#[test]
fn save_settings_rejects_clashing_hotkeys() {
    let mut r = rig();
    let mut s = la_settings();
    s.launch_at_login = false;
    assert!(!r.c.save_settings(s.clone()).unwrap().launch_at_login);
    let mut bad = s.clone();
    bad.hotkeys
        .bindings
        .insert(HotkeyAction::Dimmer, "Alt+End".into());
    assert!(r.c.save_settings(bad).unwrap_err().contains("Alt+End"));
}

#[test]
fn save_failures_are_reported_but_still_applied() {
    let (mut c, ..) = rig_with(Box::new(ReadOnly(la_settings(), LoadOutcome::Loaded)), None);
    assert!(
        c.set_preset(Preset::GoldenSunset)
            .unwrap_err()
            .contains("read-only")
    );
    assert_eq!(c.engine().settings().preset, Preset::GoldenSunset);
}

#[test]
fn recovered_settings_raise_a_warning() {
    let backup = std::path::PathBuf::from("settings.json.bak");
    let (mut c, ..) = rig_with(
        Box::new(ReadOnly(la_settings(), LoadOutcome::Recovered { backup })),
        None,
    );
    assert!(c.tick().warnings.contains(&Warning::SettingsRecovered));
}

#[test]
fn unreadable_settings_fall_back_to_defaults() {
    struct Broken;
    impl SettingsStore for Broken {
        fn load(&self) -> Result<(Settings, LoadOutcome), SettingsError> {
            Err(SettingsError::Io(std::io::Error::other("denied")))
        }
        fn save(&self, _: &Settings) -> Result<(), SettingsError> {
            Ok(())
        }
    }
    let (c, ..) = rig_with(Box::new(Broken), Some("Europe/London"));
    assert_eq!(c.engine().settings().preset, Preset::Recommended);
    // No location yet: the time zone's city is used.
    assert!((c.engine().location().latitude() - 51.5).abs() < 0.2);
}

#[test]
fn an_unknown_zone_estimates_from_the_offset() {
    let (c, ..) = rig_with(Box::new(MemoryStore::default()), Some("Nowhere/Special"));
    assert!((c.engine().location().longitude() - -120.0).abs() < 0.01);
}

#[test]
fn pause_resume_and_hotkeys() {
    let mut r = rig();
    r.c.pause(60);
    assert!(r.c.engine().is_paused());
    r.c.resume();
    assert!(!r.c.engine().is_paused());
    r.c.hotkey(HotkeyAction::DisableForHour).unwrap();
    assert!(r.c.engine().is_paused());
    r.c.hotkey(HotkeyAction::DisableForHour).unwrap();
    assert!(!r.c.engine().is_paused());
    r.c.pause_until_sunrise();
    assert!(r.c.engine().is_paused());
    r.c.toggle_pause();
    assert!(!r.c.engine().is_paused());

    r.c.hotkey(HotkeyAction::Dimmer).unwrap();
    assert!(saved(&r).brightness < 1.0);
    r.c.hotkey(HotkeyAction::Brighter).unwrap();
    assert_eq!(saved(&r).brightness, 1.0);
    r.c.hotkey(HotkeyAction::Warmer).unwrap();
    assert_eq!(saved(&r).preset, Preset::Custom);
    let warmer = saved(&r).custom_plan.day;
    r.c.hotkey(HotkeyAction::Cooler).unwrap();
    assert!(saved(&r).custom_plan.day > warmer);
    r.c.hotkey(HotkeyAction::ToggleDarkroom).unwrap();
    assert_eq!(saved(&r).effect, ColorEffect::Darkroom);
}

#[test]
fn movie_mode_and_preview() {
    let mut r = rig();
    r.c.toggle_movie_mode();
    assert!(!r.c.status().disabled.is_empty());
    r.c.toggle_movie_mode();
    let evening = morning() + Duration::hours(12);
    r.c.preview(Some(evening));
    assert!(r.c.status().preview.is_some());
    r.c.preview(None);
    assert!(r.c.status().preview.is_none());
}

#[test]
fn trends_are_clamped() {
    let r = rig();
    assert_eq!(r.c.trends(7).nights.len(), 7);
    assert_eq!(r.c.trends(0).nights.len(), 1);
    assert_eq!(r.c.trends(999).nights.len(), 60);
}

#[test]
fn searches_places_and_coordinates() {
    let r = rig();
    let hits = r.c.search_places("lon");
    assert_eq!(hits[0].name, "London, UK");
    assert_eq!(hits[0].label, "51.5°N, 0.1°W");
    let coords = r.c.search_places("-33.9, 151.2");
    assert_eq!(coords.len(), 1);
    assert_eq!(coords[0].name, coords[0].label);
    assert_eq!(coords[0].label, "33.9°S, 151.2°E");
    assert!(r.c.search_places("zzzz").is_empty());
}

#[test]
fn auto_detect_uses_the_time_zone() {
    let r = rig();
    assert_eq!(r.c.auto_detect().unwrap().name, "Los Angeles, CA");
    // Without a zone name, the UTC offset gives a nearby city or coordinates.
    let (c, ..) = rig_with(Box::new(MemoryStore::default()), None);
    let guess = c.auto_detect().unwrap();
    assert!((guess.longitude - -120.0).abs() < 5.0);
}

#[test]
fn solar_window_is_todays_local_day() {
    let r = rig();
    let w = r.c.solar_window(34.0, -118.5).unwrap();
    let local = |t: DateTime<Utc>| {
        t.with_timezone(&FixedOffset::west_opt(8 * 3600).unwrap())
            .format("%d %H:%M")
            .to_string()
    };
    let (rise, set) = (local(w.sunrise.unwrap()), local(w.sunset.unwrap()));
    assert!(rise.starts_with("08 06:4"), "{rise}");
    assert!(set.starts_with("08 16:4"), "{set}");
    // Polar night: no sunrise at all.
    let polar = r.c.solar_window(80.0, 0.0).unwrap();
    assert!(polar.sunrise.is_none() && polar.sunset.is_none());
    assert!(r.c.solar_window(95.0, 0.0).is_err());
}

#[test]
fn remembers_the_last_app_other_than_sundown() {
    let mut r = rig();
    assert_eq!(r.c.foreground_app(), None);
    r.fg.set(Some(AppInfo::new("C:\\Apps\\Blender.exe", false)));
    r.c.tick();
    assert_eq!(r.c.foreground_app().as_deref(), Some("Blender"));
    r.fg.set(Some(AppInfo::new(&format!("{SELF_APP}.exe"), false)));
    r.c.tick();
    assert_eq!(r.c.foreground_app().as_deref(), Some("Blender"));
}

#[test]
fn history_is_saved_when_it_changes_and_on_shutdown() {
    let mut r = rig();
    let before = *r.history.1.lock().unwrap();
    // An evening of use creates history samples.
    r.clock.set(morning() + Duration::hours(11));
    for _ in 0..3 {
        r.c.tick();
        r.clock.advance(Duration::minutes(2));
    }
    assert!(*r.history.1.lock().unwrap() > before);
    let n = *r.history.1.lock().unwrap();
    r.c.shutdown();
    assert_eq!(*r.history.1.lock().unwrap(), n + 1);
}

#[test]
fn shutdown_restores_the_display() {
    let mut r = rig();
    r.clock.set(morning() + Duration::hours(12));
    r.c.set_preset(Preset::Candlelight).unwrap();
    for _ in 0..120 {
        r.clock.advance(Duration::seconds(1));
        r.c.tick();
    }
    assert!(r.backend.ramp("main").looks_tinted());
    r.c.reset_limits();
    r.c.shutdown();
    assert!(!r.backend.ramp("main").looks_tinted());
}

#[test]
fn file_history_store_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileStore::new(dir.path().join("history.json"));
    assert_eq!(HistoryStore::load(&store), History::default());
    let mut h = History::default();
    h.record(morning(), &la_zone(), 3000.0, true, true);
    HistoryStore::save(&store, &h).unwrap();
    assert_eq!(HistoryStore::load(&store), h);
    let blocked = FileStore::new(dir.path().join("history.json").join("nested"));
    assert!(HistoryStore::save(&blocked, &h).is_err());
}
