//! One regression test per known f.lux issue (see docs/BUGS.md).
//! Each was written before its fix and observed failing.

use chrono::{DateTime, Duration, TimeZone, Utc};
use sundown_core::color::Kelvin;
use sundown_core::disable::AppInfo;
use sundown_core::display::mock::{FakeDisplay, MockBackend};
use sundown_core::display::{Applier, BackendError, DisplayOutcome, reset_all};
use sundown_core::engine::{Engine, Services};
use sundown_core::geo::Coordinates;
use sundown_core::hotkeys::{HotkeyAction, HotkeyError, HotkeySettings};
use sundown_core::preset::{ColorPlan, Preset};
use sundown_core::ramp::{ColorEffect, GammaRamp, Look, build_ramp};
use sundown_core::settings::{FileStore, LoadOutcome, Settings, SettingsStore};
use sundown_core::status::Warning;
use sundown_core::system::{ManualForeground, NoTheme};
use sundown_core::time::{ManualClock, WallTime, Zone};
use sundown_core::transition::{Smoother, TransitionSpeed};

fn t(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
}

fn warm() -> Look {
    Look::new(2300.0, 1.0, ColorEffect::None)
}

fn applier(displays: Vec<FakeDisplay>) -> (MockBackend, Applier) {
    let b = MockBackend::with_displays(displays);
    let mut a = Applier::new(Box::new(b.clone()));
    a.refresh_displays().unwrap();
    (b, a)
}

fn engine_at(
    now: DateTime<Utc>,
    settings: Settings,
    loc: Coordinates,
) -> (Engine, ManualClock, MockBackend, ManualForeground) {
    let clock = ManualClock::new(now);
    let backend = MockBackend::with_displays(vec![FakeDisplay::new("main", 256)]);
    let fg = ManualForeground::default();
    let engine = Engine::new(
        settings,
        Services {
            backend: Box::new(backend.clone()),
            clock: Box::new(clock.clone()),
            zone: Box::new(Zone(chrono::Utc)),
            foreground: Box::new(fg.clone()),
            theme: Box::new(NoTheme),
            activity: Box::new(sundown_core::system::NoActivity),
            cursor: Box::new(sundown_core::system::NoCursor),
        },
        loc,
    );
    (engine, clock, backend, fg)
}

/// B01: Windows rejects ramps far from identity; we must fall back to the
/// warmest accepted ramp and say so, instead of failing every tick.
#[test]
fn b01_rejected_ramp_falls_back_to_warmest_accepted() {
    let mut d = FakeDisplay::new("win", 256);
    d.max_deviation = Some(0.45);
    let (b, mut a) = applier(vec![d]);
    let report = a.apply(&warm(), t(2026, 1, 1, 22, 0));
    let DisplayOutcome::RangeLimited { strength } = report["win"] else {
        panic!("expected RangeLimited, got {:?}", report["win"]);
    };
    assert!(strength > 0.3 && strength < 1.0, "{strength}");
    let applied = b.ramp("win");
    assert_ne!(
        applied,
        GammaRamp::identity(256),
        "something must be applied"
    );
    assert!(applied.deviation_from(&GammaRamp::identity(256)) <= 0.45);
    // A slightly different look is still limited, without new failures.
    let again = a.apply(
        &Look::new(2350.0, 1.0, ColorEffect::None),
        t(2026, 1, 1, 22, 0),
    );
    assert!(matches!(again["win"], DisplayOutcome::RangeLimited { .. }));
    // After expanding the range the full look applies.
    b.hw.lock().unwrap().displays[0].max_deviation = None;
    a.reset_limits();
    assert_eq!(
        a.apply(&warm(), t(2026, 1, 1, 22, 0))["win"],
        DisplayOutcome::Applied
    );
}

