//! Writing looks to displays through a platform `GammaBackend`.

use crate::ramp::{GammaRamp, Look, build_ramp};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

/// Failures reported by a gamma backend.
#[derive(Clone, Debug, Error, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "detail")]
pub enum BackendError {
    /// The OS refused the ramp (e.g. Windows' limited gamma range).
    #[error("the system rejected the colour ramp")]
    Rejected,
    /// This display or session cannot change gamma (e.g. Wayland, VM).
    #[error("colour adjustment is not supported here: {0}")]
    Unsupported(String),
    /// The display disappeared.
    #[error("display {0} is no longer connected")]
    DisplayGone(String),
    /// Any other OS error.
    #[error("system error: {0}")]
    Os(String),
}

/// A connected display.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    pub ramp_size: usize,
}

/// Platform access to display gamma tables.
///
/// Contract (checked by `contract_tests`): `displays` lists every display
/// that can be adjusted; `get_ramp` returns a valid ramp of `ramp_size`
/// entries; `set_ramp` either applies the ramp completely or returns an error.
pub trait GammaBackend: Send {
    fn displays(&mut self) -> Result<Vec<DisplayInfo>, BackendError>;
    fn get_ramp(&mut self, id: &str) -> Result<GammaRamp, BackendError>;
    fn set_ramp(&mut self, id: &str, ramp: &GammaRamp) -> Result<(), BackendError>;
    /// Restores system colour settings, if the platform has such a call.
    fn restore_system(&mut self) -> Result<(), BackendError> {
        Ok(())
    }
}

/// The result of writing to one display.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DisplayOutcome {
    Applied,
    Unchanged,
    /// Only part of the requested change was accepted.
    RangeLimited {
        strength: f64,
    },
    /// Another program reset the ramp; it was re-applied.
    Reapplied,
    /// Another program keeps changing colours; backing off.
    Conflict,
    Failed {
        error: BackendError,
    },
}

/// Outcomes per display id.
pub type ApplyReport = BTreeMap<String, DisplayOutcome>;

/// Ramps read back within this fraction of what we wrote are "unchanged".
pub const DRIFT_TOLERANCE: f64 = 0.01;
/// External resets within this window count toward a conflict.
pub const CONFLICT_WINDOW_SECONDS: i64 = 60;
/// This many external resets in the window means another app is fighting us.
pub const CONFLICT_THRESHOLD: usize = 3;
/// How long to leave the display alone after a conflict.
pub const CONFLICT_BACKOFF_SECONDS: i64 = 300;
const SEARCH_ITERATIONS: u32 = 10;

#[derive(Clone, Debug)]
struct DisplayState {
    info: DisplayInfo,
    original: GammaRamp,
    applied: Option<GammaRamp>,
    /// We have written to this display since the last restore.
    touched: bool,
    /// The look behind `applied`, and its range-limit strength if limited.
    applied_look: Option<(Look, Option<f64>)>,
    /// Largest deviation from `original` the OS accepted.
    max_ok: Option<f64>,
    /// Smallest deviation from `original` the OS rejected.
    min_bad: Option<f64>,
    resets: Vec<DateTime<Utc>>,
    backoff_until: Option<DateTime<Utc>>,
}

impl DisplayState {
    fn new(info: DisplayInfo, captured: GammaRamp) -> Self {
        // A captured ramp that is the wrong size or already tinted (e.g. our
        // own tint left by a crash) is not a calibration: start from linear.
        let original = if captured.size() != info.ramp_size || captured.looks_tinted() {
            GammaRamp::identity(info.ramp_size)
        } else {
            captured
        };
        DisplayState {
            info,
            original,
            applied: None,
            touched: false,
            applied_look: None,
            max_ok: None,
            min_bad: None,
            resets: Vec::new(),
            backoff_until: None,
        }
    }

    fn in_backoff(&self, now: DateTime<Utc>) -> bool {
        self.backoff_until.is_some_and(|until| now < until)
    }

    fn accept(&mut self, deviation: f64) {
        self.max_ok = Some(self.max_ok.map_or(deviation, |m| m.max(deviation)));
    }

    fn reject(&mut self, deviation: f64) {
        self.min_bad = Some(self.min_bad.map_or(deviation, |m| m.min(deviation)));
    }
}

