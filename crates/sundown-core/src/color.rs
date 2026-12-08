//! Colour temperature → RGB whitepoint.
//!
//! The whitepoint table is computed (not copied) by integrating Planck's law
//! against analytic fits of the CIE 1931 colour-matching functions (Wyman,
//! Sloan & Shirley 2013), converting XYZ to linear sRGB, normalising so that
//! 6500 K is exactly neutral, and scaling so the brightest channel is 1.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::OnceLock;

/// Warmest supported colour temperature.
pub const MIN_KELVIN: u32 = 1000;
/// Coolest supported colour temperature.
pub const MAX_KELVIN: u32 = 10_000;
/// Colour temperature that leaves the display unchanged.
pub const NEUTRAL_KELVIN: u32 = 6500;

const TABLE_STEP: u32 = 100;
const TABLE_LEN: usize = ((MAX_KELVIN - MIN_KELVIN) / TABLE_STEP) as usize + 1;

/// A colour temperature in kelvin, always within `MIN_KELVIN..=MAX_KELVIN`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "u32", into = "u32")]
pub struct Kelvin(u32);

impl Kelvin {
    /// The neutral (no change) temperature.
    pub const NEUTRAL: Kelvin = Kelvin(NEUTRAL_KELVIN);

    /// Creates a temperature, clamping it into the supported range.
    pub const fn new(k: u32) -> Self {
        let k = if k < MIN_KELVIN {
            MIN_KELVIN
        } else if k > MAX_KELVIN {
            MAX_KELVIN
        } else {
            k
        };
        Kelvin(k)
    }

    /// Creates a temperature from a fractional value, rounding and clamping.
    pub fn from_f64(k: f64) -> Self {
        if k.is_nan() {
            return Kelvin::NEUTRAL;
        }
        Kelvin::new(k.round().clamp(0.0, u32::MAX as f64) as u32)
    }

    /// The value in kelvin.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The value as `f64`.
    pub fn as_f64(self) -> f64 {
        f64::from(self.0)
    }
}

impl From<u32> for Kelvin {
    fn from(k: u32) -> Self {
        Kelvin::new(k)
    }
}

impl From<Kelvin> for u32 {
    fn from(k: Kelvin) -> Self {
        k.0
    }
}

impl fmt::Display for Kelvin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}K", self.0)
    }
}

/// A friendly name for a colour temperature, e.g. "Crisp Daylight".
pub fn describe(kelvin: u32) -> &'static str {
    match kelvin {
        6000.. => "Crisp Daylight",
        5000..=5999 => "Sunlight",
        4000..=4999 => "Soft White",
        3000..=3999 => "Sunset",
        2400..=2999 => "Incandescent",
        1700..=2399 => "Candle",
        _ => "Ember",
    }
}

/// Converts kelvin to mireds (micro reciprocal degrees).
pub fn to_mired(kelvin: f64) -> f64 {
    1.0e6 / kelvin
}

/// Converts mireds to kelvin.
pub fn from_mired(mired: f64) -> f64 {
    1.0e6 / mired
}

/// Interpolates between two temperatures in mired space, which is
/// perceptually more even than interpolating kelvin directly.
/// `t = 0` returns `a`, `t = 1` returns `b`.
pub fn lerp_mired(a: f64, b: f64, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let (ma, mb) = (to_mired(a), to_mired(b));
    from_mired(ma + (mb - ma) * t)
}

/// Linear RGB multipliers in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Rgb {
    pub const WHITE: Rgb = Rgb {
        r: 1.0,
        g: 1.0,
        b: 1.0,
    };

    fn lerp(self, other: Rgb, t: f64) -> Rgb {
        Rgb {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
        }
    }

    /// Hex colour string (`#rrggbb`) for UI swatches.
    pub fn to_hex(self) -> String {
        let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", c(self.r), c(self.g), c(self.b))
    }
}

/// Piecewise Gaussian used by the analytic CMF fits.
pub(crate) fn piecewise_gaussian(x: f64, mu: f64, sigma_low: f64, sigma_high: f64) -> f64 {
    let sigma = if x < mu { sigma_low } else { sigma_high };
    let t = (x - mu) / sigma;
    (-0.5 * t * t).exp()
}