/// B02: Fighting another tint program (Night Light etc.) causes flicker.
#[test]
fn b02_repeated_external_resets_are_reported_as_conflict_and_backed_off() {
    let (b, mut a) = applier(vec![FakeDisplay::new("a", 256)]);
    let start = t(2026, 1, 1, 22, 0);
    a.apply(&warm(), start);
    let mut last = None;
    for i in 0..3 {
        b.tamper("a", GammaRamp::identity(256));
        last = a
            .check_drift(start + Duration::seconds(5 * (i + 1)))
            .get("a")
            .cloned();
    }
    assert_eq!(last, Some(DisplayOutcome::Conflict));
    // While backing off, we leave the other program alone.
    b.tamper("a", GammaRamp::identity(256));
    a.check_drift(start + Duration::seconds(20));
    a.apply(&warm(), start + Duration::seconds(21));
    assert_eq!(b.ramp("a"), GammaRamp::identity(256));
    // After the back-off period we try again.
    let later = start + Duration::minutes(6);
    a.apply(&warm(), later);
    assert_ne!(b.ramp("a"), GammaRamp::identity(256));
}

/// B03: Colours reset after sleep/UAC/fullscreen games.
#[test]
fn b03_watchdog_reapplies_after_external_reset() {
    let (b, mut a) = applier(vec![FakeDisplay::new("a", 256)]);
    let now = t(2026, 1, 1, 22, 0);
    a.apply(&warm(), now);
    let expected = b.ramp("a");
    b.tamper("a", GammaRamp::identity(256));
    let report = a.check_drift(now + Duration::seconds(5));
    assert_eq!(report["a"], DisplayOutcome::Reapplied);
    assert_eq!(b.ramp("a"), expected);
    // No drift → nothing reported.
    assert!(a.check_drift(now + Duration::seconds(10)).is_empty());
}

/// B04: Wake times must survive daylight-saving changes.
#[test]
fn b04_wake_time_across_dst_spring_forward() {
    let la = Zone(chrono_tz::America::Los_Angeles);
    // 2026-03-07 12:00 PST; DST starts 2026-03-08 02:00.
    let now = t(2026, 3, 7, 20, 0);
    let wake = WallTime::new(7, 0);
    // 07:00 PDT = 14:00 UTC.
    assert_eq!(wake.next_after(now, &la), t(2026, 3, 8, 14, 0));
    // A wake time in the skipped hour resolves to the moment after the gap.
    let gap = WallTime::new(2, 30);
    assert_eq!(gap.next_after(now, &la), t(2026, 3, 8, 10, 0));
}

#[test]
fn b04_wake_time_across_dst_fall_back() {
    let la = Zone(chrono_tz::America::Los_Angeles);
    // 2026-10-31 12:00 PDT; DST ends 2026-11-01 02:00.
    let now = t(2026, 10, 31, 19, 0);
    // 07:00 PST = 15:00 UTC.
    assert_eq!(
        WallTime::new(7, 0).next_after(now, &la),
        t(2026, 11, 1, 15, 0)
    );
    // 01:30 happens twice; use the first.
    assert_eq!(
        WallTime::new(1, 30).next_after(now, &la),
        t(2026, 11, 1, 8, 30)
    );
}

/// B05: Screen must not stay tinted after quit or crash.
#[test]
fn b05_dropping_the_applier_restores_displays() {
    let (b, mut a) = applier(vec![FakeDisplay::new("a", 256)]);
    a.apply(&warm(), t(2026, 1, 1, 22, 0));
    drop(a);
    assert_eq!(b.ramp("a"), GammaRamp::identity(256));
}

#[test]
fn b05_reset_all_clears_leftover_tint() {
    let b = MockBackend::with_displays(vec![
        FakeDisplay::new("a", 256),
        FakeDisplay::new("b", 1024),
    ]);
    b.tamper("a", build_ramp(&GammaRamp::identity(256), &warm()));
    let mut backend = b.clone();
    assert!(reset_all(&mut backend).is_empty());
    assert_eq!(b.ramp("a"), GammaRamp::identity(256));
    assert_eq!(b.hw.lock().unwrap().restores, 1);
}

/// B06: One failing display must not stop the others.
#[test]
fn b06_one_display_failure_does_not_block_others() {
    let mut bad = FakeDisplay::new("bad", 256);
    bad.fail = Some(BackendError::Os("driver".into()));
    let (b, mut a) = applier(vec![bad, FakeDisplay::new("good", 1024)]);
    let report = a.apply(&warm(), t(2026, 1, 1, 22, 0));
    assert!(matches!(report["bad"], DisplayOutcome::Failed { .. }));
    assert_eq!(report["good"], DisplayOutcome::Applied);
    assert_eq!(b.ramp("good").size(), 1024);
}