/// Applies looks to every display safely: preserves calibration, skips
/// redundant writes, isolates failures, works within OS range limits,
/// re-applies after external resets and restores on drop.
pub struct Applier {
    backend: Box<dyn GammaBackend>,
    displays: BTreeMap<String, DisplayState>,
}

impl Applier {
    pub fn new(backend: Box<dyn GammaBackend>) -> Self {
        Applier {
            backend,
            displays: BTreeMap::new(),
        }
    }

    /// Ids of the displays currently managed.
    pub fn display_ids(&self) -> Vec<String> {
        self.displays.keys().cloned().collect()
    }

    /// The captured original ramp of a display.
    pub fn original(&self, id: &str) -> Option<&GammaRamp> {
        self.displays.get(id).map(|d| &d.original)
    }

    /// Re-enumerates displays, capturing the original ramp of new ones.
    /// Displays whose ramp cannot be read are skipped until the next refresh.
    pub fn refresh_displays(&mut self) -> Result<(), BackendError> {
        let infos = self.backend.displays()?;
        self.displays
            .retain(|id, _| infos.iter().any(|i| &i.id == id));
        for info in infos {
            if self.displays.contains_key(&info.id) {
                continue;
            }
            if let Ok(captured) = self.backend.get_ramp(&info.id) {
                self.displays
                    .insert(info.id.clone(), DisplayState::new(info, captured));
            }
        }
        Ok(())
    }

    /// Applies `look` to every display.
    pub fn apply(&mut self, look: &Look, now: DateTime<Utc>) -> ApplyReport {
        let mut report = ApplyReport::new();
        for (id, state) in self.displays.iter_mut() {
            let outcome = if state.in_backoff(now) {
                DisplayOutcome::Conflict
            } else {
                state.backoff_until = None;
                match state
                    .applied_look
                    .filter(|(l, _)| l == look && state.applied.is_some())
                {
                    Some((_, Some(strength))) => DisplayOutcome::RangeLimited { strength },
                    Some((_, None)) => DisplayOutcome::Unchanged,
                    None => {
                        let target = build_ramp(&state.original, look);
                        let outcome = if state.applied.as_ref() == Some(&target) {
                            DisplayOutcome::Unchanged
                        } else {
                            write_within_limits(self.backend.as_mut(), id, state, target)
                        };
                        state.applied_look = match outcome {
                            DisplayOutcome::Applied | DisplayOutcome::Unchanged => {
                                Some((*look, None))
                            }
                            DisplayOutcome::RangeLimited { strength } => {
                                Some((*look, Some(strength)))
                            }
                            _ => None,
                        };
                        outcome
                    }
                }
            };
            report.insert(id.clone(), outcome);
        }
        report
    }

    /// Re-applies ramps another program has overwritten; backs off when it
    /// keeps happening, to avoid a flickering tug-of-war.
    pub fn check_drift(&mut self, now: DateTime<Utc>) -> ApplyReport {
        let mut report = ApplyReport::new();
        for (id, state) in self.displays.iter_mut() {
            if state.in_backoff(now) {
                continue;
            }
            let Some(applied) = state.applied.clone() else {
                continue;
            };
            let Ok(current) = self.backend.get_ramp(id) else {
                continue;
            };
            if current.deviation_from(&applied) <= DRIFT_TOLERANCE {
                continue;
            }
            let window = Duration::seconds(CONFLICT_WINDOW_SECONDS);
            state.resets.retain(|t| now - *t < window);
            state.resets.push(now);
            let outcome = if state.resets.len() >= CONFLICT_THRESHOLD {
                state.backoff_until = Some(now + Duration::seconds(CONFLICT_BACKOFF_SECONDS));
                state.resets.clear();
                state.applied = None;
                DisplayOutcome::Conflict
            } else {
                match self.backend.set_ramp(id, &applied) {
                    Ok(()) => {
                        state.touched = true;
                        DisplayOutcome::Reapplied
                    }
                    Err(error) => DisplayOutcome::Failed { error },
                }
            };
            report.insert(id.clone(), outcome);
        }
        report
    }

