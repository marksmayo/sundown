//! Pure helpers shared by the OS backends.

use sundown_core::disable::AppInfo;
use sundown_core::ramp::GammaRamp;

/// Resamples a channel to `size` entries with linear interpolation.
pub fn resample(channel: &[u16], size: usize) -> Vec<u16> {
    match (channel.len(), size) {
        (_, 0) => Vec::new(),
        (0, n) => GammaRamp::identity(n).red,
        (1, n) => vec![channel[0]; n],
        (len, n) if len == n => channel.to_vec(),
        (len, n) => (0..n)
            .map(|i| {
                let pos = if n == 1 {
                    0.0
                } else {
                    i as f64 * (len - 1) as f64 / (n - 1) as f64
                };
                let lo = pos.floor() as usize;
                let hi = (lo + 1).min(len - 1);
                let t = pos - lo as f64;
                (f64::from(channel[lo]) * (1.0 - t) + f64::from(channel[hi]) * t).round() as u16
            })
            .collect(),
    }
}

/// Resamples every channel of a ramp.
pub fn resample_ramp(ramp: &GammaRamp, size: usize) -> GammaRamp {
    GammaRamp {
        red: resample(&ramp.red, size),
        green: resample(&ramp.green, size),
        blue: resample(&ramp.blue, size),
    }
}

/// 16-bit ramp entry to a 0–1 float (macOS transfer tables).
pub fn to_unit(v: u16) -> f32 {
    f32::from(v) / 65535.0
}

/// 0–1 float to a 16-bit ramp entry.
pub fn from_unit(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

/// Packs a ramp into the 3×256 layout used by `SetDeviceGammaRamp`.
pub fn pack_256(ramp: &GammaRamp) -> [u16; 768] {
    let r = resample_ramp(ramp, 256);
    let mut out = [0u16; 768];
    out[..256].copy_from_slice(&r.red);
    out[256..512].copy_from_slice(&r.green);
    out[512..].copy_from_slice(&r.blue);
    out
}

/// Unpacks the 3×256 layout.
pub fn unpack_256(data: &[u16; 768]) -> GammaRamp {
    GammaRamp {
        red: data[..256].to_vec(),
        green: data[256..512].to_vec(),
        blue: data[512..].to_vec(),
    }
}

/// A window covering a whole monitor counts as fullscreen.
pub fn is_fullscreen(window: (i32, i32, i32, i32), monitor: (i32, i32, i32, i32)) -> bool {
    let (wl, wt, wr, wb) = window;
    let (ml, mt, mr, mb) = monitor;
    mr > ml && mb > mt && wl <= ml && wt <= mt && wr >= mr && wb >= mb
}

/// Apps that are part of the desktop shell and never "in front" for
/// exclusion purposes.
pub fn is_shell(name: &str) -> bool {
    matches!(
        name,
        "explorer"
            | "dwm"
            | "searchhost"
            | "shellexperiencehost"
            | "startmenuexperiencehost"
            | "lockapp"
            | "dock"
            | "finder"
            | "windowserver"
            | "gnome-shell"
            | "plasmashell"
    )
}

/// Builds an `AppInfo`, ignoring shell processes.
pub fn app_info(process: &str, label: Option<&str>, fullscreen: bool) -> Option<AppInfo> {
    let info = AppInfo::new(process, fullscreen);
    if info.name.is_empty() || is_shell(&info.name) {
        return None;
    }
    Some(match label {
        Some(l) => info.with_label(l),
        None => info,
    })
}

/// The value of `WM_CLASS` is two NUL-separated strings (instance, class);
/// the class is the friendlier name.
pub fn wm_class_label(raw: &[u8]) -> Option<String> {
    let parts: Vec<&[u8]> = raw.split(|b| *b == 0).filter(|p| !p.is_empty()).collect();
    parts
        .get(1)
        .or_else(|| parts.first())
        .and_then(|p| std::str::from_utf8(p).ok())
        .map(str::to_string)
}

/// Windows registry `REG_DWORD` for an expanded gamma range.
pub const GDI_GAMMA_RANGE_EXPANDED: u32 = 256;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_cases() {
        let id = GammaRamp::identity(1024);
        let r = resample(&id.red, 256);
        assert_eq!(r.len(), 256);
        assert_eq!((r[0], r[255]), (0, 65535));
        assert!(r.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(resample(&[1, 2, 3], 3), vec![1, 2, 3]);
        assert_eq!(resample(&[7], 3), vec![7, 7, 7]);
        assert_eq!(resample(&[], 2), vec![0, 65535]);
        assert!(resample(&[1, 2], 0).is_empty());
        assert_eq!(resample(&[0, 65535], 1), vec![0]);
        assert_eq!(resample(&[0, 100], 3), vec![0, 50, 100]);
    }

    #[test]
    fn ramp_pack_round_trip() {
        let ramp = GammaRamp::identity(256);
        assert_eq!(unpack_256(&pack_256(&ramp)), ramp);
        assert_eq!(
            resample_ramp(&GammaRamp::identity(1024), 256),
            GammaRamp::identity(256)
        );
    }

    #[test]
    fn unit_conversion() {
        assert_eq!(from_unit(to_unit(65535)), 65535);
        assert_eq!(from_unit(to_unit(12345)), 12345);
        assert_eq!(from_unit(2.0), 65535);
        assert_eq!(from_unit(-1.0), 0);
    }

    #[test]
    fn fullscreen_detection() {
        let monitor = (0, 0, 1920, 1080);
        assert!(is_fullscreen((0, 0, 1920, 1080), monitor));
        assert!(is_fullscreen((-8, -8, 1928, 1088), monitor));
        assert!(!is_fullscreen((0, 0, 1920, 1040), monitor));
        assert!(!is_fullscreen((0, 0, 0, 0), (0, 0, 0, 0)));
    }

    #[test]
    fn shell_and_app_info() {
        assert!(app_info("explorer.exe", None, true).is_none());
        assert!(app_info("", None, false).is_none());
        let a = app_info(r"C:\x\Resolve.exe", Some("DaVinci Resolve"), true).unwrap();
        assert_eq!(
            (a.name.as_str(), a.label.as_str(), a.fullscreen),
            ("resolve", "DaVinci Resolve", true)
        );
        assert_eq!(app_info("blender", None, false).unwrap().label, "blender");
    }

    #[test]
    fn wm_class() {
        assert_eq!(
            wm_class_label(b"blender\0Blender\0").as_deref(),
            Some("Blender")
        );
        assert_eq!(wm_class_label(b"solo\0").as_deref(), Some("solo"));
        assert_eq!(wm_class_label(b""), None);
        assert_eq!(GDI_GAMMA_RANGE_EXPANDED, 256);
    }
}
