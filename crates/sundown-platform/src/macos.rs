//! macOS: CoreGraphics display transfer tables, front window, idle time.

use crate::util;
use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use std::process::Command;
use sundown_core::disable::AppInfo;
use sundown_core::display::{BackendError, DisplayInfo, GammaBackend};
use sundown_core::ramp::GammaRamp;
use sundown_core::system::{ActivityMonitor, CursorWarmth, ForegroundApps, ThemeSwitcher};

type DisplayId = u32;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGGetOnlineDisplayList(max: u32, displays: *mut DisplayId, count: *mut u32) -> i32;
    fn CGDisplayGammaTableCapacity(display: DisplayId) -> u32;
    fn CGDisplayIsBuiltin(display: DisplayId) -> u32;
    fn CGDisplayBounds(display: DisplayId) -> CGRect;
    fn CGMainDisplayID() -> DisplayId;
    fn CGGetDisplayTransferByTable(
        display: DisplayId,
        capacity: u32,
        red: *mut f32,
        green: *mut f32,
        blue: *mut f32,
        count: *mut u32,
    ) -> i32;
    fn CGSetDisplayTransferByTable(
        display: DisplayId,
        size: u32,
        red: *const f32,
        green: *const f32,
        blue: *const f32,
    ) -> i32;
    fn CGDisplayRestoreColorSyncSettings();
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFArrayRef;
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
}

fn parse_id(id: &str) -> Result<DisplayId, BackendError> {
    id.parse().map_err(|_| BackendError::DisplayGone(id.into()))
}

fn capacity(display: DisplayId) -> usize {
    // SAFETY: plain query on a display id.
    (unsafe { CGDisplayGammaTableCapacity(display) } as usize).max(2)
}

/// CoreGraphics transfer tables.
pub struct QuartzGamma;

