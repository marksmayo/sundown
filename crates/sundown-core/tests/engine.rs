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
use sundown_core::routines::{Anchor, Routines};
use sundown_core::schedule::Period;
use sundown_core::settings::Settings;
use sundown_core::status::Warning;
use sundown_core::system::{ManualActivity, RecordingCursor};
use sundown_core::system::{ManualForeground, RecordingTheme};
use sundown_core::time::{ManualClock, WallTime, Zone};
use sundown_core::transition::TransitionSpeed;

/// Los Angeles, local time = UTC−8 in January.
fn la() -> Coordinates {
    Coordinates::new(34.0, -118.5).unwrap()
}

fn local(d: u32, h: u32, m: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, d, 0, 0, 0).unwrap()
        + Duration::hours(i64::from(h) + 8)
        + Duration::minutes(i64::from(m))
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
            routines: if settings.routines == Routines::default() {
                Routines::none()
            } else {
                settings.routines.clone()
            },
            ..settings
        },
        Services {
            backend: Box::new(backend.clone()),
            clock: Box::new(clock.clone()),
            zone: Box::new(Zone(chrono::FixedOffset::west_opt(8 * 3600).unwrap())),
            foreground: Box::new(fg.clone()),
            theme: Box::new(theme.clone()),
            activity: Box::new(sundown_core::system::NoActivity),
            cursor: Box::new(sundown_core::system::NoCursor),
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
    assert!(
        s.headline.starts_with("It's bedtime. You wake in 8 hours"),
        "{}",
        s.headline
    );
    assert!(s.tooltip().contains("Wake in"));
    assert!(r.backend.ramp("main").blue[255] < 20000);
}

#[test]
fn slow_transition_follows_speed_setting() {
    let settings = Settings {
        transition_speed: TransitionSpeed::SLOW,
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
    r.engine
        .set_slot_kelvin(PlanSlot::Sunset, Kelvin::new(2900));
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
    assert_eq!(
        r.engine.settings().disabled_apps,
        vec!["game.exe".to_string()]
    );
    r.engine.toggle_app("Game");
    assert!(r.engine.settings().disabled_apps.is_empty());
    r.engine.toggle_app("  ");
    assert!(r.engine.settings().disabled_apps.is_empty());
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
    r.engine
        .update_settings(|s| s.wake_time = WallTime::new(9, 0));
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
    assert!(
        s.warnings
            .iter()
            .any(|w| matches!(w, Warning::DisplayFailed { .. }))
    );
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
            activity: Box::new(sundown_core::system::NoActivity),
            cursor: Box::new(sundown_core::system::NoCursor),
        },
        la(),
    );
    let s = e.tick();
    assert!(s.warnings.contains(&Warning::NoDisplays));
    assert!(
        s.warnings
            .iter()
            .any(|w| matches!(w, Warning::DisplayFailed { .. }))
    );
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

fn routines_rig(now: DateTime<Utc>) -> Rig {
    let mut r = rig(now, Settings::default());
    r.engine
        .update_settings(|s| s.routines = Routines::default());
    r
}

#[test]
fn routines_override_the_preset() {
    let mut r = routines_rig(local(2, 23, 0));
    let s = r.engine.tick();
    assert_eq!(s.kelvin, 1900);
    assert_eq!(s.routine.as_deref(), Some("Deep Night Candlelight"));
    assert_eq!(s.kelvin_name, "Candle");
    // The slider edits the routine while it runs.
    r.engine.set_current_kelvin(Kelvin::new(2100));
    assert_eq!(r.engine.settings().routines.items[2].to.get(), 2100);
    r.engine.nudge_kelvin(1);
    assert_eq!(r.engine.settings().routines.items[2].to.get(), 2200);
    assert_eq!(r.engine.tick().kelvin, 2200);
    // Outside routines the slider edits the plan.
    r.clock.set(local(2, 12, 0));
    r.engine.set_current_kelvin(Kelvin::new(6000));
    assert_eq!(r.engine.settings().custom_plan.day.get(), 6000);
    assert_eq!(r.engine.tick().routine, None);
}

#[test]
fn routine_days_are_respected_through_engine() {
    let mut r = routines_rig(local(2, 23, 0)); // Friday
    r.engine.update_settings(|s| s.routines.days[4] = false);
    assert_eq!(r.engine.tick().kelvin, 2300);
    r.engine.update_settings(|s| {
        s.routines.days[4] = true;
        s.routines.items[1].start = Anchor::Sunset { offset_minutes: 30 };
    });
    assert_eq!(r.engine.tick().kelvin, 1900);
}

#[test]
fn chart_preview_shows_another_hour_then_reverts() {
    let mut r = rig(local(2, 12, 0), Settings::default());
    r.engine.tick();
    r.engine.preview(Some(local(2, 23, 0)));
    let s = r.engine.tick();
    assert_eq!(s.kelvin, 2300);
    assert_eq!(s.preview, Some(local(2, 23, 0)));
    r.clock.advance(Duration::seconds(16));
    let s = r.engine.tick();
    assert_eq!(s.preview, None, "previews expire");
    r.engine.preview(Some(local(2, 23, 0)));
    r.engine.tick();
    r.engine.preview(None);
    r.clock.advance(Duration::seconds(1));
    assert!(
        r.engine.tick().kelvin < 6500,
        "fades back rather than jumping"
    );
}

