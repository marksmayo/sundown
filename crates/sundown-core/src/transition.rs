//! Smoothly moves the applied colour toward the scheduled target.

use crate::color::{from_mired, to_mired};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// How long a full colour transition takes, in seconds (0 = instant,
/// at most 30 minutes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "u32", into = "u32")]
pub struct TransitionSpeed(u32);

impl TransitionSpeed {
    pub const MAX_SECONDS: u32 = 1800;
    /// Changes apply at once.
    pub const INSTANT: TransitionSpeed = TransitionSpeed(0);
    /// Two seconds — good for games.
    pub const VERY_FAST: TransitionSpeed = TransitionSpeed(2);
    /// Twenty seconds — used when disabling or resuming.
    pub const FAST: TransitionSpeed = TransitionSpeed(20);
    /// One minute — the default "smooth glide".
    pub const SMOOTH: TransitionSpeed = TransitionSpeed(60);
    /// Thirty minutes, like a natural sunset.
    pub const SLOW: TransitionSpeed = TransitionSpeed(1800);

    pub const fn new(seconds: u32) -> Self {
        TransitionSpeed(if seconds > Self::MAX_SECONDS {
            Self::MAX_SECONDS
        } else {
            seconds
        })
    }

    pub fn seconds(self) -> u32 {
        self.0
    }

    /// The faster of two speeds.
    pub fn min_with(self, other: TransitionSpeed) -> TransitionSpeed {
        self.min(other)
    }

    /// Label for the speed slider, e.g. "Smooth (60s)".
    pub fn label(self) -> String {
        match self.0 {
            0 => "Instant".into(),
            1..=19 => format!("Quick ({}s)", self.0),
            20..=299 => format!("Smooth ({}s)", self.0),
            s => format!("Slow ({}m)", s / 60),
        }
    }

    /// Short style name shown on the presets card.
    pub fn style(self) -> &'static str {
        match self.0 {
            0 => "Instant switch",
            1..=19 => "Quick fade",
            20..=299 => "Smooth glide",
            _ => "Slow sunset",
        }
    }

    fn mired_per_second(self) -> f64 {
        REFERENCE_SPAN_MIRED / f64::from(self.0.max(1))
    }
}

impl Default for TransitionSpeed {
    fn default() -> Self {
        Self::SMOOTH
    }
}

impl From<u32> for TransitionSpeed {
    fn from(s: u32) -> Self {
        TransitionSpeed::new(s)
    }
}

impl From<TransitionSpeed> for u32 {
    fn from(s: TransitionSpeed) -> Self {
        s.0
    }
}
/// A gap between steps larger than this (sleep/resume, clock change) jumps
/// straight to the target instead of crawling from a stale colour.
pub const JUMP_SECONDS: i64 = 300;

/// Typical full transition span (6500 K → 2700 K) in mireds.
const REFERENCE_SPAN_MIRED: f64 = 1.0e6 / 2700.0 - 1.0e6 / 6500.0;

/// Moves a value toward a target at a bounded rate, in mired space.
#[derive(Clone, Debug, Default)]
pub struct Smoother {
    current: Option<f64>,
    last: Option<DateTime<Utc>>,
}

impl Smoother {
    pub fn new() -> Self {
        Smoother::default()
    }

    /// The last value produced, in kelvin.
    pub fn current(&self) -> Option<f64> {
        self.current.map(from_mired)
    }

    /// Jumps straight to `kelvin` (used for previews and first start).
    pub fn snap(&mut self, kelvin: f64, now: DateTime<Utc>) -> f64 {
        self.current = Some(to_mired(kelvin));
        self.last = Some(now);
        kelvin
    }

