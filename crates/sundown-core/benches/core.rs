//! Hot-path benchmarks. Run locally with `cargo bench -p sundown-core`; in CI
//! they run on Linux, macOS and Windows and are uploaded to CodSpeed.

use chrono::{DateTime, Duration, TimeZone, Utc};
use criterion::{BatchSize, Criterion, black_box, criterion_group, criterion_main};
use sundown_core::circadian;
use sundown_core::color::whitepoint;
use sundown_core::display::Applier;
use sundown_core::display::mock::{FakeDisplay, MockBackend};
use sundown_core::engine::{Engine, Services};
use sundown_core::geo::Coordinates;
use sundown_core::preset::ColorPlan;
use sundown_core::ramp::{ColorEffect, GammaRamp, Look, build_ramp};
use sundown_core::schedule::{self, ScheduleConfig};
use sundown_core::settings::Settings;
use sundown_core::solar::{self, SunTimes};
use sundown_core::system::{NoForeground, NoTheme};
use sundown_core::time::{ManualClock, WallTime, Zone};

fn evening() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 6, 22, 3, 30, 0).unwrap()
}

fn la() -> Coordinates {
    Coordinates::new(34.0, -118.5).unwrap()
}

fn config() -> ScheduleConfig {
    ScheduleConfig {
        location: la(),
        plan: ColorPlan::new(6500, 3400, 2300),
        wake: WallTime::new(7, 0),
        bedtime_mode: true,
        sleep_hours: 9.0,
    }
}

fn engine(clock: ManualClock) -> Engine {
    Engine::new(
        Settings {
            location: Some(la()),
            ..Settings::default()
        },
        Services {
            backend: Box::new(MockBackend::with_displays(vec![
                FakeDisplay::new("a", 256),
                FakeDisplay::new("b", 1024),
            ])),
            clock: Box::new(clock),
            zone: Box::new(Zone(chrono::FixedOffset::west_opt(7 * 3600).unwrap())),
            foreground: Box::new(NoForeground),
            theme: Box::new(NoTheme),
            activity: Box::new(sundown_core::system::NoActivity),
            cursor: Box::new(sundown_core::system::NoCursor),
        },
        la(),
    )
}

fn color(c: &mut Criterion) {
    c.bench_function("whitepoint", |b| b.iter(|| whitepoint(black_box(3437.5))));
    c.bench_function("circadian_response", |b| {
        b.iter(|| circadian::response(black_box(3400.0), 1.0, ColorEffect::None))
    });
}

fn ramps(c: &mut Criterion) {
    let base256 = GammaRamp::identity(256);
    let base1024 = GammaRamp::identity(1024);
    let look = Look::new(2700.0, 0.9, ColorEffect::None);
    c.bench_function("build_ramp_256", |b| {
        b.iter(|| build_ramp(black_box(&base256), &look))
    });
    c.bench_function("build_ramp_1024", |b| {
        b.iter(|| build_ramp(black_box(&base1024), &look))
    });
}

fn sun(c: &mut Criterion) {
    c.bench_function("solar_elevation", |b| {
        b.iter(|| solar::elevation(black_box(evening()), la()))
    });
    c.bench_function("sun_times_around", |b| {
        b.iter(|| SunTimes::around(black_box(evening()), la()))
    });
}

fn scheduling(c: &mut Criterion) {
    let zone = Zone(chrono::FixedOffset::west_opt(7 * 3600).unwrap());
    let cfg = config();
    c.bench_function("schedule_target", |b| {
        b.iter(|| schedule::target(black_box(evening()), &cfg, &zone))
    });
    c.bench_function("forecast_24h_5min", |b| {
        b.iter(|| schedule::forecast(black_box(evening()), 24, 5, &cfg, &zone))
    });
}

fn applying(c: &mut Criterion) {
    c.bench_function("applier_apply_changed", |b| {
        let backend = MockBackend::with_displays(vec![FakeDisplay::new("a", 256)]);
        let mut applier = Applier::new(Box::new(backend));
        applier.refresh_displays().unwrap();
        let mut k = 3000.0;
        b.iter(|| {
            k = if k > 3400.0 { 3000.0 } else { k + 1.0 };
            applier.apply(&Look::new(k, 1.0, ColorEffect::None), evening())
        })
    });
    c.bench_function("applier_apply_unchanged", |b| {
        let backend = MockBackend::with_displays(vec![FakeDisplay::new("a", 256)]);
        let mut applier = Applier::new(Box::new(backend));
        applier.refresh_displays().unwrap();
        let look = Look::new(3400.0, 1.0, ColorEffect::None);
        applier.apply(&look, evening());
        b.iter(|| applier.apply(black_box(&look), evening()))
    });
}

fn ticking(c: &mut Criterion) {
    c.bench_function("engine_tick_steady", |b| {
        let clock = ManualClock::new(evening());
        let mut e = engine(clock.clone());
        e.tick();
        b.iter(|| {
            clock.advance(Duration::seconds(1));
            e.tick()
        })
    });
    c.bench_function("engine_first_tick", |b| {
        b.iter_batched(
            || engine(ManualClock::new(evening())),
            |mut e| e.tick(),
            BatchSize::SmallInput,
        )
    });
}

criterion_group!(benches, color, ramps, sun, scheduling, applying, ticking);
criterion_main!(benches);