#[test]
fn b06_unreadable_display_does_not_block_enumeration() {
    let mut bad = FakeDisplay::new("bad", 256);
    bad.fail_reads = true;
    let b = MockBackend::with_displays(vec![bad, FakeDisplay::new("good", 256)]);
    let mut a = Applier::new(Box::new(b.clone()));
    assert!(a.refresh_displays().is_ok());
    assert!(a.display_ids().contains(&"good".to_string()));
}

/// B07: Redundant writes waste CPU and can flicker.
#[test]
fn b07_unchanged_ramp_is_not_rewritten() {
    let (b, mut a) = applier(vec![FakeDisplay::new("a", 256)]);
    let now = t(2026, 1, 1, 22, 0);
    assert_eq!(a.apply(&warm(), now)["a"], DisplayOutcome::Applied);
    assert_eq!(a.apply(&warm(), now)["a"], DisplayOutcome::Unchanged);
    assert_eq!(b.writes(), 1);
}

/// B08: No sunrise/sunset near the poles.
#[test]
fn b08_polar_night_and_day_work() {
    let svalbard = Coordinates::new(78.2, 15.6).unwrap();
    let (mut e, clock, _, _) = engine_at(t(2026, 12, 21, 12, 0), Settings::default(), svalbard);
    let s = e.tick();
    assert!(s.sun.next_sunrise.is_none());
    assert!(s.kelvin < 6500, "polar night is night");
    e.pause_until_sunrise();
    let s = e.tick();
    assert!(!s.disabled.is_empty());
    clock.set(t(2026, 6, 21, 0, 0));
    e.resume();
    let s = e.tick();
    assert!(s.sun.next_sunset.is_none());
}

/// B09: "Stuck disabled for Chrome": reasons are visible and removable.
#[test]
fn b09_app_disable_is_visible_and_removable() {
    let settings = Settings {
        disabled_apps: vec!["chrome".into()],
        ..Settings::default()
    };
    let la = Coordinates::new(34.0, -118.5).unwrap();
    let (mut e, _, _, fg) = engine_at(t(2026, 1, 2, 5, 0), settings, la);
    fg.set(Some(AppInfo::new("Chrome.exe", false)));
    let s = e.tick();
    assert_eq!(s.headline, "Disabled for chrome.");
    e.toggle_app("chrome");
    assert!(e.settings().disabled_apps.is_empty());
    assert!(e.tick().disabled.is_empty());
}

/// B10: After sleep or a clock change, don't crawl from a stale colour.
#[test]
fn b10_large_clock_jump_snaps_to_target() {
    let mut s = Smoother::new();
    let night = t(2026, 1, 1, 23, 0);
    s.snap(2700.0, night);
    let earlier = night - Duration::hours(10);
    let k = s.step(6500.0, earlier, TransitionSpeed::SLOW);
    assert!((k - 6500.0).abs() < 1e-6, "{k}");
    let mut s = Smoother::new();
    s.snap(2700.0, night);
    let k = s.step(6500.0, night + Duration::minutes(6), TransitionSpeed::SLOW);
    assert!((k - 6500.0).abs() < 1e-6, "{k}");
}

/// B11: The display's calibration (VCGT) must be preserved.
#[test]
fn b11_calibration_is_preserved() {
    let mut d = FakeDisplay::new("cal", 256);
    let mut cal = GammaRamp::identity(256);
    for v in cal.blue.iter_mut() {
        *v = (f64::from(*v) * 0.96).round() as u16;
    }
    d.ramp = cal.clone();
    let (b, mut a) = applier(vec![d]);
    a.apply(&Look::NEUTRAL, t(2026, 1, 1, 12, 0));
    assert_eq!(b.ramp("cal"), cal);
    a.apply(&warm(), t(2026, 1, 1, 22, 0));
    assert_eq!(b.ramp("cal"), build_ramp(&cal, &warm()));
}