    /// Restores the original ramp of every display we changed.
    pub fn restore(&mut self) -> Vec<BackendError> {
        let mut errors = Vec::new();
        for (id, state) in self.displays.iter_mut() {
            state.applied = None;
            if std::mem::take(&mut state.touched)
                && let Err(e) = self.backend.set_ramp(id, &state.original)
            {
                errors.push(e);
            }
        }
        errors
    }

    /// Forgets learned range limits (after the user expands the range).
    pub fn reset_limits(&mut self) {
        for state in self.displays.values_mut() {
            state.max_ok = None;
            state.min_bad = None;
            state.applied = None;
        }
    }

    /// Display metadata, for the UI.
    pub fn infos(&self) -> Vec<DisplayInfo> {
        self.displays.values().map(|d| d.info.clone()).collect()
    }
}

impl Drop for Applier {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Writes `target`, or the strongest blend toward it the OS accepts.
fn write_within_limits(
    backend: &mut dyn GammaBackend,
    id: &str,
    state: &mut DisplayState,
    target: GammaRamp,
) -> DisplayOutcome {
    let full = target.deviation_from(&state.original);
    let known_bad = state.min_bad.is_some_and(|bad| full >= bad);
    if !known_bad {
        match backend.set_ramp(id, &target) {
            Ok(()) => {
                state.accept(full);
                state.touched = true;
                state.applied = Some(target);
                return DisplayOutcome::Applied;
            }
            Err(BackendError::Rejected) => state.reject(full),
            Err(error) => return DisplayOutcome::Failed { error },
        }
    }

    // Deviation scales linearly with blend strength, so the largest accepted
    // deviation tells us which strength should work.
    let mut try_strength = |s: f64, state: &mut DisplayState| -> Result<bool, BackendError> {
        let ramp = state.original.mix(&target, s);
        let d = ramp.deviation_from(&state.original);
        match backend.set_ramp(id, &ramp) {
            Ok(()) => {
                state.accept(d);
                state.touched = true;
                state.applied = Some(ramp);
                Ok(true)
            }
            Err(BackendError::Rejected) => {
                state.reject(d);
                Ok(false)
            }
            Err(e) => Err(e),
        }
    };

    if let Some(ok) = state.max_ok.filter(|ok| *ok > 0.0) {
        let s = (ok / full).min(1.0);
        match try_strength(s, state) {
            Ok(true) => return DisplayOutcome::RangeLimited { strength: s },
            Ok(false) => {}
            Err(error) => return DisplayOutcome::Failed { error },
        }
    }

    let mut lo = 0.0;
    let mut hi = state.min_bad.map_or(1.0, |bad| (bad / full).min(1.0));
    let mut best = None;
    for _ in 0..SEARCH_ITERATIONS {
        let mid = (lo + hi) / 2.0;
        match try_strength(mid, state) {
            Ok(true) => {
                best = Some(mid);
                lo = mid;
            }
            Ok(false) => hi = mid,
            Err(error) => return DisplayOutcome::Failed { error },
        }
    }
    match best {
        Some(strength) => {
            // The last write may have been a rejected probe; make sure the
            // best accepted ramp is what is on screen.
            let ramp = state.original.mix(&target, strength);
            if state.applied.as_ref() != Some(&ramp) && backend.set_ramp(id, &ramp).is_ok() {
                state.applied = Some(ramp);
            }
            DisplayOutcome::RangeLimited { strength }
        }
        None => DisplayOutcome::Failed {
            error: BackendError::Rejected,
        },
    }
}

/// Resets every display to a linear ramp and restores system colour
/// settings; used by `sundown --reset` after a crash.
pub fn reset_all(backend: &mut dyn GammaBackend) -> Vec<BackendError> {
    let mut errors = Vec::new();
    match backend.displays() {
        Ok(displays) => {
            for d in displays {
                if let Err(e) = backend.set_ramp(&d.id, &GammaRamp::identity(d.ramp_size)) {
                    errors.push(e);
                }
            }
        }
        Err(e) => errors.push(e),
    }
    if let Err(e) = backend.restore_system() {
        errors.push(e);
    }
    errors
}

/// In-memory backend for tests, benchmarks and headless runs.
pub mod mock {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// One fake display.
    #[derive(Clone, Debug)]
    pub struct FakeDisplay {
        pub info: DisplayInfo,
        pub ramp: GammaRamp,
        /// Reject ramps deviating from identity by more than this fraction.
        pub max_deviation: Option<f64>,
        /// Fail every write with this error.
        pub fail: Option<BackendError>,
        /// Fail every read.
        pub fail_reads: bool,
    }

