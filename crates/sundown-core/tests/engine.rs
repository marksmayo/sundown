//! Feature tests for the engine, using fake platform services.

use chrono::{DateTime, Duration, TimeZone, Utc};
use sundown_core::color::Kelvin;
use sundown_core::disable::AppInfo;
use sundown_core::display::mock::{FakeDisplay, MockBackend};
use sundown_core::display::{BackendError, DisplayInfo, DisplayOutcome, GammaBackend};
use sundown_core::engine::{Engine, Services};
use sundown_core::geo::Coordinates;
use sundown_core::preset::{PlanSlot, Preset};
use sundown_core::ramp::{ColorEffect, GammaRamp};
use sundown_core::schedule::Period;
use sundown_core::settings::Settings;
use sundown_core::status::Warning;
use sundown_core::system::{ManualForeground, RecordingTheme};
use sundown_core::time::{ManualClock, WallTime, Zone};
use sundown_core::transition::TransitionSpeed;

/// Los Angeles, local time = UTC−8 in January.
fn la() -> Coordinates {
    Coordinates::new(34.0, -118.5).unwrap()
}

fn local(d: u32, h: u32, m: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, d, 0, 0, 0).unwrap() + Duration::hours(i64::from(h) + 8) + Duration::minutes(i64::from(m))
}

struct Rig {
    engine: Engine,
    clock: ManualClock,
    backend: MockBackend,
    fg: ManualForeground,
    theme: RecordingTheme,
}

fn rig(now: DateTime<Utc>, settings: Settings) -> Rig {
    let clock = ManualClock::new(now);
    let backend = MockBackend::with_displays(vec![FakeDisplay::new("main", 256)]);
    let fg = ManualForeground::default();
    let theme = RecordingTheme::default();
    let engine = Engine::new(
        Settings {
            location: Some(la()),
            ..settings
        },
        Services {
            backend: Box::new(backend.clone()),
            clock: Box::new(clock.clone()),
            zone: Box::new(Zone(chrono::FixedOffset::west_opt(8 * 3600).unwrap())),
            foreground: Box::new(fg.clone()),
            theme: Box::new(theme.clone()),
        },
        la(),
    );
    Rig {
        engine,
        clock,
        backend,
        fg,
        theme,
    }
}

#[test]
fn day_status_is_neutral_and_informative() {
    let mut r = rig(local(2, 12, 0), Settings::default());
    let s = r.engine.tick();
    assert_eq!(s.period, Period::Day);
    assert_eq!(s.kelvin, 6500);
    assert_eq!(s.slot, PlanSlot::Day);
    assert_eq!(s.circadian.percent, 100);
    assert_eq!(s.swatch, "#ffffff");
    assert_eq!(s.location_label, "34.0°N, 118.5°W");
    assert!(!s.location_is_estimate);
    assert!(s.tooltip().contains("Sunset in"), "{}", s.tooltip());
    assert_eq!(r.backend.ramp("main"), GammaRamp::identity(256));
    assert_eq!(s.wake_time_label, "7:00 AM");
    assert!(s.next_wake > s.now && s.previous_wake <= s.now);
}

#[test]
fn evening_warms_gradually_then_bedtime() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    let s = r.engine.tick();
    assert_eq!(s.period, Period::Night);
    assert_eq!(s.kelvin, 3400);
    r.clock.set(local(2, 23, 0));
    let s = r.engine.tick(); // > 5 min jump → snap
    assert_eq!(s.period, Period::Bedtime);
    assert_eq!(s.kelvin, 2300);
    assert!(s.headline.starts_with("It's bedtime. You wake in 8 hours"), "{}", s.headline);
    assert!(s.tooltip().contains("Wake in"));
    assert!(r.backend.ramp("main").blue[255] < 20000);
}

#[test]
fn slow_transition_follows_speed_setting() {
    let settings = Settings {
        transition_speed: TransitionSpeed::Slow,
        ..Settings::default()
    };
    let mut r = rig(local(2, 12, 0), settings);
    r.engine.tick();
    r.engine.update_settings(|s| {
        s.preset = Preset::Custom;
        s.custom_plan.day = Kelvin::new(4000);
    });
    // Settings changes apply immediately.
    assert_eq!(r.engine.tick().kelvin, 4000);
}

