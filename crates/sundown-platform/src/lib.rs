//! Operating-system backends for Sundown.
//!
//! Each OS module implements the small traits from `sundown_core`
//! (`GammaBackend`, `ForegroundApps`, `ActivityMonitor`, `ThemeSwitcher`,
//! `CursorWarmth`). The FFI is kept as thin as possible; anything that can be
//! expressed as pure logic lives in [`util`] and is unit tested.

use sundown_core::display::GammaBackend;
use sundown_core::system::{ActivityMonitor, CursorWarmth, ForegroundApps, ThemeSwitcher};

pub mod util;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as os;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(all(unix, not(target_os = "macos")))]
use linux as os;

/// The display gamma backend for this OS.
pub fn gamma_backend() -> Box<dyn GammaBackend> {
    os::gamma_backend()
}

/// Reports the frontmost application.
pub fn foreground() -> Box<dyn ForegroundApps> {
    os::foreground()
}

/// Reports keyboard/mouse idle time.
pub fn activity() -> Box<dyn ActivityMonitor> {
    os::activity()
}

/// Switches the system light/dark appearance.
pub fn theme() -> Box<dyn ThemeSwitcher> {
    os::theme()
}

/// Makes the mouse pointer follow the tint.
pub fn cursor() -> Box<dyn CursorWarmth> {
    os::cursor()
}

/// The system's IANA time-zone name, e.g. `America/Los_Angeles`.
pub fn timezone_name() -> Option<String> {
    iana_time_zone::get_timezone().ok()
}

/// Whether the OS limits how far gamma can be changed and the limit has
/// not been lifted (Windows only).
pub fn color_range_limited() -> bool {
    os::color_range_limited()
}

/// Lifts the OS colour-range limit (Windows: asks for administrator
/// approval and sets `GdiIcmGammaRange`). Takes effect after sign-in.
pub fn expand_color_range() -> Result<(), String> {
    os::expand_color_range()
}
