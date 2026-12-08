//! Why Sundown is (temporarily) not tinting the screen.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

/// Movie mode lasts two and a half hours.
pub const MOVIE_MODE_MINUTES: i64 = 150;
/// Colour used while movie mode is on: warm, but keeps skies blue.
pub const MOVIE_MODE_KELVIN: f64 = 4500.0;

/// The application currently in front.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// Lower-case executable name without extension, e.g. `photoshop`.
    pub name: String,
    /// Friendly name for display, e.g. `Adobe Photoshop`.
    pub label: String,
    pub fullscreen: bool,
}

impl AppInfo {
    pub fn new(name: &str, fullscreen: bool) -> Self {
        let file = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
        let label = file
            .strip_suffix(".exe")
            .or_else(|| file.strip_suffix(".EXE"))
            .or_else(|| file.strip_suffix(".app"))
            .unwrap_or(file)
            .to_string();
        AppInfo {
            name: normalize_app_name(name),
            label,
            fullscreen,
        }
    }

    /// Sets the friendly name.
    pub fn with_label(mut self, label: &str) -> Self {
        if !label.trim().is_empty() {
            self.label = label.trim().to_string();
        }
        self
    }
}

/// Whether a user's exclusion entry (an app name like "DaVinci Resolve" or
/// an executable like "resolve.exe") matches a running app.
pub fn app_matches(entry: &str, app: &AppInfo) -> bool {
    let entry = normalize_app_name(entry);
    if entry.is_empty() {
        return false;
    }
    let label = app.label.to_lowercase();
    entry == app.name
        || entry.replace(' ', "") == app.name
        || entry == label
        || entry.split_whitespace().any(|w| w == app.name)
}

/// Normalises an executable path or name: file name, no extension, lower case.
pub fn normalize_app_name(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .or_else(|| file.strip_suffix(".app"))
        .unwrap_or(file);
    stem.to_lowercase()
}

/// A reason colour adjustment is off or overridden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DisableReason {
    /// Paused by the user for a fixed time (e.g. an hour).
    Paused { until: DateTime<Utc> },
    /// Paused until the sun rises.
    UntilSunrise { until: DateTime<Utc> },
    /// Movie mode: a gentler colour for a while.
    MovieMode { until: DateTime<Utc> },
    /// A fullscreen app is in front.
    Fullscreen { app: String },
    /// An app on the user's list is in front.
    App { app: String },
}

impl DisableReason {
    /// Text for the status line.
    pub fn describe(&self) -> String {
        match self {
            DisableReason::Paused { .. } => "Disabled for now".into(),
            DisableReason::UntilSunrise { .. } => "Disabled until sunrise".into(),
            DisableReason::MovieMode { .. } => "Movie mode".into(),
            DisableReason::Fullscreen { app } => format!("Disabled for fullscreen {app}"),
            DisableReason::App { app } => format!("Disabled for {app}"),
        }
    }

    /// Movie mode only softens colour; the others turn it off.
    pub fn is_full_disable(&self) -> bool {
        !matches!(self, DisableReason::MovieMode { .. })
    }
}

/// User-initiated timed disables. App-based reasons are evaluated per tick.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisableState {
    pause: Option<DisableReason>,
    movie_until: Option<DateTime<Utc>>,
}

