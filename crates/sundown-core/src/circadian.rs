//! Estimated circadian (melanopic) response of the current screen colour.
//!
//! Melanopsin, the photopigment that drives circadian entrainment, peaks near
//! 480–490 nm. We approximate the CIE S 026 melanopic action spectrum with a
//! piecewise Gaussian and compute the melanopic/photopic ratio of a blackbody
//! at the screen's colour temperature, relative to 6500 K. The result is an
//! estimate for user feedback, not a medical measurement.

use crate::color::{NEUTRAL_KELVIN, cie_xyz, piecewise_gaussian, planck, wavelengths};
use crate::ramp::ColorEffect;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

fn melanopic_sensitivity(nm: f64) -> f64 {
    piecewise_gaussian(nm, 490.0, 33.0, 45.0)
}

fn raw_ratio(kelvin: f64) -> f64 {
    let (mut mel, mut phot) = (0.0, 0.0);
    for nm in wavelengths() {
        let p = planck(nm, kelvin);
        mel += p * melanopic_sensitivity(nm);
        phot += p * cie_xyz(nm).1;
    }
    mel / phot
}

const STEP: f64 = 50.0;
const LEN: usize = 181; // 1000..=10000 K every 50 K

fn table() -> &'static [f64; LEN] {
    static TABLE: OnceLock<[f64; LEN]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let neutral = raw_ratio(f64::from(NEUTRAL_KELVIN));
        let mut t = [0.0; LEN];
        for (i, slot) in t.iter_mut().enumerate() {
            *slot = raw_ratio(1000.0 + STEP * i as f64) / neutral;
        }
        t
    })
}

/// Melanopic content per unit of perceived brightness, relative to 6500 K.
/// Precomputed every 50 K and interpolated (the integral is slow).
pub fn melanopic_ratio(kelvin: f64) -> f64 {
    let k = if kelvin.is_nan() {
        f64::from(NEUTRAL_KELVIN)
    } else {
        kelvin.clamp(1000.0, 10_000.0)
    };
    let pos = (k - 1000.0) / STEP;
    let i = (pos.floor() as usize).min(LEN - 2);
    let frac = pos - i as f64;
    let t = table();
    t[i] + (t[i + 1] - t[i]) * frac
}

/// How stimulating the light is, in plain words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Alertness {
    /// Daylight-level stimulation.
    Alert,
    ReadyToWork,
    WindingDown,
    ReadyForSleep,
}

impl Alertness {
    pub fn label(self) -> &'static str {
        match self {
            Alertness::Alert => "Alert",
            Alertness::ReadyToWork => "Ready to work",
            Alertness::WindingDown => "Winding down",
            Alertness::ReadyForSleep => "Ready for sleep",
        }
    }
}

/// Circadian response estimate shown to the user.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CircadianResponse {
    /// 0–100, relative to an undimmed 6500 K screen.
    pub percent: u8,
    pub alertness: Alertness,
}

/// Estimates the circadian response for a screen look.
pub fn response(kelvin: f64, brightness: f64, effect: ColorEffect) -> CircadianResponse {
    let brightness = if brightness.is_nan() {
        1.0
    } else {
        brightness.clamp(0.0, 1.0)
    };
    let ratio = match effect {
        // Red-only output carries almost no melanopic stimulus.
        ColorEffect::Darkroom => melanopic_ratio(1000.0) * 0.5,
        ColorEffect::None => melanopic_ratio(kelvin),
    };
    let value = (ratio * brightness).clamp(0.0, 1.0);
    let percent = (value * 100.0).round() as u8;
    let alertness = match percent {
        80..=100 => Alertness::Alert,
        50..=79 => Alertness::ReadyToWork,
        25..=49 => Alertness::WindingDown,
        _ => Alertness::ReadyForSleep,
    };
    CircadianResponse { percent, alertness }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_is_one_hundred_percent() {
        assert!((melanopic_ratio(6500.0) - 1.0).abs() < 1e-12);
        assert!(
            (melanopic_ratio(10_000.0) - raw_ratio(10_000.0) / raw_ratio(6500.0)).abs() < 1e-12
        );
        let r = response(6500.0, 1.0, ColorEffect::None);
        assert_eq!(r.percent, 100);
        assert_eq!(r.alertness, Alertness::Alert);
    }

    #[test]
    fn warmer_light_has_less_melanopic_content() {
        let mut prev = f64::INFINITY;
        for k in (1000..=10_000).rev().step_by(500) {
            let r = melanopic_ratio(f64::from(k));
            assert!(r < prev, "{k}");
            prev = r;
        }
    }

    #[test]
    fn categories_cover_the_range() {
        assert_eq!(
            response(3400.0, 1.0, ColorEffect::None).alertness,
            Alertness::ReadyToWork
        );
        assert_eq!(
            response(1900.0, 1.0, ColorEffect::None).alertness,
            Alertness::WindingDown
        );
        assert_eq!(
            response(1200.0, 0.5, ColorEffect::None).alertness,
            Alertness::ReadyForSleep
        );
        assert_eq!(
            response(6500.0, 1.0, ColorEffect::Darkroom).alertness,
            Alertness::ReadyForSleep
        );
    }

    #[test]
    fn brightness_scales_and_bad_input_is_safe() {
        assert_eq!(response(6500.0, 0.5, ColorEffect::None).percent, 50);
        assert_eq!(response(6500.0, f64::NAN, ColorEffect::None).percent, 100);
        assert_eq!(response(f64::NAN, 1.0, ColorEffect::None).percent, 100);
        assert_eq!(response(20_000.0, 9.0, ColorEffect::None).percent, 100);
    }

    #[test]
    fn labels() {
        assert_eq!(Alertness::Alert.label(), "Alert");
        assert_eq!(Alertness::ReadyToWork.label(), "Ready to work");
        assert_eq!(Alertness::WindingDown.label(), "Winding down");
        assert_eq!(Alertness::ReadyForSleep.label(), "Ready for sleep");
    }
}
