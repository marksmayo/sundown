//! Lighting presets: named day / sunset / bedtime colour plans.

use crate::color::Kelvin;
use serde::{Deserialize, Serialize};

/// Colour temperatures for each part of the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorPlan {
    pub day: Kelvin,
    pub sunset: Kelvin,
    pub bedtime: Kelvin,
}

impl ColorPlan {
    pub const fn new(day: u32, sunset: u32, bedtime: u32) -> Self {
        ColorPlan {
            day: Kelvin::new(day),
            sunset: Kelvin::new(sunset),
            bedtime: Kelvin::new(bedtime),
        }
    }

    /// Returns a copy with one period's colour replaced.
    pub fn with(mut self, period: PlanSlot, kelvin: Kelvin) -> Self {
        match period {
            PlanSlot::Day => self.day = kelvin,
            PlanSlot::Sunset => self.sunset = kelvin,
            PlanSlot::Bedtime => self.bedtime = kelvin,
        }
        self
    }

    pub fn get(&self, slot: PlanSlot) -> Kelvin {
        match slot {
            PlanSlot::Day => self.day,
            PlanSlot::Sunset => self.sunset,
            PlanSlot::Bedtime => self.bedtime,
        }
    }
}

/// One editable colour in a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanSlot {
    Day,
    Sunset,
    Bedtime,
}

/// Built-in lighting presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    /// Warm at sunset, warmer still before bed.
    #[default]
    Recommended,
    /// One warm colour from sunset until morning.
    Classic,
    /// Gentler evenings for places where winter sunsets come early.
    FarFromTheSun,
    /// Very warm, candle-like evenings.
    CavePainting,
    /// Mild warming that keeps you working late.
    WorkingLate,
    /// Reduced blue all day, for eyestrain.
    ReduceEyestrain,
    /// The user's own plan.
    Custom,
}

impl Preset {
    /// All presets in menu order.
    pub const ALL: [Preset; 7] = [
        Preset::Recommended,
        Preset::Classic,
        Preset::FarFromTheSun,
        Preset::CavePainting,
        Preset::WorkingLate,
        Preset::ReduceEyestrain,
        Preset::Custom,
    ];

    /// The preset's plan; `Custom` returns `None` (use the stored plan).
    pub fn plan(self) -> Option<ColorPlan> {
        match self {
            Preset::Recommended => Some(ColorPlan::new(6500, 3400, 2300)),
            Preset::Classic => Some(ColorPlan::new(6500, 3400, 3400)),
            Preset::FarFromTheSun => Some(ColorPlan::new(6500, 4200, 2700)),
            Preset::CavePainting => Some(ColorPlan::new(6500, 1900, 1200)),
            Preset::WorkingLate => Some(ColorPlan::new(6500, 4500, 3600)),
            Preset::ReduceEyestrain => Some(ColorPlan::new(5000, 3400, 2700)),
            Preset::Custom => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Preset::Recommended => "Recommended Colors",
            Preset::Classic => "Classic",
            Preset::FarFromTheSun => "Far from the Sun",
            Preset::CavePainting => "Cave Painting",
            Preset::WorkingLate => "Working Late",
            Preset::ReduceEyestrain => "Reduce Eyestrain",
            Preset::Custom => "Custom Colors",
        }
    }

    /// A short description for the menu.
    pub fn tagline(self) -> &'static str {
        match self {
            Preset::Recommended => "Warm at sunset, with a candle before bed",
            Preset::Classic => "One warm colour from sunset to sunrise",
            Preset::FarFromTheSun => "Gentle evenings for long winter nights",
            Preset::CavePainting => "Firelight evenings, ember-dark nights",
            Preset::WorkingLate => "Mild warmth that keeps you going",
            Preset::ReduceEyestrain => "Less blue all day long",
            Preset::Custom => "Your own colours",
        }
    }
}

/// Named colour temperatures offered as quick picks.
pub const KELVIN_PRESETS: [(&str, u32); 8] = [
    ("Ember", 1200),
    ("Candle", 1900),
    ("Warm incandescent", 2300),
    ("Incandescent", 2700),
    ("Halogen", 3400),
    ("Fluorescent", 4200),
    ("Sunlight", 5500),
    ("Daylight", 6500),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_label_and_tagline() {
        for p in Preset::ALL {
            assert!(!p.label().is_empty());
            assert!(!p.tagline().is_empty());
        }
    }

    #[test]
    fn built_in_plans_warm_through_the_evening() {
        for p in Preset::ALL {
            if let Some(plan) = p.plan() {
                assert!(plan.day >= plan.sunset, "{p:?}");
                assert!(plan.sunset >= plan.bedtime, "{p:?}");
            }
        }
        assert_eq!(Preset::Custom.plan(), None);
        assert_eq!(Preset::default(), Preset::Recommended);
    }

    #[test]
    fn plan_slots_get_and_set() {
        let plan = ColorPlan::new(6500, 3400, 2300);
        let k = Kelvin::new(2000);
        for slot in [PlanSlot::Day, PlanSlot::Sunset, PlanSlot::Bedtime] {
            assert_eq!(plan.with(slot, k).get(slot), k);
        }
        assert_eq!(plan.get(PlanSlot::Day).get(), 6500);
    }

    #[test]
    fn kelvin_presets_are_ordered() {
        assert!(KELVIN_PRESETS.windows(2).all(|w| w[0].1 < w[1].1));
    }

    #[test]
    fn serde_names_are_camel_case() {
        assert_eq!(serde_json::to_string(&Preset::FarFromTheSun).unwrap(), "\"farFromTheSun\"");
    }
}