/// CIE 1931 colour-matching functions (analytic multi-lobe fit), λ in nm.
pub(crate) fn cie_xyz(nm: f64) -> (f64, f64, f64) {
    let x = 1.056 * piecewise_gaussian(nm, 599.8, 37.9, 31.0)
        + 0.362 * piecewise_gaussian(nm, 442.0, 16.0, 26.7)
        - 0.065 * piecewise_gaussian(nm, 501.1, 20.4, 26.2);
    let y = 0.821 * piecewise_gaussian(nm, 568.8, 46.9, 40.5)
        + 0.286 * piecewise_gaussian(nm, 530.9, 16.3, 31.1);
    let z = 1.217 * piecewise_gaussian(nm, 437.0, 11.8, 36.0)
        + 0.681 * piecewise_gaussian(nm, 459.0, 26.0, 13.8);
    (x, y, z)
}

/// Relative spectral radiance of a blackbody (Planck's law, unscaled).
pub(crate) fn planck(nm: f64, kelvin: f64) -> f64 {
    const C2: f64 = 1.438_776_877e-2; // second radiation constant, m·K
    let lambda = nm * 1e-9;
    1.0 / (lambda.powi(5) * ((C2 / (lambda * kelvin)).exp() - 1.0))
}

/// Visible wavelengths sampled for spectral integration (380–780 nm, 5 nm).
pub(crate) fn wavelengths() -> impl Iterator<Item = f64> {
    (0..=80).map(|i| 380.0 + 5.0 * f64::from(i))
}

/// Unnormalised linear sRGB of a blackbody at `kelvin`.
fn blackbody_linear_rgb(kelvin: f64) -> Rgb {
    let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
    for nm in wavelengths() {
        let p = planck(nm, kelvin);
        let (cx, cy, cz) = cie_xyz(nm);
        x += p * cx;
        y += p * cy;
        z += p * cz;
    }
    Rgb {
        r: 3.2406 * x - 1.5372 * y - 0.4986 * z,
        g: -0.9689 * x + 1.8758 * y + 0.0415 * z,
        b: 0.0557 * x - 0.2040 * y + 1.0570 * z,
    }
}

fn table() -> &'static [Rgb; TABLE_LEN] {
    static TABLE: OnceLock<[Rgb; TABLE_LEN]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let neutral = blackbody_linear_rgb(f64::from(NEUTRAL_KELVIN));
        let mut out = [Rgb::WHITE; TABLE_LEN];
        for (i, slot) in out.iter_mut().enumerate() {
            let k = f64::from(MIN_KELVIN + TABLE_STEP * i as u32);
            let raw = blackbody_linear_rgb(k);
            let rel = Rgb {
                r: (raw.r / neutral.r).max(0.0),
                g: (raw.g / neutral.g).max(0.0),
                b: (raw.b / neutral.b).max(0.0),
            };
            let max = rel.r.max(rel.g).max(rel.b);
            *slot = Rgb {
                r: rel.r / max,
                g: rel.g / max,
                b: rel.b / max,
            };
        }
        out
    })
}