    /// Advances toward `target` kelvin and returns the value to apply.
    pub fn step(&mut self, target: f64, now: DateTime<Utc>, speed: TransitionSpeed) -> f64 {
        let (Some(current), Some(last)) = (self.current, self.last) else {
            return self.snap(target, now);
        };
        if speed.0 == 0 || (now - last).num_seconds().abs() > JUMP_SECONDS {
            return self.snap(target, now);
        }
        let dt = (now - last).num_milliseconds().max(0) as f64 / 1000.0;
        let goal = to_mired(target);
        let max_step = speed.mired_per_second() * dt;
        let delta = (goal - current).clamp(-max_step, max_step);
        let next = current + delta;
        self.current = Some(next);
        self.last = Some(now);
        from_mired(next)
    }

    /// Whether the last step reached `target`.
    pub fn settled(&self, target: f64) -> bool {
        self.current
            .is_some_and(|c| (c - to_mired(target)).abs() < 1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
    }

    #[test]
    fn first_step_snaps() {
        let mut s = Smoother::new();
        assert_eq!(s.current(), None);
        assert_eq!(s.step(3400.0, t0(), TransitionSpeed::SLOW), 3400.0);
        assert!(s.settled(3400.0));
    }

    #[test]
    fn fast_transition_takes_about_twenty_seconds() {
        let mut s = Smoother::new();
        s.snap(6500.0, t0());
        let mid = s.step(2700.0, t0() + Duration::seconds(10), TransitionSpeed::FAST);
        assert!(mid < 6500.0 && mid > 2700.0, "{mid}");
        assert!(!s.settled(2700.0));
        let end = s.step(2700.0, t0() + Duration::seconds(21), TransitionSpeed::FAST);
        assert!((end - 2700.0).abs() < 1e-6, "{end}");
        assert!(s.settled(2700.0));
    }

    #[test]
    fn speeds_are_ordered_and_labelled() {
        assert!(TransitionSpeed::VERY_FAST < TransitionSpeed::FAST);
        assert!(TransitionSpeed::FAST < TransitionSpeed::SLOW);
        assert_eq!(TransitionSpeed::default(), TransitionSpeed::SMOOTH);
        assert_eq!(TransitionSpeed::new(99_999), TransitionSpeed::SLOW);
        assert_eq!(TransitionSpeed::INSTANT.label(), "Instant");
        assert_eq!(TransitionSpeed::VERY_FAST.label(), "Quick (2s)");
        assert_eq!(TransitionSpeed::SMOOTH.label(), "Smooth (60s)");
        assert_eq!(TransitionSpeed::SLOW.label(), "Slow (30m)");
        assert_eq!(TransitionSpeed::INSTANT.style(), "Instant switch");
        assert_eq!(TransitionSpeed::VERY_FAST.style(), "Quick fade");
        assert_eq!(TransitionSpeed::SMOOTH.style(), "Smooth glide");
        assert_eq!(TransitionSpeed::SLOW.style(), "Slow sunset");
        assert_eq!(
            serde_json::to_string(&TransitionSpeed::SMOOTH).unwrap(),
            "60"
        );
        assert_eq!(u32::from(TransitionSpeed::from(5)), 5);
        assert_eq!(
            TransitionSpeed::FAST.min_with(TransitionSpeed::SLOW),
            TransitionSpeed::FAST
        );
    }

    #[test]
    fn instant_snaps() {
        let mut s = Smoother::new();
        s.snap(6500.0, t0());
        assert_eq!(
            s.step(
                2700.0,
                t0() + Duration::seconds(1),
                TransitionSpeed::INSTANT
            ),
            2700.0
        );
    }

    #[test]
    fn slow_moves_little_per_second() {
        let mut s = Smoother::new();
        s.snap(6500.0, t0());
        let k = s.step(2700.0, t0() + Duration::seconds(1), TransitionSpeed::SLOW);
        assert!(k > 6490.0, "{k}");
    }

    #[test]
    fn clock_going_backwards_does_not_move_backwards() {
        let mut s = Smoother::new();
        s.snap(6500.0, t0());
        let k = s.step(2700.0, t0() - Duration::seconds(2), TransitionSpeed::FAST);
        assert_eq!(k, 6500.0);
        assert_eq!(s.current(), Some(6500.0));
    }
}
