//! Gamma ramps: per-channel lookup tables written to the display hardware.

use crate::color::{whitepoint, NEUTRAL_KELVIN};
use serde::{Deserialize, Serialize};

/// Dimmest brightness Sundown will apply, so the screen never goes black.
pub const MIN_BRIGHTNESS: f64 = 0.1;

/// A transform applied on top of the colour temperature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ColorEffect {
    #[default]
    None,
    /// Inverted red-on-black, for very dark rooms.
    Darkroom,
}

/// What the screen should look like.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub kelvin: f64,
    pub brightness: f64,
    pub effect: ColorEffect,
}

impl Look {
    /// The look that leaves the display untouched.
    pub const NEUTRAL: Look = Look {
        kelvin: NEUTRAL_KELVIN as f64,
        brightness: 1.0,
        effect: ColorEffect::None,
    };

    pub fn new(kelvin: f64, brightness: f64, effect: ColorEffect) -> Self {
        Look {
            kelvin,
            brightness,
            effect,
        }
    }

    fn clamped_brightness(&self) -> f64 {
        if self.brightness.is_nan() {
            1.0
        } else {
            self.brightness.clamp(MIN_BRIGHTNESS, 1.0)
        }
    }
}

/// A gamma ramp with one 16-bit table per channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GammaRamp {
    pub red: Vec<u16>,
    pub green: Vec<u16>,
    pub blue: Vec<u16>,
}

fn identity_channel(size: usize) -> Vec<u16> {
    if size <= 1 {
        return vec![u16::MAX; size];
    }
    let last = (size - 1) as f64;
    (0..size)
        .map(|i| ((i as f64 / last) * 65535.0).round() as u16)
        .collect()
}

fn scale(channel: &[u16], factor: f64) -> Vec<u16> {
    channel
        .iter()
        .map(|&v| (f64::from(v) * factor).round().clamp(0.0, 65535.0) as u16)
        .collect()
}

impl GammaRamp {
    /// A linear (no-op) ramp of `size` entries per channel.
    pub fn identity(size: usize) -> Self {
        let ch = identity_channel(size);
        GammaRamp {
            red: ch.clone(),
            green: ch.clone(),
            blue: ch,
        }
    }

    /// Entries per channel (0 if the channels disagree).
    pub fn size(&self) -> usize {
        let n = self.red.len();
        if self.green.len() == n && self.blue.len() == n {
            n
        } else {
            0
        }
    }

    /// All channels have the same, non-zero length.
    pub fn is_valid(&self) -> bool {
        self.size() > 0
    }

    fn channels(&self) -> [&[u16]; 3] {
        [&self.red, &self.green, &self.blue]
    }

    /// Largest per-entry difference from `other`, as a fraction of full scale.
    /// Ramps of different sizes are maximally different (1.0).
    pub fn deviation_from(&self, other: &GammaRamp) -> f64 {
        if self.size() != other.size() || !self.is_valid() {
            return 1.0;
        }
        let mut max = 0u16;
        for (a, b) in self.channels().iter().zip(other.channels()) {
            for (x, y) in a.iter().zip(b) {
                max = max.max(x.abs_diff(*y));
            }
        }
        f64::from(max) / 65535.0
    }

    /// Blends from `self` (t = 0) to `target` (t = 1).
    pub fn mix(&self, target: &GammaRamp, t: f64) -> GammaRamp {
        let t = t.clamp(0.0, 1.0);
        let blend = |a: &[u16], b: &[u16]| -> Vec<u16> {
            a.iter()
                .zip(b)
                .map(|(&x, &y)| {
                    let v = f64::from(x) + (f64::from(y) - f64::from(x)) * t;
                    v.round().clamp(0.0, 65535.0) as u16
                })
                .collect()
        };
        GammaRamp {
            red: blend(&self.red, &target.red),
            green: blend(&self.green, &target.green),
            blue: blend(&self.blue, &target.blue),
        }
    }

    /// Heuristic: does this ramp look like a colour tint (ours or another
    /// app's) rather than a display calibration? Calibrations differ between
    /// channels by a few percent; tints remove a large share of one channel.
    pub fn looks_tinted(&self) -> bool {
        if !self.is_valid() {
            return false;
        }
        let tops: Vec<f64> = self
            .channels()
            .iter()
            .map(|c| f64::from(*c.last().expect("valid ramp is non-empty")))
            .collect();
        let max = tops.iter().cloned().fold(0.0, f64::max);
        let min = tops.iter().cloned().fold(f64::INFINITY, f64::min);
        max < 65535.0 * 0.5 || (max - min) / max > 0.12
    }
}