/// RGB multipliers for a colour temperature (clamped to the supported range).
/// 6500 K returns exactly white.
pub fn whitepoint(kelvin: f64) -> Rgb {
    let k = if kelvin.is_nan() {
        f64::from(NEUTRAL_KELVIN)
    } else {
        kelvin.clamp(f64::from(MIN_KELVIN), f64::from(MAX_KELVIN))
    };
    let pos = (k - f64::from(MIN_KELVIN)) / f64::from(TABLE_STEP);
    let idx = (pos.floor() as usize).min(TABLE_LEN - 1);
    let frac = pos - idx as f64;
    let t = table();
    if idx + 1 >= TABLE_LEN {
        t[TABLE_LEN - 1]
    } else {
        t[idx].lerp(t[idx + 1], frac)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn kelvin_clamps_into_range() {
        assert_eq!(Kelvin::new(10).get(), MIN_KELVIN);
        assert_eq!(Kelvin::new(50_000).get(), MAX_KELVIN);
        assert_eq!(Kelvin::new(3400).get(), 3400);
        assert_eq!(Kelvin::from(2700u32), Kelvin::new(2700));
        assert_eq!(u32::from(Kelvin::new(2700)), 2700);
    }

    #[test]
    fn kelvin_from_f64_rounds_and_handles_nan() {
        assert_eq!(Kelvin::from_f64(3399.6).get(), 3400);
        assert_eq!(Kelvin::from_f64(f64::NAN), Kelvin::NEUTRAL);
        assert_eq!(Kelvin::from_f64(-5.0).get(), MIN_KELVIN);
        assert_eq!(Kelvin::new(2700).as_f64(), 2700.0);
        assert_eq!(Kelvin::new(2700).to_string(), "2700K");
    }

    #[test]
    fn kelvin_deserialisation_clamps() {
        let k: Kelvin = serde_json::from_str("99999").unwrap();
        assert_eq!(k.get(), MAX_KELVIN);
        assert_eq!(serde_json::to_string(&Kelvin::new(3400)).unwrap(), "3400");
    }

    #[test]
    fn neutral_is_exactly_white() {
        let w = whitepoint(6500.0);
        assert!(close(w.r, 1.0, 1e-9) && close(w.g, 1.0, 1e-9) && close(w.b, 1.0, 1e-9));
    }

    #[test]
    fn warm_temperatures_reduce_blue_more_than_green() {
        for k in [1200.0, 1900.0, 2700.0, 3400.0, 4200.0, 5500.0] {
            let w = whitepoint(k);
            assert!(close(w.r, 1.0, 1e-9), "red is the max channel at {k}");
            assert!(w.g < 1.0 && w.b < w.g, "{k}: {w:?}");
        }
    }

    #[test]
    fn cool_temperatures_reduce_red() {
        let w = whitepoint(9000.0);
        assert!(close(w.b, 1.0, 1e-9));
        assert!(w.r < w.g);
    }

    #[test]
    fn whitepoint_is_monotonic_in_blue_below_neutral() {
        let mut prev = -1.0;
        for k in (1000..=6500).step_by(50) {
            let b = whitepoint(f64::from(k)).b;
            assert!(b >= prev, "blue must not decrease as kelvin rises ({k})");
            prev = b;
        }
    }

    #[test]
    fn whitepoint_clamps_and_handles_nan() {
        assert_eq!(whitepoint(100.0), whitepoint(1000.0));
        assert_eq!(whitepoint(1e9), whitepoint(10_000.0));
        assert_eq!(whitepoint(f64::NAN), Rgb::WHITE);
    }

    #[test]
    fn known_values_are_plausible() {
        let w = whitepoint(3400.0);
        // f.lux: 3400 K "removes about 3/4 of the blue and about half of the green".
        assert!((0.5..0.7).contains(&w.g), "{w:?}");
        assert!((0.15..0.35).contains(&w.b), "{w:?}");
        let ember = whitepoint(1200.0);
        assert!(ember.b < 0.05, "{ember:?}");
    }

    #[test]
    fn mired_round_trip_and_lerp() {
        assert!(close(from_mired(to_mired(3400.0)), 3400.0, 1e-9));
        assert!(close(lerp_mired(6500.0, 3400.0, 0.0), 6500.0, 1e-9));
        assert!(close(lerp_mired(6500.0, 3400.0, 1.0), 3400.0, 1e-9));
        let mid = lerp_mired(6500.0, 3400.0, 0.5);
        assert!(
            mid < (6500.0 + 3400.0) / 2.0,
            "mired midpoint is warmer than kelvin midpoint"
        );
        assert!(
            close(lerp_mired(6500.0, 3400.0, 7.0), 3400.0, 1e-9),
            "t clamps"
        );
    }

    #[test]
    fn names() {
        assert_eq!(describe(6500), "Crisp Daylight");
        assert_eq!(describe(5500), "Sunlight");
        assert_eq!(describe(4200), "Soft White");
        assert_eq!(describe(3400), "Sunset");
        assert_eq!(describe(2700), "Incandescent");
        assert_eq!(describe(1900), "Candle");
        assert_eq!(describe(1200), "Ember");
    }

    #[test]
    fn rgb_hex() {
        assert_eq!(Rgb::WHITE.to_hex(), "#ffffff");
        assert_eq!(
            Rgb {
                r: 1.0,
                g: 0.5,
                b: -1.0
            }
            .to_hex(),
            "#ff8000"
        );
    }
}