/// B12: A tint left by a crash must not be treated as calibration.
#[test]
fn b12_leftover_tint_is_not_captured_as_original() {
    let mut d = FakeDisplay::new("a", 256);
    d.ramp = build_ramp(
        &GammaRamp::identity(256),
        &Look::new(3400.0, 1.0, ColorEffect::None),
    );
    let (_, a) = applier(vec![d]);
    assert_eq!(a.original("a"), Some(&GammaRamp::identity(256)));
}

/// B13: A damaged settings file must not silently wipe settings.
#[test]
fn b13_corrupt_settings_are_backed_up_and_defaults_used() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(&path, "{ this is not json").unwrap();
    let store = FileStore::new(&path);
    let (settings, outcome) = store.load().unwrap();
    assert_eq!(settings, Settings::default());
    let LoadOutcome::Recovered { backup } = outcome else {
        panic!("expected Recovered, got {outcome:?}");
    };
    assert_eq!(
        std::fs::read_to_string(backup).unwrap(),
        "{ this is not json"
    );
}

#[test]
fn b13_save_is_atomic_and_leaves_no_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let store = FileStore::new(&path);
    store.save(&Settings::default()).unwrap();
    store
        .save(&Settings {
            brightness: 0.5,
            ..Settings::default()
        })
        .unwrap();
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, vec!["settings.json".to_string()]);
    assert_eq!(store.load().unwrap().0.brightness, 0.5);
}

/// B14: Without a location we still work, using an estimate.
#[test]
fn b14_missing_location_uses_estimate_and_says_so() {
    let la = Coordinates::new(34.0, -118.5).unwrap();
    let (mut e, _, _, _) = engine_at(t(2026, 1, 2, 5, 0), Settings::default(), la);
    let s = e.tick();
    assert!(s.location_is_estimate);
    assert!(s.warnings.contains(&Warning::LocationEstimated));
}

/// B15: Hotkeys must be configurable and conflicts detected.
#[test]
fn b15_hotkeys_can_be_changed_disabled_and_validated() {
    let mut h = HotkeySettings::default();
    h.bindings
        .insert(HotkeyAction::DisableForHour, "Ctrl+Alt+F9".into());
    assert!(
        h.active()
            .unwrap()
            .contains(&(HotkeyAction::DisableForHour, "Ctrl+Alt+F9".into()))
    );
    h.bindings
        .insert(HotkeyAction::Dimmer, "ctrl+alt+f9".into());
    assert!(matches!(h.active(), Err(HotkeyError::Duplicate(_))));
    h.enabled = false;
    assert_eq!(h.active(), Ok(vec![]));
}

/// B16: Explain why nothing changes when night colours are daylight.
#[test]
fn b16_daylight_night_colour_is_explained() {
    let settings = Settings {
        preset: Preset::Custom,
        custom_plan: ColorPlan::new(6500, 6500, 6500),
        location: Some(Coordinates::new(34.0, -118.5).unwrap()),
        ..Settings::default()
    };
    let (mut e, _, _, _) = engine_at(
        t(2026, 1, 2, 5, 0),
        settings,
        Coordinates::new(0.0, 0.0).unwrap(),
    );
    assert!(e.tick().warnings.contains(&Warning::NoChangeAtNight));
}

/// B17: Movie mode and timed pauses must end on their own.
#[test]
fn b17_movie_mode_and_pauses_expire() {
    let la = Coordinates::new(34.0, -118.5).unwrap();
    let (mut e, clock, _, _) = engine_at(t(2026, 1, 2, 5, 0), Settings::default(), la);
    e.toggle_movie_mode();
    assert_eq!(e.tick().disabled.len(), 1);
    clock.advance(Duration::minutes(151));
    assert!(e.tick().disabled.is_empty(), "movie mode lasts 2½ hours");
    e.pause_for(Duration::hours(1));
    e.tick();
    clock.advance(Duration::seconds(30)); // disabling fades over ~20 s
    assert_eq!(e.tick().kelvin, 6500);
    clock.advance(Duration::minutes(61));
    let s = e.tick();
    assert!(s.disabled.is_empty(), "pause lasts an hour");
    assert_eq!(Kelvin::new(s.kelvin), Kelvin::new(s.target_kelvin));
}
