//! Global hotkeys (Alt+End and friends), registered from settings.

use crate::Shared;
use std::sync::Mutex;
use sundown_core::hotkeys::{HotkeyAction, HotkeySettings};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// The shortcuts currently registered, so a key press maps to its action.
#[derive(Default)]
pub struct Registered(pub Mutex<Vec<(Shortcut, HotkeyAction)>>);

/// The plugin, routing presses to the controller.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let action = app
                .state::<Registered>()
                .0
                .lock()
                .expect("shortcut lock")
                .iter()
                .find(|(s, _)| s == shortcut)
                .map(|(_, a)| *a);
            if let Some(action) = action {
                let state = app.state::<Shared>();
                let mut c = state.0.lock().expect("controller lock");
                let _ = c.hotkey(action);
                let status = c.status();
                drop(c);
                crate::tray::update(app, &status);
                let _ = app.emit("status", &status);
            }
        })
        .build()
}

/// Replaces all registered shortcuts with those in `settings`.
pub fn register(app: &AppHandle, settings: &HotkeySettings) {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    let registered = app.state::<Registered>();
    let mut list = registered.0.lock().expect("shortcut lock");
    list.clear();
    if !settings.enabled {
        return;
    }
    for (action, binding) in settings.active().unwrap_or_default() {
        // A binding the OS refuses (taken by another app) is skipped rather
        // than failing the others.
        if let Ok(shortcut) = binding.parse::<Shortcut>()
            && manager.register(shortcut).is_ok()
        {
            list.push((shortcut, action));
        }
    }
}