impl GammaBackend for QuartzGamma {
    fn displays(&mut self) -> Result<Vec<DisplayInfo>, BackendError> {
        let mut ids = [0u32; 16];
        let mut count = 0u32;
        // SAFETY: `ids` holds 16 entries, as declared.
        let rc = unsafe { CGGetOnlineDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
        if rc != 0 {
            return Err(BackendError::Os(format!(
                "CGGetOnlineDisplayList error {rc}"
            )));
        }
        Ok(ids[..count as usize]
            .iter()
            .map(|&d| {
                // SAFETY: plain query on a display id.
                let builtin = unsafe { CGDisplayIsBuiltin(d) } != 0;
                DisplayInfo {
                    id: d.to_string(),
                    name: if builtin {
                        "Built-in display".into()
                    } else {
                        format!("Display {d}")
                    },
                    ramp_size: capacity(d),
                }
            })
            .collect())
    }

    fn get_ramp(&mut self, id: &str) -> Result<GammaRamp, BackendError> {
        let d = parse_id(id)?;
        let cap = capacity(d);
        let (mut r, mut g, mut b) = (vec![0f32; cap], vec![0f32; cap], vec![0f32; cap]);
        let mut n = 0u32;
        // SAFETY: each buffer holds `cap` floats, as declared to the call.
        let rc = unsafe {
            CGGetDisplayTransferByTable(
                d,
                cap as u32,
                r.as_mut_ptr(),
                g.as_mut_ptr(),
                b.as_mut_ptr(),
                &mut n,
            )
        };
        if rc != 0 {
            return Err(BackendError::Os(format!(
                "CGGetDisplayTransferByTable error {rc}"
            )));
        }
        let n = (n as usize).min(cap);
        let conv = |v: &[f32]| {
            util::resample(
                &v[..n]
                    .iter()
                    .map(|x| util::from_unit(*x))
                    .collect::<Vec<_>>(),
                cap,
            )
        };
        Ok(GammaRamp {
            red: conv(&r),
            green: conv(&g),
            blue: conv(&b),
        })
    }

    fn set_ramp(&mut self, id: &str, ramp: &GammaRamp) -> Result<(), BackendError> {
        let d = parse_id(id)?;
        let conv = |c: &[u16]| c.iter().map(|v| util::to_unit(*v)).collect::<Vec<f32>>();
        let (r, g, b) = (conv(&ramp.red), conv(&ramp.green), conv(&ramp.blue));
        // SAFETY: all three tables hold `ramp.size()` floats.
        let rc = unsafe {
            CGSetDisplayTransferByTable(d, ramp.size() as u32, r.as_ptr(), g.as_ptr(), b.as_ptr())
        };
        if rc != 0 {
            return Err(BackendError::Os(format!(
                "CGSetDisplayTransferByTable error {rc}"
            )));
        }
        Ok(())
    }

    fn restore_system(&mut self) -> Result<(), BackendError> {
        // SAFETY: no arguments; restores ColorSync's profile-based tables.
        unsafe { CGDisplayRestoreColorSyncSettings() };
        Ok(())
    }
}

pub fn gamma_backend() -> Box<dyn GammaBackend> {
    Box::new(QuartzGamma)
}

fn dict_number(dict: &CFDictionary<CFString, CFType>, key: &str) -> Option<f64> {
    dict.find(CFString::new(key))?
        .downcast::<CFNumber>()?
        .to_f64()
}

/// The frontmost normal-layer window's owner.
pub struct Foreground;

impl ForegroundApps for Foreground {
    fn foreground(&mut self) -> Option<AppInfo> {
        const ON_SCREEN_ONLY: u32 = 1;
        const EXCLUDE_DESKTOP: u32 = 16;
        // SAFETY: returns a +1 CFArray (or null), wrapped under the create rule.
        let raw = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0) };
        if raw.is_null() {
            return None;
        }
        // SAFETY: `raw` is a non-null CFArray we own.
        let windows: CFArray<CFDictionary<CFString, CFType>> =
            unsafe { CFArray::wrap_under_create_rule(raw) };
        // SAFETY: plain queries.
        let screen = unsafe { CGDisplayBounds(CGMainDisplayID()) };
        for w in windows.iter() {
            if dict_number(&w, "kCGWindowLayer") != Some(0.0) {
                continue;
            }
            let owner = w
                .find(CFString::new("kCGWindowOwnerName"))
                .and_then(|v| v.downcast::<CFString>())
                .map(|s| s.to_string())?;
            let bounds = w
                .find(CFString::new("kCGWindowBounds"))
                .and_then(|v| v.downcast::<CFDictionary>())
                .map(|b| {
                    // SAFETY: kCGWindowBounds is a CFDictionary of CFString → CFNumber.
                    let b: CFDictionary<CFString, CFType> =
                        unsafe { CFDictionary::wrap_under_get_rule(b.as_concrete_TypeRef()) };
                    (
                        dict_number(&b, "Width").unwrap_or(0.0),
                        dict_number(&b, "Height").unwrap_or(0.0),
                    )
                })
                .unwrap_or((0.0, 0.0));
            let fullscreen = bounds.0 >= screen.size.width && bounds.1 >= screen.size.height;
            return util::app_info(&owner, Some(&owner), fullscreen);
        }
        None
    }
}

pub fn foreground() -> Box<dyn ForegroundApps> {
    Box::new(Foreground)
}

/// Idle time from the HID event source.
pub struct Activity;

impl ActivityMonitor for Activity {
    fn idle_seconds(&mut self) -> Option<u64> {
        const HID_SYSTEM_STATE: i32 = 1;
        const ANY_INPUT: u32 = u32::MAX;
        // SAFETY: plain query.
        let s = unsafe { CGEventSourceSecondsSinceLastEventType(HID_SYSTEM_STATE, ANY_INPUT) };
        s.is_finite().then_some(s.max(0.0) as u64)
    }
}

pub fn activity() -> Box<dyn ActivityMonitor> {
    Box::new(Activity)
}

/// System appearance via AppleScript.
pub struct Theme;

impl ThemeSwitcher for Theme {
    fn set_dark(&mut self, dark: bool) -> Result<(), String> {
        let script = format!(
            "tell application \"System Events\" to tell appearance preferences to set dark mode to {dark}"
        );
        let status = Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|e| e.to_string())?;
        status
            .success()
            .then_some(())
            .ok_or_else(|| "osascript failed".into())
    }
}

pub fn theme() -> Box<dyn ThemeSwitcher> {
    Box::new(Theme)
}

pub fn cursor() -> Box<dyn CursorWarmth> {
    // The macOS cursor is drawn through the same transfer tables.
    Box::new(sundown_core::system::NoCursor)
}

pub fn color_range_limited() -> bool {
    false
}

pub fn expand_color_range() -> Result<(), String> {
    Err("macOS does not limit the colour range".into())
}
