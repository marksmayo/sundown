# Known f.lux issues and how Sundown addresses them

Sourced from the f.lux FAQ, v4 release notes and support forum. Each issue that
applies to Sundown has a regression test in
`crates/sundown-core/tests/regressions.rs` (named `bNN_*`). The test was written
first and seen failing (red) before the fix (green).

| ID | f.lux symptom | Root cause | Sundown fix |
|----|---------------|-----------|-------------|
| B01 | Can't go warmer than ~3400–4500 K on Windows without "Expand Color Range" + reboot | GDI rejects gamma ramps far from identity unless `GdiIcmGammaRange` = 256 | Applier detects rejection, binary-searches the warmest accepted kelvin, reports `RangeLimited`; UI offers to set the registry key |
| B02 | Flicker at sunset with Windows Night Light / Lenovo Eye Care / ASUS Splendid / Shades | Two programs fight over the gamma ramp | Watchdog detects repeated external overwrites (fight) and backs off, surfacing a "another app is changing colours" warning instead of flickering |
| B03 | Colours reset after sleep, login, UAC prompt, resolution change, fullscreen game | Another component restores the default ramp | Watchdog reads back ramps and re-applies on drift; display list re-enumerated on change |
| B04 | Transitions hours early/late; DST confusion | Local-time arithmetic, wrong offsets | All maths in UTC instants; wake time resolved through the injected time zone; tested across DST changes |
| B05 | Screen stays tinted after quit / uninstall / crash | Ramp not restored | Restore on drop, panic hook, `--reset` CLI |
| B06 | Second monitor different colour or stuck | One display failure aborts the update / per-display state lost | Per-display apply with isolated errors and per-display ramp sizes |
| B07 | Wasted CPU / flicker during transitions; games lose frames | Redundant ramp writes every tick | Writes skipped when ramp unchanged; tick cost benchmarked |
| B08 | Polar regions: no sunrise/sunset → broken schedule | Sunrise equation undefined | Elevation-based schedule; `SunEvents` returns polar day/night explicitly, never NaN |
| B09 | "Stuck disabled for Chrome", no obvious undo | Disable reasons hidden | Disable manager lists active reasons; each removable; status names the reason |
| B10 | Doesn't stay running / wrong colour after sleep | Slow transition continues from stale state | Time jump > 5 min snaps to the target |
| B11 | Calibration (ICC/VCGT) lost or colours wrong | Ramp overwritten with linear table | Ramp built on top of the captured original ramp |
| B12 | Tint compounds after crash + restart | Captured "original" is our own tinted ramp | Captured ramps that look tinted are replaced with identity |
| B13 | Settings disappear | Non-atomic writes, corrupt file → defaults overwrite | Atomic write (temp + rename); corrupt file kept as `.bak`, defaults used in memory |
| B14 | UI pops up at every boot until location set | First-run logic tied to location | Start-minimised honoured; location falls back to a time-zone estimate |
| B15 | Hotkeys clash with other apps | Fixed hotkeys | Hotkeys configurable and can be disabled |
| B16 | "I can't see any change" | Night colour set to 6500 K / daytime | Status explains *why* there is no change |
| B17 | Movie mode never ends / ends abruptly | Timer state | Movie mode is a timed disable reason (2½ h) that expires on the clock |

Out of scope (vendor driver bugs, legacy OS versions, iOS/Android, Hue, LAN API).
