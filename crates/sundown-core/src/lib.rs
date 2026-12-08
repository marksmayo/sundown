//! Platform-independent core of Sundown.
//!
//! Everything in this crate is deterministic and free of operating-system
//! calls: time, displays, the foreground application and persistence are all
//! reached through small traits so they can be faked in tests (see
//! `docs/DESIGN.md`).

pub mod circadian;
pub mod color;
pub mod disable;
pub mod display;
pub mod engine;
pub mod geo;
pub mod history;
pub mod hotkeys;
pub mod preset;
pub mod ramp;
pub mod routines;
pub mod schedule;
pub mod settings;
pub mod solar;
pub mod status;
pub mod system;
pub mod time;
pub mod transition;

pub use color::Kelvin;
pub use engine::Engine;
pub use geo::Coordinates;
pub use ramp::{ColorEffect, GammaRamp, Look};
pub use settings::Settings;
pub use time::WallTime;
