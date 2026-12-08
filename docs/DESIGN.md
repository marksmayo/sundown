# Sundown — Design

Sundown warms your display's colour temperature after sunset and before bed, and
restores daylight colours in the morning. It runs on Windows, macOS and Linux.

## Goals

| Goal | How |
|------|-----|
| Cross-platform | Rust core + per-OS gamma backends; Tauri v2 shell with a web UI |
| Fast | Tick loop costs microseconds (benchmarked on CodSpeed); gamma writes are deduplicated; idle CPU ≈ 0 |
| Clean, modern UI | Single compact window (status, preset, colour slider, 24 h chart, wake time, location) plus a tray menu |
| Correct | Pure, deterministic core with ≥ 95 % line coverage; every known f.lux issue has a regression test |
| Safe | Never leaves the screen tinted: restores on quit, panic and `--reset`; preserves ICC calibration |

## Architecture

```
┌──────────────────────────── app (Tauri) ────────────────────────────┐
│ UI (TypeScript, Vite)  ⇄  commands/events  ⇄  runtime loop + tray   │
└──────────────┬──────────────────────────────────────┬───────────────┘
               │ uses                                 │ injects
┌──────────────▼──────────────┐        ┌──────────────▼───────────────┐
│ sundown-core (pure)         │        │ sundown-platform (FFI)       │
│ solar · color · ramp        │ traits │ Windows GDI gamma            │
│ schedule · transition       │◄───────┤ macOS CoreGraphics transfer  │
│ disable · settings · engine │        │ Linux X11 RandR CRTC gamma   │
│ display applier · status    │        │ foreground app · theme       │
└─────────────────────────────┘        └──────────────────────────────┘
```

### SOLID mapping

* **Single responsibility** — each core module owns one concept: `solar` (sun
  position), `color` (kelvin → RGB), `ramp` (gamma tables), `schedule` (what
  colour *should* it be), `transition` (how fast to get there), `disable` (why
  we are paused), `display` (writing to hardware safely), `engine` (orchestration).
* **Open/closed** — new presets, colour effects and backends are added by data or
  by implementing a trait, without touching the engine.
* **Liskov** — every `GammaBackend` (Windows, macOS, X11, mock) honours the
  same contract, verified by a shared contract test suite run against the mock.
* **Interface segregation** — small traits: `GammaBackend`, `Clock`,
  `TimeZoneProvider`, `ForegroundApps`, `ThemeSwitcher`, `SettingsStore`.
* **Dependency inversion** — the engine depends on those traits; the app
  injects real implementations, tests inject fakes.

## Core concepts

* **Kelvin** — newtype clamped to 1000–10000 K. 6500 K = no change.
* **Whitepoint** — RGB multipliers from a blackbody table (100 K steps,
  interpolated). Interpolation between colour temperatures is done in *mired*
  space (10⁶/K) so transitions look perceptually even.
* **Gamma ramp** — per-channel lookup table (size reported by the display).
  `out[c][i] = base[c][i] × whitepoint[c] × brightness`, where `base` is the
  display's *original* ramp — so ICC/VCGT calibration is preserved.
* **Colour effects** — `None`, `Darkroom` (inverted red-on-black), `Dim`
  (brightness only). Effects are ramp transforms (open/closed).
* **Preset** — named (day, sunset, bedtime) kelvin triple: Recommended,
  Classic, Far from the Sun, Cave Painting, Working Late, Custom.
* **Schedule** — target kelvin from sun elevation (day ≥ +3°, night ≤ −6°,
  mired-linear between) and the *bedtime window* (`wake − 9 h … wake`) where the
  bedtime colour applies. Wake time is local wall-clock; all maths is in UTC
  instants with an injected time zone, so DST and travel are handled.
* **Transition** — smoother that moves the applied kelvin toward the target at
  a selected speed (Very fast 2 s, Fast 20 s, Slow 60 min). A wall-clock jump
  larger than 5 min (sleep/resume, clock change) snaps immediately.
* **Disable** — reasons stack: *for an hour*, *until sunrise*, *fullscreen
  app*, *listed app*, *movie mode* (2½ h at a sky-preserving temperature).
  The status always names the active reason, and every reason is clearable.
* **Circadian response** — melanopic / photopic ratio of a blackbody at the
  current kelvin × brightness, normalised to 6500 K, shown as a percentage.
* **Backwards alarm** — after bedtime starts, status shows "Wake in 7 h 20 m".

## Display safety (`display::Applier`)

1. Captures each display's original ramp once. If the captured ramp is already
   tinted (left over from a crash), it is replaced with identity so tint does
   not compound.
2. Writes per display; one failing display never blocks the others.
3. Skips writes when the ramp is unchanged (no flicker, no CPU).
4. Watchdog: periodically reads back the ramp; if another program reset it
   (sleep, UAC, fullscreen game, resolution change) it re-applies.
5. Range fallback: when the OS rejects a ramp (Windows GDI range limit), it
   searches for the warmest accepted temperature, applies it and reports
   `RangeLimited` so the UI can offer "Expand colour range".
6. Restores originals on quit, on panic, and via `sundown --reset`.

## Platform backends

| OS | Gamma | Foreground app / fullscreen | Dark mode |
|----|-------|-----------------------------|-----------|
| Windows | `GetDeviceGammaRamp`/`SetDeviceGammaRamp` per monitor DC | `GetForegroundWindow` + monitor bounds | `Personalize` registry |
| macOS | `CGSetDisplayTransferByTable` | `CGWindowListCopyWindowInfo` front window | `osascript` appearance |
| Linux X11 | RandR CRTC gamma (x11rb) | `_NET_ACTIVE_WINDOW`, `_NET_WM_STATE_FULLSCREEN` | `gsettings color-scheme` |

Wayland compositors expose no portable gamma API; GNOME/KDE users should use
X11 sessions or their compositor's night-light (documented limitation; a
`wlr-gamma-control` backend is on the roadmap).

## UI

One window modelled on the reference layout but cleaner: header sentence with
hamburger menu, preset dropdown, large kelvin slider for the current period,
"Sunset in 2 h, Wake in 9 h" line, a 24 h chart (colour curve, sun marker,
day/evening/bedtime bands, circadian response), wake-time stepper and location.
UI logic (formatting, chart geometry, state) lives in pure TS modules tested
with Vitest; the DOM layer is tested with jsdom.

## Testing & quality gates

* Unit tests per module, property-style tests for monotonicity/clamping.
* `tests/regressions.rs`: one red/green test per bug in [BUGS.md](BUGS.md).
* Coverage: `cargo llvm-cov` on `sundown-core` ≥ 95 % lines; Vitest ≥ 95 % on
  `app/src` logic. FFI code in `sundown-platform` and Tauri glue are kept thin
  and compiled/clippy-checked on all three OSes in CI.
* Benchmarks: `codspeed-criterion-compat` benches for the hot paths (tick,
  ramp build, sun events, forecast). CI runs them on Linux, macOS and Windows;
  results upload to CodSpeed where the runner is supported.
