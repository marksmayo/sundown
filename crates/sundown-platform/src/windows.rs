//! Windows: GDI device gamma ramps, foreground window, idle time, theme.

use crate::util;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::process::Command;
use sundown_core::disable::AppInfo;
use sundown_core::display::{BackendError, DisplayInfo, GammaBackend};
use sundown_core::ramp::GammaRamp;
use sundown_core::system::{ActivityMonitor, CursorWarmth, ForegroundApps, ThemeSwitcher};
use windows_sys::Win32::Foundation::{CloseHandle, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateDCW, DISPLAY_DEVICEW, DeleteDC, EnumDisplayDevicesW, GetMonitorInfoW, HDC,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect, GetWindowThreadProcessId,
    SPI_SETMOUSETRAILS, SPIF_SENDCHANGE, SW_HIDE, SystemParametersInfoW,
};

// Declared here rather than via windows-sys to keep the feature list small.
#[link(name = "gdi32")]
unsafe extern "system" {
    fn GetDeviceGammaRamp(hdc: HDC, ramp: *mut core::ffi::c_void) -> i32;
    fn SetDeviceGammaRamp(hdc: HDC, ramp: *const core::ffi::c_void) -> i32;
}

const DISPLAY_DEVICE_ATTACHED_TO_DESKTOP: u32 = 0x1;

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(Some(0))
        .collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    OsString::from_wide(&buf[..end])
        .to_string_lossy()
        .into_owned()
}

/// A device context for one display, deleted on drop.
struct DisplayDc(HDC);

impl DisplayDc {
    fn open(device: &str) -> Result<Self, BackendError> {
        let name = wide(device);
        // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the call.
        let hdc = unsafe {
            CreateDCW(
                std::ptr::null(),
                name.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if hdc.is_null() {
            Err(BackendError::DisplayGone(device.into()))
        } else {
            Ok(DisplayDc(hdc))
        }
    }
}

impl Drop for DisplayDc {
    fn drop(&mut self) {
        // SAFETY: the DC was created by CreateDCW and is deleted once.
        unsafe { DeleteDC(self.0) };
    }
}

/// GDI gamma ramps (256 entries per channel) on every attached display.
pub struct GdiGamma;

impl GammaBackend for GdiGamma {
    fn displays(&mut self) -> Result<Vec<DisplayInfo>, BackendError> {
        let mut out = Vec::new();
        for i in 0u32.. {
            // SAFETY: DISPLAY_DEVICEW is plain data; cb is set as the API requires.
            let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
            dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
            // SAFETY: `dd` is a valid, sized out-parameter.
            if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut dd, 0) } == 0 {
                break;
            }
            if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
                continue;
            }
            let id = from_wide(&dd.DeviceName);
            let mut name = from_wide(&dd.DeviceString);
            // SAFETY: as above; the monitor attached to this adapter output.
            let mut monitor: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
            monitor.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
            if unsafe { EnumDisplayDevicesW(dd.DeviceName.as_ptr(), 0, &mut monitor, 0) } != 0 {
                let m = from_wide(&monitor.DeviceString);
                if !m.is_empty() {
                    name = m;
                }
            }
            out.push(DisplayInfo {
                id,
                name,
                ramp_size: 256,
            });
        }
        if out.is_empty() {
            return Err(BackendError::Unsupported(
                "no displays attached to the desktop".into(),
            ));
        }
        Ok(out)
    }

    fn get_ramp(&mut self, id: &str) -> Result<GammaRamp, BackendError> {
        let dc = DisplayDc::open(id)?;
        let mut data = [0u16; 768];
        // SAFETY: `data` is the 3×256 WORD array GetDeviceGammaRamp expects.
        if unsafe { GetDeviceGammaRamp(dc.0, data.as_mut_ptr().cast()) } == 0 {
            return Err(BackendError::Os("GetDeviceGammaRamp failed".into()));
        }
        Ok(util::unpack_256(&data))
    }

    fn set_ramp(&mut self, id: &str, ramp: &GammaRamp) -> Result<(), BackendError> {
        let dc = DisplayDc::open(id)?;
        let data = util::pack_256(ramp);
        // SAFETY: `data` is the 3×256 WORD array SetDeviceGammaRamp expects.
        // A FALSE result almost always means the ramp is outside the range
        // Windows allows (see docs/BUGS.md B01).
        if unsafe { SetDeviceGammaRamp(dc.0, data.as_ptr().cast()) } == 0 {
            return Err(BackendError::Rejected);
        }
        Ok(())
    }
}

