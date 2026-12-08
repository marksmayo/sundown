//! Small traits for the rest of the operating system.

use crate::disable::AppInfo;

/// Reports the application in front of the user.
pub trait ForegroundApps: Send {
    fn foreground(&mut self) -> Option<AppInfo>;
}

/// Switches the system light/dark appearance.
pub trait ThemeSwitcher: Send {
    fn set_dark(&mut self, dark: bool) -> Result<(), String>;
}

/// Reports how long the user has been idle (no keyboard or mouse input).
pub trait ActivityMonitor: Send {
    /// Seconds since the last input, or `None` if unknown.
    fn idle_seconds(&mut self) -> Option<u64>;
}

/// Makes the mouse cursor follow the screen tint. Hardware cursors bypass
/// the gamma ramp on some systems, leaving a bright white pointer at night.
pub trait CursorWarmth: Send {
    fn set_software_cursor(&mut self, on: bool) -> Result<(), String>;
}

/// Unknown activity: the user is assumed present.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoActivity;

impl ActivityMonitor for NoActivity {
    fn idle_seconds(&mut self) -> Option<u64> {
        None
    }
}

/// A cursor controller that does nothing (platforms where the hardware
/// cursor is already tinted).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoCursor;

impl CursorWarmth for NoCursor {
    fn set_software_cursor(&mut self, _on: bool) -> Result<(), String> {
        Ok(())
    }
}

/// Idle time controlled by tests.
#[derive(Clone, Debug, Default)]
pub struct ManualActivity(pub std::sync::Arc<std::sync::Mutex<Option<u64>>>);

impl ManualActivity {
    pub fn set(&self, idle: Option<u64>) {
        *self.0.lock().expect("activity lock") = idle;
    }
}

impl ActivityMonitor for ManualActivity {
    fn idle_seconds(&mut self) -> Option<u64> {
        *self.0.lock().expect("activity lock")
    }
}

/// A cursor controller that records requests.
#[derive(Clone, Debug, Default)]
pub struct RecordingCursor(pub std::sync::Arc<std::sync::Mutex<Vec<bool>>>);

impl RecordingCursor {
    pub fn calls(&self) -> Vec<bool> {
        self.0.lock().expect("cursor lock").clone()
    }
}

impl CursorWarmth for RecordingCursor {
    fn set_software_cursor(&mut self, on: bool) -> Result<(), String> {
        self.0.lock().expect("cursor lock").push(on);
        Ok(())
    }
}

/// A `ForegroundApps` that never reports anything.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoForeground;

impl ForegroundApps for NoForeground {
    fn foreground(&mut self) -> Option<AppInfo> {
        None
    }
}

/// A `ThemeSwitcher` that does nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoTheme;

impl ThemeSwitcher for NoTheme {
    fn set_dark(&mut self, _dark: bool) -> Result<(), String> {
        Ok(())
    }
}

/// A foreground provider controlled by tests.
#[derive(Clone, Debug, Default)]
pub struct ManualForeground(pub std::sync::Arc<std::sync::Mutex<Option<AppInfo>>>);

impl ManualForeground {
    pub fn set(&self, app: Option<AppInfo>) {
        *self.0.lock().expect("foreground lock") = app;
    }
}

impl ForegroundApps for ManualForeground {
    fn foreground(&mut self) -> Option<AppInfo> {
        self.0.lock().expect("foreground lock").clone()
    }
}

/// A theme switcher that records requests.
#[derive(Clone, Debug, Default)]
pub struct RecordingTheme(pub std::sync::Arc<std::sync::Mutex<Vec<bool>>>);

impl RecordingTheme {
    pub fn calls(&self) -> Vec<bool> {
        self.0.lock().expect("theme lock").clone()
    }
}

impl ThemeSwitcher for RecordingTheme {
    fn set_dark(&mut self, dark: bool) -> Result<(), String> {
        self.0.lock().expect("theme lock").push(dark);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_doubles() {
        let f = ManualForeground::default();
        f.set(Some(AppInfo::new("x", false)));
        assert_eq!(f.clone().foreground().unwrap().name, "x");
        let t = RecordingTheme::default();
        t.clone().set_dark(true).unwrap();
        assert_eq!(t.calls(), vec![true]);
    }

    #[test]
    fn null_objects() {
        assert_eq!(NoForeground.foreground(), None);
        assert_eq!(NoTheme.set_dark(true), Ok(()));
        assert_eq!(NoActivity.idle_seconds(), None);
        assert_eq!(NoCursor.set_software_cursor(true), Ok(()));
        let a = ManualActivity::default();
        a.set(Some(5));
        assert_eq!(a.clone().idle_seconds(), Some(5));
        let c = RecordingCursor::default();
        c.clone().set_software_cursor(true).unwrap();
        assert_eq!(c.calls(), vec![true]);
    }
}
