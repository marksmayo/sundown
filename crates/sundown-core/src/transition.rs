//! Smoothly moves the applied colour toward the scheduled target.

use crate::color::{from_mired, to_mired};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// How quickly colour changes are applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TransitionSpeed {
    /// About 2 seconds — best for gaming.
    VeryFast,
    /// About 20 seconds.
    #[default]
    Fast,
    /// About an hour, like the natural sunset.
    Slow,
}

/// A gap between steps larger than this (sleep/resume, clock change) jumps
/// straight to the target instead of crawling from a stale colour.
pub const JUMP_SECONDS: i64 = 300;

/// Typical full transition span (6500 K → 2700 K) in mireds.
const REFERENCE_SPAN_MIRED: f64 = 1.0e6 / 2700.0 - 1.0e6 / 6500.0;

impl TransitionSpeed {
    /// Seconds to cross the reference span.
    pub fn seconds(self) -> f64 {
        match self {
            TransitionSpeed::VeryFast => 2.0,
            TransitionSpeed::Fast => 20.0,
            TransitionSpeed::Slow => 3600.0,
        }
    }

    fn mired_per_second(self) -> f64 {
        REFERENCE_SPAN_MIRED / self.seconds()
    }
}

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
        if (now - last).num_seconds().abs() > JUMP_SECONDS {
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
        assert_eq!(s.step(3400.0, t0(), TransitionSpeed::Slow), 3400.0);
        assert!(s.settled(3400.0));
    }

    #[test]
    fn fast_transition_takes_about_twenty_seconds() {
        let mut s = Smoother::new();
        s.snap(6500.0, t0());
        let mid = s.step(2700.0, t0() + Duration::seconds(10), TransitionSpeed::Fast);
        assert!(mid < 6500.0 && mid > 2700.0, "{mid}");
        assert!(!s.settled(2700.0));
        let end = s.step(2700.0, t0() + Duration::seconds(21), TransitionSpeed::Fast);
        assert!((end - 2700.0).abs() < 1e-6, "{end}");
        assert!(s.settled(2700.0));
    }

    #[test]
    fn speeds_are_ordered() {
        assert!(TransitionSpeed::VeryFast.seconds() < TransitionSpeed::Fast.seconds());
        assert!(TransitionSpeed::Fast.seconds() < TransitionSpeed::Slow.seconds());
        assert_eq!(TransitionSpeed::default(), TransitionSpeed::Fast);
    }

    #[test]
    fn slow_moves_little_per_second() {
        let mut s = Smoother::new();
        s.snap(6500.0, t0());
        let k = s.step(2700.0, t0() + Duration::seconds(1), TransitionSpeed::Slow);
        assert!(k > 6490.0, "{k}");
    }

    #[test]
    fn clock_going_backwards_does_not_move_backwards() {
        let mut s = Smoother::new();
        s.snap(6500.0, t0());
        let k = s.step(2700.0, t0() - Duration::seconds(2), TransitionSpeed::Fast);
        assert_eq!(k, 6500.0);
        assert_eq!(s.current(), Some(6500.0));
    }
}
