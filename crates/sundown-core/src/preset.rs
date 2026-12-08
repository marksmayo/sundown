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
    /// Warm at sunset, with candlelight before bed.
    #[default]
    Recommended,
    /// Mild warming that keeps colours trustworthy for focused work.
    StudioFocus,
    /// One warm sunset colour from dusk to dawn.
    GoldenSunset,
    /// Very warm, candle-like evenings.
    Candlelight,
    /// The user's own plan.
    Custom,
}

impl Preset {
    /// Presets shown as tiles, in order.
    pub const BUILT_IN: [Preset; 4] = [
        Preset::Recommended,
        Preset::StudioFocus,
        Preset::GoldenSunset,
        Preset::Candlelight,
    ];

    /// The preset's plan; `Custom` returns `None` (use the stored plan).
    pub fn plan(self) -> Option<ColorPlan> {
        match self {
            Preset::Recommended => Some(ColorPlan::new(6500, 3400, 2300)),
            Preset::StudioFocus => Some(ColorPlan::new(6500, 5500, 5500)),
            Preset::GoldenSunset => Some(ColorPlan::new(6500, 3400, 3400)),
            Preset::Candlelight => Some(ColorPlan::new(6500, 1900, 1900)),
            Preset::Custom => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Preset::Recommended => "Recommended",
            Preset::StudioFocus => "Studio Focus",
            Preset::GoldenSunset => "Golden Sunset",
            Preset::Candlelight => "Candlelight",
            Preset::Custom => "Custom",
        }
    }

    /// A short description for tooltips.
    pub fn tagline(self) -> &'static str {
        match self {
            Preset::Recommended => "Warm at sunset, with a candle before bed",
            Preset::StudioFocus => "Gentle warmth that keeps colours true",
            Preset::GoldenSunset => "One golden colour from dusk to dawn",
            Preset::Candlelight => "Firelight evenings for deep wind-down",
            Preset::Custom => "Your own colours",
        }
    }
}

impl ColorPlan {
    /// Tile summary: `6500K → 3400K` when the day changes, else the evening
    /// colour alone.
    pub fn summary(&self, preset: Preset) -> String {
        if preset == Preset::Recommended || preset == Preset::Custom {
            format!("{} → {}", self.day, self.sunset)
        } else {
            self.sunset.to_string()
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

    const ALL: [Preset; 5] = [
        Preset::Recommended,
        Preset::StudioFocus,
        Preset::GoldenSunset,
        Preset::Candlelight,
        Preset::Custom,
    ];

    #[test]
    fn summaries_match_tiles() {
        let s = |p: Preset| p.plan().unwrap().summary(p);
        assert_eq!(s(Preset::Recommended), "6500K → 3400K");
        assert_eq!(s(Preset::StudioFocus), "5500K");
        assert_eq!(s(Preset::GoldenSunset), "3400K");
        assert_eq!(s(Preset::Candlelight), "1900K");
        assert_eq!(
            ColorPlan::new(6000, 3000, 2000).summary(Preset::Custom),
            "6000K → 3000K"
        );
        assert_eq!(Preset::BUILT_IN.len(), 4);
    }

    #[test]
    fn every_preset_has_label_and_tagline() {
        for p in ALL {
            assert!(!p.label().is_empty());
            assert!(!p.tagline().is_empty());
        }
    }

    #[test]
    fn built_in_plans_warm_through_the_evening() {
        for p in ALL {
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
        assert_eq!(
            serde_json::to_string(&Preset::StudioFocus).unwrap(),
            "\"studioFocus\""
        );
    }
}