#[test]
fn preview_while_paused_still_shows_colour() {
    let mut r = rig(local(2, 12, 0), Settings::default());
    r.engine.pause_for(Duration::hours(1));
    assert!(r.engine.is_paused());
    r.engine.preview(Some(local(2, 23, 0)));
    let s = r.engine.tick();
    assert_eq!(s.kelvin, 2300);
    assert_eq!(s.period_label, "Paused");
}

#[test]
fn today_forecast_starts_at_local_midnight() {
    let r = rig(local(2, 15, 0), Settings::default());
    let f = r.engine.forecast_today(60);
    assert_eq!(f.len(), 25);
    assert_eq!(f[0].at, local(2, 0, 0));
    let s = rig(local(2, 15, 0), Settings::default())
        .engine
        .forecast_from(local(2, 0, 0), 1, 30);
    assert_eq!(s.len(), 3);
}

#[test]
fn status_names_things() {
    let mut r = rig(local(2, 12, 0), Settings::default());
    let s = r.engine.tick();
    assert_eq!(s.period_label, "Daylight");
    assert_eq!(s.kelvin_name, "Crisp Daylight");
    assert_eq!(s.transition_label, "Smooth (60s)");
    assert_eq!(s.transition_style, "Smooth glide");
    assert_eq!(s.location_name.as_deref(), Some("Los Angeles, CA"));
    let (rise, set) = (s.today_sunrise.unwrap(), s.today_sunset.unwrap());
    assert!(rise < s.now && s.now < set);
    r.engine
        .update_settings(|s| s.location_name = Some("Home".into()));
    assert_eq!(r.engine.tick().location_name.as_deref(), Some("Home"));
}

#[test]
fn location_change_refreshes_sun_cache() {
    let mut r = rig(local(2, 12, 0), Settings::default());
    let before = r.engine.tick().today_sunset;
    r.engine
        .update_settings(|s| s.location = Some(Coordinates::new(51.5, -0.1).unwrap()));
    assert_ne!(r.engine.tick().today_sunset, before);
}

fn rig_with(
    now: DateTime<Utc>,
    activity: ManualActivity,
    cursor: RecordingCursor,
) -> (Engine, ManualClock) {
    let clock = ManualClock::new(now);
    let engine = Engine::new(
        Settings {
            location: Some(la()),
            routines: Routines::none(),
            ..Settings::default()
        },
        Services {
            backend: Box::new(MockBackend::with_displays(vec![FakeDisplay::new(
                "main", 256,
            )])),
            clock: Box::new(clock.clone()),
            zone: Box::new(Zone(chrono::FixedOffset::west_opt(8 * 3600).unwrap())),
            foreground: Box::new(ManualForeground::default()),
            theme: Box::new(RecordingTheme::default()),
            activity: Box::new(activity),
            cursor: Box::new(cursor),
        },
        la(),
    );
    (engine, clock)
}

#[test]
fn history_is_recorded_and_trended() {
    let activity = ManualActivity::default();
    let (mut e, clock) = rig_with(
        local(2, 20, 0),
        activity.clone(),
        RecordingCursor::default(),
    );
    activity.set(Some(5));
    e.tick();
    assert!(e.take_history_dirty());
    assert!(!e.take_history_dirty());
    // Away all night: idle, then back in the morning.
    activity.set(Some(10_000));
    clock.set(local(2, 23, 0));
    e.tick();
    activity.set(Some(1));
    clock.set(local(3, 7, 0));
    e.tick();
    let night = e
        .history()
        .night(chrono::NaiveDate::from_ymd_opt(2026, 1, 2).unwrap())
        .unwrap();
    assert_eq!(night.sleep_minutes(), Some(11 * 60));
    let t = e.trends(7);
    assert_eq!(t.nights.len(), 7);
    assert_eq!(t.nights[6].sleep_minutes, Some(660));
    e.set_history(Default::default());
    assert!(e.history().nights.is_empty());
    e.update_settings(|s| s.sleep_insights = false);
    clock.advance(Duration::minutes(5));
    e.tick();
    assert!(e.history().nights.is_empty());
}

#[test]
fn cursor_warmth_follows_setting_and_is_restored() {
    let cursor = RecordingCursor::default();
    let (mut e, _) = rig_with(local(2, 20, 0), ManualActivity::default(), cursor.clone());
    e.tick();
    assert!(cursor.calls().is_empty(), "untouched until enabled");
    e.update_settings(|s| s.match_cursor_warmth = true);
    e.tick();
    e.tick();
    assert_eq!(cursor.calls(), vec![true]);
    e.shutdown();
    assert_eq!(cursor.calls(), vec![true, false]);
}