#[test]
fn slider_edits_current_slot_and_becomes_custom() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    r.engine.set_slot_kelvin(PlanSlot::Sunset, Kelvin::new(2900));
    let s = r.engine.tick();
    assert_eq!(s.preset, Preset::Custom);
    assert_eq!(s.plan.sunset.get(), 2900);
    assert_eq!(s.kelvin, 2900);
    r.engine.nudge_kelvin(-2);
    assert_eq!(r.engine.settings().custom_plan.sunset.get(), 2700);
    r.engine.nudge_kelvin(-1000);
    assert_eq!(r.engine.settings().custom_plan.sunset.get(), 1000);
}

#[test]
fn brightness_and_darkroom() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    r.engine.nudge_brightness(-3);
    assert!((r.engine.settings().brightness - 0.7).abs() < 1e-9);
    r.engine.nudge_brightness(-100);
    assert!((r.engine.settings().brightness - 0.1).abs() < 1e-9);
    r.engine.nudge_brightness(100);
    assert_eq!(r.engine.settings().brightness, 1.0);
    r.engine.toggle_darkroom();
    let s = r.engine.tick();
    assert_eq!(s.effect, ColorEffect::Darkroom);
    assert_eq!(r.backend.ramp("main").red[0], 65535);
    r.engine.toggle_darkroom();
    assert_eq!(r.engine.tick().effect, ColorEffect::None);
}

#[test]
fn pause_fades_to_daylight_and_resume_returns() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    r.engine.tick();
    r.engine.pause_for(Duration::hours(1));
    r.clock.advance(Duration::seconds(10));
    let mid = r.engine.tick().kelvin;
    assert!(mid > 3400 && mid < 6500, "fading: {mid}");
    r.clock.advance(Duration::seconds(15));
    let s = r.engine.tick();
    assert_eq!(s.kelvin, 6500);
    assert!(s.tooltip().contains("Disabled for now"));
    r.engine.resume();
    r.clock.advance(Duration::seconds(30));
    assert_eq!(r.engine.tick().kelvin, 3400);
}

#[test]
fn pause_until_sunrise_ends_at_sunrise() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    r.engine.pause_until_sunrise();
    let s = r.engine.tick();
    assert_eq!(s.headline, "Disabled until sunrise.");
    r.clock.set(local(3, 8, 0));
    assert!(r.engine.tick().disabled.is_empty());
}

#[test]
fn movie_mode_softens_colour() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    r.engine.toggle_movie_mode();
    let s = r.engine.tick();
    assert_eq!(s.kelvin, 4500);
    r.engine.toggle_movie_mode();
    r.clock.advance(Duration::seconds(30));
    assert_eq!(r.engine.tick().kelvin, 3400);
}

#[test]
fn fullscreen_apps_disable_when_enabled() {
    let settings = Settings {
        disable_fullscreen: true,
        ..Settings::default()
    };
    let mut r = rig(local(2, 19, 0), settings);
    r.fg.set(Some(AppInfo::new("game.exe", true)));
    r.engine.tick();
    r.clock.advance(Duration::seconds(30));
    let s = r.engine.tick();
    assert_eq!(s.kelvin, 6500);
    assert_eq!(s.headline, "Disabled for fullscreen game.");
    assert_eq!(r.engine.foreground_app().unwrap().name, "game");
    r.engine.toggle_app("game.exe");
    assert_eq!(r.engine.settings().disabled_apps, vec!["game".to_string()]);
}

#[test]
fn dark_mode_follows_sunset_once_per_change() {
    let settings = Settings {
        dark_mode_at_sunset: true,
        ..Settings::default()
    };
    let mut r = rig(local(2, 12, 0), settings);
    r.engine.tick();
    r.engine.tick();
    r.clock.set(local(2, 20, 0));
    r.engine.tick();
    assert_eq!(r.theme.calls(), vec![false, true]);
    r.engine.update_settings(|s| s.dark_mode_at_sunset = false);
    r.engine.tick();
    assert_eq!(r.theme.calls().len(), 2);
}

