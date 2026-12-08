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
    }
}
