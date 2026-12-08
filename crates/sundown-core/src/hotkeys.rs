//! Global hotkey actions and their (configurable) bindings.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

/// Something a hotkey can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HotkeyAction {
    DisableForHour,
    Dimmer,
    Brighter,
    Warmer,
    Cooler,
    ToggleDarkroom,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 6] = [
        HotkeyAction::DisableForHour,
        HotkeyAction::Dimmer,
        HotkeyAction::Brighter,
        HotkeyAction::Warmer,
        HotkeyAction::Cooler,
        HotkeyAction::ToggleDarkroom,
    ];

    pub fn default_binding(self) -> &'static str {
        match self {
            HotkeyAction::DisableForHour => "Alt+End",
            HotkeyAction::Dimmer => "Alt+PageDown",
            HotkeyAction::Brighter => "Alt+PageUp",
            HotkeyAction::Warmer => "Alt+Shift+PageDown",
            HotkeyAction::Cooler => "Alt+Shift+PageUp",
            HotkeyAction::ToggleDarkroom => "Alt+Shift+End",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HotkeyAction::DisableForHour => "Disable for an hour",
            HotkeyAction::Dimmer => "Dim the screen",
            HotkeyAction::Brighter => "Brighten the screen",
            HotkeyAction::Warmer => "Warmer colour",
            HotkeyAction::Cooler => "Cooler colour",
            HotkeyAction::ToggleDarkroom => "Toggle darkroom",
        }
    }
}

/// Hotkey configuration. An empty binding disables that action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HotkeySettings {
    pub enabled: bool,
    pub bindings: BTreeMap<HotkeyAction, String>,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        HotkeySettings {
            enabled: true,
            bindings: HotkeyAction::ALL
                .iter()
                .map(|a| (*a, a.default_binding().to_string()))
                .collect(),
        }
    }
}

/// Problems with a binding.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum HotkeyError {
    #[error("\"{0}\" is not a valid shortcut")]
    Invalid(String),
    #[error("\"{0}\" is used by more than one action")]
    Duplicate(String),
}

const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Super"];

/// Normalises a shortcut such as `shift + alt + pagedown` to
/// `Alt+Shift+PageDown`. Requires at least one modifier and one key.
pub fn normalize(binding: &str) -> Result<String, HotkeyError> {
    let invalid = || HotkeyError::Invalid(binding.to_string());
    let mut mods = Vec::new();
    let mut key = None;
    for part in binding.split('+').map(str::trim) {
        let canonical = match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmdorctrl" => Some("Ctrl"),
            "alt" | "option" => Some("Alt"),
            "shift" => Some("Shift"),
            "super" | "cmd" | "command" | "meta" | "win" => Some("Super"),
            _ => None,
        };
        match canonical {
            Some(m) if !mods.contains(&m) => mods.push(m),
            Some(_) => return Err(invalid()),
            None if part.is_empty() || key.is_some() => return Err(invalid()),
            None => key = Some(canonical_key(part).ok_or_else(invalid)?),
        }
    }
    let key = key.ok_or_else(invalid)?;
    if mods.is_empty() {
        return Err(invalid());
    }
    mods.sort_by_key(|m| MODIFIERS.iter().position(|x| x == m));
    Ok(format!("{}+{}", mods.join("+"), key))
}

fn canonical_key(key: &str) -> Option<String> {
    let lower = key.to_ascii_lowercase();
    let named = match lower.as_str() {
        "end" => "End",
        "home" => "Home",
        "pageup" | "pgup" => "PageUp",
        "pagedown" | "pgdn" => "PageDown",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        "insert" => "Insert",
        "delete" => "Delete",
        "space" => "Space",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_string());
    }
    if key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(key.to_ascii_uppercase());
    }
    if let Some(n) = lower.strip_prefix('f')
        && let Ok(n) = n.parse::<u8>()
        && (1..=24).contains(&n)
    {
        return Some(format!("F{n}"));
    }
    None
}

impl HotkeySettings {
    /// Normalised active bindings, or the first problem found. Disabled
    /// hotkeys yield an empty list.
    pub fn active(&self) -> Result<Vec<(HotkeyAction, String)>, HotkeyError> {
        if !self.enabled {
            return Ok(Vec::new());
        }
        let mut out: Vec<(HotkeyAction, String)> = Vec::new();
        for (action, binding) in &self.bindings {
            if binding.trim().is_empty() {
                continue;
            }
            let n = normalize(binding)?;
            if out.iter().any(|(_, b)| *b == n) {
                return Err(HotkeyError::Duplicate(n));
            }
            out.push((*action, n));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_unique() {
        let active = HotkeySettings::default().active().unwrap();
        assert_eq!(active.len(), HotkeyAction::ALL.len());
        for a in HotkeyAction::ALL {
            assert!(!a.label().is_empty());
            assert_eq!(normalize(a.default_binding()).unwrap(), a.default_binding());
        }
    }

    #[test]
    fn normalises_spelling_and_order() {
        assert_eq!(
            normalize("shift + alt + pgdn").unwrap(),
            "Alt+Shift+PageDown"
        );
        assert_eq!(normalize("cmd+option+f12").unwrap(), "Alt+Super+F12");
        assert_eq!(normalize("control+x").unwrap(), "Ctrl+X");
        assert_eq!(normalize("Alt+home").unwrap(), "Alt+Home");
        for k in [
            "up", "down", "left", "right", "insert", "delete", "space", "pgup", "end",
        ] {
            assert!(normalize(&format!("Ctrl+{k}")).is_ok(), "{k}");
        }
    }

    #[test]
    fn rejects_bad_bindings() {
        for bad in [
            "End",
            "Alt+",
            "Alt+Alt+End",
            "Alt+End+Home",
            "Alt+F99",
            "Alt+Fx",
            "Alt+??",
            "",
        ] {
            assert!(normalize(bad).is_err(), "{bad}");
        }
        assert!(HotkeyError::Invalid("x".into()).to_string().contains("x"));
    }

    #[test]
    fn duplicates_are_reported() {
        let mut s = HotkeySettings::default();
        s.bindings.insert(HotkeyAction::Warmer, "alt+end".into());
        assert_eq!(s.active(), Err(HotkeyError::Duplicate("Alt+End".into())));
    }

    #[test]
    fn disabled_or_blank_bindings_are_skipped() {
        let mut s = HotkeySettings::default();
        s.bindings.insert(HotkeyAction::Warmer, " ".into());
        assert_eq!(s.active().unwrap().len(), HotkeyAction::ALL.len() - 1);
        s.enabled = false;
        assert!(s.active().unwrap().is_empty());
    }
}