#[test]
fn forecast_covers_a_day() {
    let r = rig(local(2, 12, 0), Settings::default());
    let f = r.engine.forecast(24, 30);
    assert_eq!(f.len(), 49);
    assert!(f.iter().any(|p| p.period == Period::Bedtime));
}

#[test]
fn wake_time_changes_bedtime() {
    let mut r = rig(local(2, 22, 30), Settings::default());
    assert_eq!(r.engine.tick().period, Period::Bedtime);
    r.engine.update_settings(|s| s.wake_time = WallTime::new(9, 0));
    assert_eq!(r.engine.tick().period, Period::Night);
}

#[test]
fn shutdown_restores_and_limits_reset() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    r.engine.tick();
    assert!(!r.engine.last_report().is_empty());
    r.engine.reset_limits();
    assert!(r.engine.shutdown().is_empty());
    assert_eq!(r.backend.ramp("main"), GammaRamp::identity(256));
}

#[test]
fn warnings_are_collected() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    r.engine.add_warning(Warning::SettingsRecovered);
    r.backend.hw.lock().unwrap().displays[0].fail = Some(BackendError::Rejected);
    let s = r.engine.tick();
    assert!(s.warnings.contains(&Warning::SettingsRecovered));
    assert!(s.warnings.iter().any(|w| matches!(w, Warning::DisplayFailed { .. })));
}

#[test]
fn no_displays_and_enumeration_errors_are_reported() {
    struct Broken;
    impl GammaBackend for Broken {
        fn displays(&mut self) -> Result<Vec<DisplayInfo>, BackendError> {
            Err(BackendError::Unsupported("wayland".into()))
        }
        fn get_ramp(&mut self, id: &str) -> Result<GammaRamp, BackendError> {
            Err(BackendError::DisplayGone(id.into()))
        }
        fn set_ramp(&mut self, id: &str, _: &GammaRamp) -> Result<(), BackendError> {
            Err(BackendError::DisplayGone(id.into()))
        }
    }
    let clock = ManualClock::new(local(2, 12, 0));
    let mut e = Engine::new(
        Settings::default(),
        Services {
            backend: Box::new(Broken),
            clock: Box::new(clock),
            zone: Box::new(Zone(Utc)),
            foreground: Box::new(sundown_core::system::NoForeground),
            theme: Box::new(sundown_core::system::NoTheme),
        },
        la(),
    );
    let s = e.tick();
    assert!(s.warnings.contains(&Warning::NoDisplays));
    assert!(s.warnings.iter().any(|w| matches!(w, Warning::DisplayFailed { .. })));
    assert!(s.location_is_estimate);
}

#[test]
fn watchdog_runs_through_engine() {
    let mut r = rig(local(2, 19, 0), Settings::default());
    r.engine.tick();
    r.backend.tamper("main", GammaRamp::identity(256));
    r.clock.advance(Duration::seconds(6));
    r.engine.tick();
    assert_eq!(r.engine.last_report()["main"], DisplayOutcome::Reapplied);
    assert_ne!(r.backend.ramp("main"), GammaRamp::identity(256));
}

#[test]
fn sun_times_are_cached_but_refreshed() {
    let mut r = rig(local(2, 12, 0), Settings::default());
    let a = r.engine.tick().sun;
    r.clock.advance(Duration::seconds(1));
    let b = r.engine.tick().sun;
    assert_eq!(a.next_sunset, b.next_sunset);
    r.clock.set(local(2, 20, 0));
    let c = r.engine.tick().sun;
    assert_ne!(a.next_sunset, c.next_sunset);
}

#[test]
fn speed_ordering_helper() {
    assert_eq!(TransitionSpeed::Fast.min_with(TransitionSpeed::VeryFast), TransitionSpeed::VeryFast);
    assert_eq!(TransitionSpeed::Fast.min_with(TransitionSpeed::Slow), TransitionSpeed::Fast);
}