impl DisableState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Pauses for `duration` from `now`.
    pub fn pause_for(&mut self, now: DateTime<Utc>, duration: Duration) {
        self.pause = Some(DisableReason::Paused {
            until: now + duration,
        });
    }

    /// Pauses until `sunrise`.
    pub fn pause_until(&mut self, sunrise: DateTime<Utc>) {
        self.pause = Some(DisableReason::UntilSunrise { until: sunrise });
    }

    /// Clears a user pause.
    pub fn resume(&mut self) {
        self.pause = None;
    }

    /// Starts (or restarts) movie mode.
    pub fn start_movie(&mut self, now: DateTime<Utc>) {
        self.movie_until = Some(now + Duration::minutes(MOVIE_MODE_MINUTES));
    }

    pub fn stop_movie(&mut self) {
        self.movie_until = None;
    }

    pub fn is_paused(&self) -> bool {
        self.pause.is_some()
    }

    /// Drops reasons whose time is up.
    pub fn expire(&mut self, now: DateTime<Utc>) {
        if let Some(DisableReason::Paused { until } | DisableReason::UntilSunrise { until }) =
            &self.pause
            && now >= *until
        {
            self.pause = None;
        }
        if self.movie_until.is_some_and(|until| now >= until) {
            self.movie_until = None;
        }
    }

    /// Every active reason, most important first.
    pub fn active(
        &mut self,
        now: DateTime<Utc>,
        foreground: Option<&AppInfo>,
        disabled_apps: &[String],
        disable_fullscreen: bool,
    ) -> Vec<DisableReason> {
        self.expire(now);
        let mut out = Vec::new();
        if let Some(p) = &self.pause {
            out.push(p.clone());
        }
        if let Some(app) = foreground {
            if disabled_apps.iter().any(|a| app_matches(a, app)) {
                out.push(DisableReason::App {
                    app: app.name.clone(),
                });
            } else if disable_fullscreen && app.fullscreen {
                out.push(DisableReason::Fullscreen {
                    app: app.name.clone(),
                });
            }
        }
        if let Some(until) = self.movie_until {
            out.push(DisableReason::MovieMode { until });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 20, 0, 0).unwrap()
    }

    #[test]
    fn normalises_names() {
        assert_eq!(
            normalize_app_name(r"C:\Program Files\Adobe\Photoshop.exe"),
            "photoshop"
        );
        assert_eq!(
            normalize_app_name("/Applications/Lightroom.app"),
            "lightroom"
        );
        assert_eq!(normalize_app_name("GIMP.EXE"), "gimp");
        assert_eq!(normalize_app_name("darktable"), "darktable");
        assert_eq!(AppInfo::new("Game.exe", true).name, "game");
    }

    #[test]
    fn friendly_names_match_executables() {
        let resolve = AppInfo::new(r"C:\Program Files\Blackmagic\Resolve.exe", false);
        assert_eq!(resolve.label, "Resolve");
        assert!(app_matches("DaVinci Resolve", &resolve));
        let lr = AppInfo::new("lightroom.exe", false).with_label("Adobe Lightroom Classic");
        assert_eq!(lr.label, "Adobe Lightroom Classic");
        assert!(app_matches("Lightroom Classic", &lr));
        assert!(app_matches("adobe lightroom classic", &lr));
        assert!(app_matches("Figma", &AppInfo::new("Figma.app", true)));
        assert!(app_matches("vs code", &AppInfo::new("vscode", false)));
        assert!(!app_matches("Figma", &lr));
        assert!(!app_matches("  ", &lr));
        assert_eq!(AppInfo::new("x", false).with_label(" ").label, "x");
    }

    #[test]
    fn pause_for_an_hour() {
        let mut s = DisableState::new();
        s.pause_for(t0(), Duration::hours(1));
        assert!(s.is_paused());
        let r = s.active(t0(), None, &[], false);
        assert_eq!(
            r,
            vec![DisableReason::Paused {
                until: t0() + Duration::hours(1)
            }]
        );
        s.resume();
        assert!(s.active(t0(), None, &[], false).is_empty());
    }

    #[test]
    fn pause_until_sunrise() {
        let mut s = DisableState::new();
        let sunrise = t0() + Duration::hours(10);
        s.pause_until(sunrise);
        assert_eq!(
            s.active(t0(), None, &[], false)[0].describe(),
            "Disabled until sunrise"
        );
    }

    #[test]
    fn listed_app_and_fullscreen() {
        let mut s = DisableState::new();
        let apps = vec!["Photoshop.exe".to_string()];
        let ps = AppInfo::new("photoshop", false);
        assert_eq!(
            s.active(t0(), Some(&ps), &apps, false),
            vec![DisableReason::App {
                app: "photoshop".into()
            }]
        );
        let game = AppInfo::new("game.exe", true);
        assert!(s.active(t0(), Some(&game), &apps, false).is_empty());
        let r = s.active(t0(), Some(&game), &apps, true);
        assert_eq!(r[0].describe(), "Disabled for fullscreen game");
        assert!(r[0].is_full_disable());
    }

    #[test]
    fn movie_mode_softens_but_does_not_disable() {
        let mut s = DisableState::new();
        s.start_movie(t0());
        let r = s.active(t0(), None, &[], false);
        assert_eq!(r[0].describe(), "Movie mode");
        assert!(!r[0].is_full_disable());
        s.stop_movie();
        assert!(s.active(t0(), None, &[], false).is_empty());
    }

    #[test]
    fn descriptions() {
        let until = t0();
        assert_eq!(
            DisableReason::Paused { until }.describe(),
            "Disabled for now"
        );
        assert_eq!(
            DisableReason::App { app: "x".into() }.describe(),
            "Disabled for x"
        );
    }
}
