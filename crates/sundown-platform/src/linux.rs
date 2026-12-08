//! Linux/BSD (X11): RandR CRTC gamma, EWMH active window, XScreenSaver idle.
//!
//! Wayland compositors do not offer a common gamma API; under a pure
//! Wayland session the backend reports `Unsupported` with guidance.

use crate::util;
use std::process::Command;
use sundown_core::disable::AppInfo;
use sundown_core::display::{BackendError, DisplayInfo, GammaBackend};
use sundown_core::ramp::GammaRamp;
use sundown_core::system::{ActivityMonitor, CursorWarmth, ForegroundApps, ThemeSwitcher};
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

fn connect() -> Result<(RustConnection, Window), BackendError> {
    if std::env::var_os("DISPLAY").is_none() {
        let hint = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            "Wayland sessions have no shared gamma API; use an X11 session or your desktop's night light"
        } else {
            "no X11 display (DISPLAY is not set)"
        };
        return Err(BackendError::Unsupported(hint.into()));
    }
    let (conn, screen) = x11rb::connect(None).map_err(|e| BackendError::Os(e.to_string()))?;
    let root = conn.setup().roots[screen].root;
    Ok((conn, root))
}

fn os<E: std::fmt::Display>(e: E) -> BackendError {
    BackendError::Os(e.to_string())
}

/// X11 RandR gamma, one ramp per active CRTC.
#[derive(Default)]
pub struct RandrGamma {
    conn: Option<(RustConnection, Window)>,
}

impl RandrGamma {
    fn conn(&mut self) -> Result<&(RustConnection, Window), BackendError> {
        if self.conn.is_none() {
            self.conn = Some(connect()?);
        }
        Ok(self.conn.as_ref().expect("connected"))
    }

    fn crtc(id: &str) -> Result<u32, BackendError> {
        id.parse().map_err(|_| BackendError::DisplayGone(id.into()))
    }
}

impl GammaBackend for RandrGamma {
    fn displays(&mut self) -> Result<Vec<DisplayInfo>, BackendError> {
        let result = (|| {
            let (conn, root) = self.conn()?;
            let res = conn
                .randr_get_screen_resources_current(*root)
                .map_err(os)?
                .reply()
                .map_err(os)?;
            let mut out = Vec::new();
            for crtc in res.crtcs {
                let info = conn
                    .randr_get_crtc_info(crtc, res.config_timestamp)
                    .map_err(os)?
                    .reply()
                    .map_err(os)?;
                let Some(&output) = info.outputs.first() else {
                    continue;
                };
                let name = conn
                    .randr_get_output_info(output, res.config_timestamp)
                    .map_err(os)?
                    .reply()
                    .map(|o| String::from_utf8_lossy(&o.name).into_owned())
                    .unwrap_or_else(|_| format!("CRTC {crtc}"));
                let size = conn
                    .randr_get_crtc_gamma_size(crtc)
                    .map_err(os)?
                    .reply()
                    .map_err(os)?
                    .size;
                out.push(DisplayInfo {
                    id: crtc.to_string(),
                    name,
                    ramp_size: usize::from(size),
                });
            }
            Ok(out)
        })();
        if result.is_err() {
            self.conn = None; // reconnect next time (X server restart)
        }
        result
    }

    fn get_ramp(&mut self, id: &str) -> Result<GammaRamp, BackendError> {
        let crtc = Self::crtc(id)?;
        let (conn, _) = self.conn()?;
        let g = conn
            .randr_get_crtc_gamma(crtc)
            .map_err(os)?
            .reply()
            .map_err(os)?;
        Ok(GammaRamp {
            red: g.red,
            green: g.green,
            blue: g.blue,
        })
    }

    fn set_ramp(&mut self, id: &str, ramp: &GammaRamp) -> Result<(), BackendError> {
        let crtc = Self::crtc(id)?;
        let (conn, _) = self.conn()?;
        conn.randr_set_crtc_gamma(crtc, &ramp.red, &ramp.green, &ramp.blue)
            .map_err(os)?
            .check()
            .map_err(os)?;
        conn.flush().map_err(os)
    }
}