    impl FakeDisplay {
        pub fn new(id: &str, size: usize) -> Self {
            FakeDisplay {
                info: DisplayInfo {
                    id: id.into(),
                    name: format!("Display {id}"),
                    ramp_size: size,
                },
                ramp: GammaRamp::identity(size),
                max_deviation: None,
                fail: None,
                fail_reads: false,
            }
        }
    }

    /// Shared state so tests can inspect and tamper with the "hardware".
    #[derive(Debug, Default)]
    pub struct FakeHardware {
        pub displays: Vec<FakeDisplay>,
        pub writes: usize,
        pub reads: usize,
        pub restores: usize,
    }

    /// A `GammaBackend` over `FakeHardware`.
    #[derive(Clone, Debug, Default)]
    pub struct MockBackend {
        pub hw: Arc<Mutex<FakeHardware>>,
    }

    impl MockBackend {
        pub fn with_displays(displays: Vec<FakeDisplay>) -> Self {
            MockBackend {
                hw: Arc::new(Mutex::new(FakeHardware {
                    displays,
                    ..Default::default()
                })),
            }
        }

        /// Current ramp of a display.
        pub fn ramp(&self, id: &str) -> GammaRamp {
            let hw = self.hw.lock().unwrap();
            hw.displays
                .iter()
                .find(|d| d.info.id == id)
                .unwrap()
                .ramp
                .clone()
        }

        /// Simulates another program writing a ramp.
        pub fn tamper(&self, id: &str, ramp: GammaRamp) {
            let mut hw = self.hw.lock().unwrap();
            hw.displays
                .iter_mut()
                .find(|d| d.info.id == id)
                .unwrap()
                .ramp = ramp;
        }

        pub fn writes(&self) -> usize {
            self.hw.lock().unwrap().writes
        }
    }

    impl GammaBackend for MockBackend {
        fn displays(&mut self) -> Result<Vec<DisplayInfo>, BackendError> {
            Ok(self
                .hw
                .lock()
                .unwrap()
                .displays
                .iter()
                .map(|d| d.info.clone())
                .collect())
        }

        fn get_ramp(&mut self, id: &str) -> Result<GammaRamp, BackendError> {
            let mut hw = self.hw.lock().unwrap();
            hw.reads += 1;
            let d = hw
                .displays
                .iter()
                .find(|d| d.info.id == id)
                .ok_or_else(|| BackendError::DisplayGone(id.into()))?;
            if d.fail_reads {
                return Err(BackendError::Os("read failed".into()));
            }
            Ok(d.ramp.clone())
        }

        fn set_ramp(&mut self, id: &str, ramp: &GammaRamp) -> Result<(), BackendError> {
            let mut hw = self.hw.lock().unwrap();
            let display = hw
                .displays
                .iter_mut()
                .find(|d| d.info.id == id)
                .ok_or_else(|| BackendError::DisplayGone(id.into()))?;
            if let Some(e) = &display.fail {
                return Err(e.clone());
            }
            if ramp.size() != display.info.ramp_size {
                return Err(BackendError::Os("wrong ramp size".into()));
            }
            if let Some(max) = display.max_deviation
                && ramp.deviation_from(&GammaRamp::identity(ramp.size())) > max
            {
                return Err(BackendError::Rejected);
            }
            display.ramp = ramp.clone();
            hw.writes += 1;
            Ok(())
        }

        fn restore_system(&mut self) -> Result<(), BackendError> {
            self.hw.lock().unwrap().restores += 1;
            Ok(())
        }
    }
}

/// Behaviour every `GammaBackend` must satisfy (Liskov substitution).
/// Platform crates can call these against a real display in manual tests.
pub mod contract_tests {
    use super::*;