/// Builds the ramp for `look` on top of the display's original (`base`) ramp.
pub fn build_ramp(base: &GammaRamp, look: &Look) -> GammaRamp {
    let size = base.size();
    let identity = GammaRamp::identity(size);
    let b = look.clamped_brightness();
    match look.effect {
        ColorEffect::None => {
            let w = whitepoint(look.kelvin);
            GammaRamp {
                red: scale(&identity.red, w.r * b),
                green: scale(&identity.green, w.g * b),
                blue: scale(&identity.blue, w.b * b),
            }
        }
        ColorEffect::Darkroom => {
            let mut red = scale(&identity.red, b);
            red.reverse();
            GammaRamp {
                red,
                green: vec![0; size],
                blue: vec![0; size],
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_spans_full_range() {
        let r = GammaRamp::identity(256);
        assert_eq!(r.size(), 256);
        assert_eq!(r.red[0], 0);
        assert_eq!(r.red[255], 65535);
        assert!(r.red.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(GammaRamp::identity(1).red, vec![65535]);
        assert_eq!(GammaRamp::identity(0).size(), 0);
    }

    #[test]
    fn validity() {
        let mut r = GammaRamp::identity(4);
        assert!(r.is_valid());
        r.blue.pop();
        assert!(!r.is_valid());
        assert!(!r.looks_tinted());
    }

    #[test]
    fn neutral_look_is_identity() {
        let base = GammaRamp::identity(256);
        assert_eq!(build_ramp(&base, &Look::NEUTRAL), base);
    }

    #[test]
    fn warm_look_cuts_blue() {
        let base = GammaRamp::identity(256);
        let r = build_ramp(&base, &Look::new(2700.0, 1.0, ColorEffect::None));
        assert_eq!(r.red[255], 65535);
        assert!(r.blue[255] < r.green[255]);
        assert!(r.blue[255] < 40000);
    }

    #[test]
    fn brightness_scales_and_clamps() {
        let base = GammaRamp::identity(256);
        let half = build_ramp(&base, &Look::new(6500.0, 0.5, ColorEffect::None));
        assert_eq!(half.red[255], 32768);
        let floor = build_ramp(&base, &Look::new(6500.0, 0.0, ColorEffect::None));
        assert_eq!(floor.red[255], (65535.0 * MIN_BRIGHTNESS).round() as u16);
        let nan = build_ramp(&base, &Look::new(6500.0, f64::NAN, ColorEffect::None));
        assert_eq!(nan, base);
    }

    #[test]
    fn darkroom_inverts_red_and_blanks_others() {
        let base = GammaRamp::identity(256);
        let r = build_ramp(&base, &Look::new(6500.0, 1.0, ColorEffect::Darkroom));
        assert_eq!(r.red[0], 65535);
        assert_eq!(r.red[255], 0);
        assert!(r.green.iter().chain(&r.blue).all(|&v| v == 0));
    }

    #[test]
    fn deviation_and_mix() {
        let a = GammaRamp::identity(256);
        let b = build_ramp(&a, &Look::new(1000.0, 1.0, ColorEffect::None));
        let d = b.deviation_from(&a);
        assert!(d > 0.9, "{d}");
        assert_eq!(a.deviation_from(&a), 0.0);
        assert_eq!(a.deviation_from(&GammaRamp::identity(8)), 1.0);
        let half = a.mix(&b, 0.5);
        assert!((half.deviation_from(&a) - d / 2.0).abs() < 0.001);
        assert_eq!(a.mix(&b, 0.0), a);
        assert_eq!(a.mix(&b, 2.0), b);
    }

    #[test]
    fn tint_detection() {
        let id = GammaRamp::identity(256);
        assert!(!id.looks_tinted());
        let warm = build_ramp(&id, &Look::new(3400.0, 1.0, ColorEffect::None));
        assert!(warm.looks_tinted());
        let dim = build_ramp(&id, &Look::new(6500.0, 0.3, ColorEffect::None));
        assert!(dim.looks_tinted());
        // A typical calibration: blue 4 % lower at the top.
        let mut cal = id.clone();
        cal.blue = scale(&cal.blue, 0.96);
        assert!(!cal.looks_tinted());
    }

    #[test]
    fn look_serde() {
        let json = serde_json::to_string(&Look::NEUTRAL).unwrap();
        assert!(json.contains("\"effect\":\"none\""));
    }
}