pub fn gamma_backend() -> Box<dyn GammaBackend> {
    Box::new(RandrGamma::default())
}

fn atom(conn: &RustConnection, name: &str) -> Option<Atom> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|r| r.atom)
}

fn property_u32(
    conn: &RustConnection,
    window: Window,
    prop: Atom,
    kind: impl Into<Atom>,
) -> Option<Vec<u32>> {
    let reply = conn
        .get_property(false, window, prop, kind, 0, 1024)
        .ok()?
        .reply()
        .ok()?;
    Some(reply.value32()?.collect())
}

/// The active window's process (EWMH).
#[derive(Default)]
pub struct Foreground {
    conn: Option<(RustConnection, Window)>,
}

impl ForegroundApps for Foreground {
    fn foreground(&mut self) -> Option<AppInfo> {
        if self.conn.is_none() {
            self.conn = connect().ok();
        }
        let (conn, root) = self.conn.as_ref()?;
        let active = *property_u32(
            conn,
            *root,
            atom(conn, "_NET_ACTIVE_WINDOW")?,
            AtomEnum::WINDOW,
        )?
        .first()?;
        if active == 0 {
            return None;
        }
        let pid = property_u32(conn, active, atom(conn, "_NET_WM_PID")?, AtomEnum::CARDINAL)
            .and_then(|v| v.first().copied());
        let process = pid
            .and_then(|p| std::fs::read_to_string(format!("/proc/{p}/comm")).ok())
            .map(|s| s.trim().to_string());
        let class = conn
            .get_property(false, active, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| util::wm_class_label(&r.value));
        let fullscreen = match (
            atom(conn, "_NET_WM_STATE"),
            atom(conn, "_NET_WM_STATE_FULLSCREEN"),
        ) {
            (Some(state), Some(fs)) => {
                property_u32(conn, active, state, AtomEnum::ATOM).is_some_and(|v| v.contains(&fs))
            }
            _ => false,
        };
        let name = process.or_else(|| class.clone())?;
        util::app_info(&name, class.as_deref(), fullscreen)
    }
}

pub fn foreground() -> Box<dyn ForegroundApps> {
    Box::new(Foreground::default())
}

/// Idle time from the MIT-SCREEN-SAVER extension.
#[derive(Default)]
pub struct Activity {
    conn: Option<(RustConnection, Window)>,
}

impl ActivityMonitor for Activity {
    fn idle_seconds(&mut self) -> Option<u64> {
        if self.conn.is_none() {
            self.conn = connect().ok();
        }
        let (conn, root) = self.conn.as_ref()?;
        let info = conn.screensaver_query_info(*root).ok()?.reply().ok()?;
        Some(u64::from(info.ms_since_user_input) / 1000)
    }
}

pub fn activity() -> Box<dyn ActivityMonitor> {
    Box::new(Activity::default())
}

/// GNOME-style colour scheme via gsettings (also read by many other desktops).
pub struct Theme;

impl ThemeSwitcher for Theme {
    fn set_dark(&mut self, dark: bool) -> Result<(), String> {
        let scheme = if dark { "prefer-dark" } else { "default" };
        let status = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.interface", "color-scheme", scheme])
            .status()
            .map_err(|e| e.to_string())?;
        status
            .success()
            .then_some(())
            .ok_or_else(|| "gsettings failed".into())
    }
}

pub fn theme() -> Box<dyn ThemeSwitcher> {
    Box::new(Theme)
}

pub fn cursor() -> Box<dyn CursorWarmth> {
    // X11 hardware cursors pass through the CRTC gamma ramp.
    Box::new(sundown_core::system::NoCursor)
}

pub fn color_range_limited() -> bool {
    false
}

pub fn expand_color_range() -> Result<(), String> {
    Err("X11 does not limit the colour range".into())
}