pub fn gamma_backend() -> Box<dyn GammaBackend> {
    Box::new(GdiGamma)
}

/// The foreground window's process.
pub struct Foreground;

impl ForegroundApps for Foreground {
    fn foreground(&mut self) -> Option<AppInfo> {
        // SAFETY: plain Win32 queries; every handle is checked and closed.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() || hwnd == GetDesktopWindow() || hwnd == GetShellWindow() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok =
                QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
            CloseHandle(process);
            if ok == 0 {
                return None;
            }
            let path = from_wide(&buf[..len as usize]);

            let mut rect: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut rect);
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            let fullscreen = GetMonitorInfoW(monitor, &mut info) != 0
                && util::is_fullscreen(
                    (rect.left, rect.top, rect.right, rect.bottom),
                    (
                        info.rcMonitor.left,
                        info.rcMonitor.top,
                        info.rcMonitor.right,
                        info.rcMonitor.bottom,
                    ),
                );
            util::app_info(&path, None, fullscreen)
        }
    }
}

pub fn foreground() -> Box<dyn ForegroundApps> {
    Box::new(Foreground)
}

/// Idle time from `GetLastInputInfo`.
pub struct Activity;

impl ActivityMonitor for Activity {
    fn idle_seconds(&mut self) -> Option<u64> {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: `info` is a valid, sized out-parameter.
        if unsafe { GetLastInputInfo(&mut info) } == 0 {
            return None;
        }
        // SAFETY: no arguments.
        let now = unsafe { GetTickCount() };
        Some(u64::from(now.wrapping_sub(info.dwTime)) / 1000)
    }
}

pub fn activity() -> Box<dyn ActivityMonitor> {
    Box::new(Activity)
}

/// Light/dark app theme via the Personalize registry key.
pub struct Theme;

impl ThemeSwitcher for Theme {
    fn set_dark(&mut self, dark: bool) -> Result<(), String> {
        let value = if dark { "0" } else { "1" };
        for name in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
            let status = Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                    "/v",
                    name,
                    "/t",
                    "REG_DWORD",
                    "/d",
                    value,
                    "/f",
                ])
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err(format!("reg add {name} failed"));
            }
        }
        Ok(())
    }
}

pub fn theme() -> Box<dyn ThemeSwitcher> {
    Box::new(Theme)
}

/// Software cursor: Windows draws a software cursor (which the gamma ramp
/// tints) while "mouse trails" is set to -1.
pub struct Cursor;

impl CursorWarmth for Cursor {
    fn set_software_cursor(&mut self, on: bool) -> Result<(), String> {
        let trails: i32 = if on { -1 } else { 0 };
        // SAFETY: SPI_SETMOUSETRAILS takes its value in uiParam; no buffers.
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_SETMOUSETRAILS,
                trails as u32,
                std::ptr::null_mut(),
                SPIF_SENDCHANGE,
            )
        };
        if ok == 0 {
            Err("SystemParametersInfo(SPI_SETMOUSETRAILS) failed".into())
        } else {
            Ok(())
        }
    }
}

pub fn cursor() -> Box<dyn CursorWarmth> {
    Box::new(Cursor)
}

const ICM_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM";

fn read_dword(
    root: windows_sys::Win32::System::Registry::HKEY,
    key: &str,
    value: &str,
) -> Option<u32> {
    let (k, v) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: strings are NUL-terminated; `data`/`size` are valid out-parameters.
    let rc = unsafe {
        RegGetValueW(
            root,
            k.as_ptr(),
            v.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    (rc == 0).then_some(data)
}

pub fn color_range_limited() -> bool {
    read_dword(HKEY_LOCAL_MACHINE, ICM_KEY, "GdiIcmGammaRange")
        != Some(util::GDI_GAMMA_RANGE_EXPANDED)
}

pub fn expand_color_range() -> Result<(), String> {
    let params = format!(
        r#"add "HKLM\{ICM_KEY}" /v GdiIcmGammaRange /t REG_DWORD /d {} /f"#,
        util::GDI_GAMMA_RANGE_EXPANDED
    );
    let (verb, file, params) = (wide("runas"), wide("reg.exe"), wide(&params));
    // SAFETY: all strings are NUL-terminated and outlive the call. "runas"
    // shows the UAC prompt; the user decides.
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_HIDE,
        )
    };
    if rc as isize > 32 {
        Ok(())
    } else {
        Err("administrator approval was not given".into())
    }
}
