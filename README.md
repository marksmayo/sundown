# Sundown

[![CI](https://github.com/marksmayo/sundown/actions/workflows/ci.yml/badge.svg)](https://github.com/marksmayo/sundown/actions/workflows/ci.yml)
[![Benchmarks](https://github.com/marksmayo/sundown/actions/workflows/benchmarks.yml/badge.svg)](https://github.com/marksmayo/sundown/actions/workflows/benchmarks.yml)
[![CodSpeed](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://codspeed.io/marksmayo/sundown)

Warmer screens after dark, following the sun. Sundown is a fast, cross-platform
(Windows, macOS, Linux/X11) display colour-temperature app in the spirit of
f.lux, with a clean modern UI.

![Main view](docs/design/main.png)

## Features

- **Follows the sun.** Your local sunrise and sunset are calculated offline. The
  schedule is based on sun elevation, so it works in polar day and polar night.
- **Wake-time aware.** Colours warm further before bed (bedtime mode), based on
  your earliest wake time.
- **Lighting presets:** Recommended, Studio Focus, Golden Sunset and
  Candlelight, or your own colours.
- **24-hour rhythm chart.** Drag across it to preview any hour on your actual
  screen. It also shows a circadian response estimate.
- **Routine scheduler.** Set clock- or sun-anchored fades per weekday, such as
  "Golden Hour Wind-Down: Sunset → 9:30 PM".
- **Sleep analytics.** Sundown learns your evenings on this device only, then
  shows your sleep window, blue-light shield and wind-down streak.
- **Colour-accurate app exclusions.** Warmth pauses while Figma, Lightroom and
  similar apps are focused. Fullscreen apps can be excluded too.
- **Quick controls** from the tray menu or hotkeys:
  - Pause for an hour, until sunrise, or for movie mode.
  - Darkroom mode.
  - Dimming.
- **Other options:**
  - Dark theme at sunset.
  - Cursor warmth matching.
  - Launch at login.
  - Configurable transition speed.

## Safe with your display

Sundown is built around the failure modes people hit with f.lux. See
[docs/BUGS.md](docs/BUGS.md); every item there has a regression test.

- Sundown never compounds a tint and keeps your calibration curves.
- Each display is handled on its own.
- If another app fights over the colours, Sundown backs off and tells you.
- The original colours are restored on quit, on crash, and with
  `sundown --reset`.

## Architecture

| Crate / folder | What it is |
|---|---|
| `crates/sundown-core` | All of the logic, which is pure and fully tested: solar position, blackbody colour, gamma ramps, schedule, routines, transitions, disable reasons, history, settings and the `Engine`. |
| `crates/sundown-platform` | Thin OS backends behind core traits: GDI (Windows), CoreGraphics (macOS) and X11 RandR (Linux). |
| `app/src-tauri` | The Tauri 2 shell. A tested `Controller`, plus thin adapters for the commands, tray, global hotkeys and autostart. |
| `app/` | The Svelte 5 + TypeScript UI. It runs against an in-memory mock in a plain browser, which is used for previews and tests. |

The design is described in [docs/DESIGN.md](docs/DESIGN.md).

Wayland compositors don't expose gamma control to apps, so on Wayland Sundown
reports that colour changes aren't supported.

## Development

Prerequisites:

- Rust (stable).
- Node 24 or later.
- On Linux, the [Tauri system packages](https://tauri.app/start/prerequisites/).

Commands:

```sh
# Core logic
cargo test --workspace
cargo bench -p sundown-core --bench core

# UI
cd app
npm ci
npm run dev        # browser preview with demo data at http://localhost:1420
npm run coverage   # Vitest with coverage
npm run tauri dev  # the real app
npm run tauri build
```

### Quality gates (CI)

- `cargo fmt`, `clippy -D warnings` and tests run on Windows, macOS and Linux.
- Rust logic needs at least 95% line coverage (`cargo llvm-cov`).
- The UI needs at least 95% line, statement and function coverage, and at
  least 90% branch coverage (Vitest).
- Benchmarks:
  - CodSpeed tracks them continuously on Linux.
  - Criterion runs them on all three OSes.
- Dependabot keeps cargo, npm and GitHub Actions dependencies up to date.

## License

MIT