    /// Runs the contract; returns a description of the first violation.
    pub fn verify(backend: &mut dyn GammaBackend) -> Result<(), String> {
        let displays = backend.displays().map_err(|e| e.to_string())?;
        for d in &displays {
            let ramp = backend.get_ramp(&d.id).map_err(|e| e.to_string())?;
            if ramp.size() != d.ramp_size {
                return Err(format!(
                    "{}: ramp size {} != {}",
                    d.id,
                    ramp.size(),
                    d.ramp_size
                ));
            }
            backend.set_ramp(&d.id, &ramp).map_err(|e| e.to_string())?;
            let back = backend.get_ramp(&d.id).map_err(|e| e.to_string())?;
            if back.deviation_from(&ramp) > 0.01 {
                return Err(format!("{}: ramp did not round-trip", d.id));
            }
        }
        match backend.get_ramp("no-such-display") {
            Err(_) => Ok(()),
            Ok(_) => Err("unknown display must be an error".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::*;
    use super::*;
    use crate::ramp::ColorEffect;
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 20, 0, 0).unwrap()
    }

    fn warm() -> Look {
        Look::new(3400.0, 1.0, ColorEffect::None)
    }

    fn setup(displays: Vec<FakeDisplay>) -> (MockBackend, Applier) {
        let backend = MockBackend::with_displays(displays);
        let mut applier = Applier::new(Box::new(backend.clone()));
        applier.refresh_displays().unwrap();
        (backend, applier)
    }

    #[test]
    fn mock_satisfies_contract() {
        let mut b = MockBackend::with_displays(vec![FakeDisplay::new("a", 256)]);
        assert_eq!(contract_tests::verify(&mut b), Ok(()));
    }

    #[test]
    fn contract_detects_violations() {
        struct Liar;
        impl GammaBackend for Liar {
            fn displays(&mut self) -> Result<Vec<DisplayInfo>, BackendError> {
                Ok(vec![DisplayInfo {
                    id: "x".into(),
                    name: "x".into(),
                    ramp_size: 4,
                }])
            }
            fn get_ramp(&mut self, _: &str) -> Result<GammaRamp, BackendError> {
                Ok(GammaRamp::identity(8))
            }
            fn set_ramp(&mut self, _: &str, _: &GammaRamp) -> Result<(), BackendError> {
                Ok(())
            }
        }
        assert!(
            contract_tests::verify(&mut Liar)
                .unwrap_err()
                .contains("ramp size")
        );
        assert_eq!(Liar.restore_system(), Ok(()));
    }

    #[test]
    fn applies_and_restores() {
        let (b, mut a) = setup(vec![FakeDisplay::new("a", 256)]);
        assert_eq!(a.display_ids(), vec!["a".to_string()]);
        let report = a.apply(&warm(), now());
        assert_eq!(report["a"], DisplayOutcome::Applied);
        assert!(b.ramp("a").blue[255] < 65535);
        assert!(a.restore().is_empty());
        assert_eq!(b.ramp("a"), GammaRamp::identity(256));
        assert_eq!(a.infos()[0].ramp_size, 256);
        assert_eq!(a.original("a"), Some(&GammaRamp::identity(256)));
    }

    #[test]
    fn removed_displays_are_forgotten() {
        let (b, mut a) = setup(vec![FakeDisplay::new("a", 256), FakeDisplay::new("b", 256)]);
        b.hw.lock().unwrap().displays.pop();
        a.refresh_displays().unwrap();
        assert_eq!(a.display_ids(), vec!["a".to_string()]);
    }

    #[test]
    fn backend_errors_display() {
        assert!(BackendError::Rejected.to_string().contains("rejected"));
        assert!(
            BackendError::Unsupported("wayland".into())
                .to_string()
                .contains("wayland")
        );
        assert!(
            BackendError::DisplayGone("a".into())
                .to_string()
                .contains("a")
        );
        assert!(BackendError::Os("x".into()).to_string().contains("x"));
    }

    #[test]
    fn mock_rejects_unknown_and_wrong_size() {
        let mut b = MockBackend::with_displays(vec![FakeDisplay::new("a", 4)]);
        assert!(b.set_ramp("zz", &GammaRamp::identity(4)).is_err());
        assert!(b.set_ramp("a", &GammaRamp::identity(8)).is_err());
        assert_eq!(b.restore_system(), Ok(()));
        assert_eq!(b.hw.lock().unwrap().restores, 1);
    }
}
