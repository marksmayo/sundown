//! The Sundown desktop app: a Tauri shell around `sundown-core`.
//!
//! [`controller::Controller`] holds all behaviour and is unit tested; the
//! other modules adapt it to Tauri (commands, tray, global shortcuts) and run
//! the once-a-second engine tick.

pub mod controller;

#[cfg(not(test))]
mod commands;
#[cfg(not(test))]
mod shortcuts;
#[cfg(not(test))]
mod tray;

pub use controller::Controller;

use std::sync::{Arc, Mutex};
use sundown_core::display::{BackendError, reset_all};
use sundown_core::engine::Services;
use sundown_core::time::SystemClock;
use sundown_core::{Coordinates, Engine, Settings};

/// The controller shared by commands, the tray, hotkeys and the tick thread.
pub struct Shared(pub Arc<Mutex<Controller>>);

/// Real OS services for the engine.
pub fn services() -> Services {
    Services {
        backend: sundown_platform::gamma_backend(),
        clock: Box::new(SystemClock),
        zone: Box::new(sundown_core::time::local_zone()),
        foreground: sundown_platform::foreground(),
        theme: sundown_platform::theme(),
        activity: sundown_platform::activity(),
        cursor: sundown_platform::cursor(),
    }
}

/// Builds the engine with real services.
pub fn make_engine(settings: Settings, fallback: Coordinates) -> Engine {
    Engine::new(settings, services(), fallback)
}

/// Restores every display to its system colours.
pub fn reset_displays() -> Vec<BackendError> {
    reset_all(sundown_platform::gamma_backend().as_mut())
}

#[cfg(not(test))]
pub use app::run;

#[cfg(not(test))]
mod app {
    use super::*;
    use crate::controller::HistoryStore;
    use std::time::Duration;
    use sundown_core::settings::{FileStore, SettingsStore};
    use tauri::{Emitter, Manager, RunEvent, WindowEvent};
    use tauri_plugin_autostart::MacosLauncher;

    const TICK: Duration = Duration::from_secs(1);

    pub fn run() {
        // If anything panics, put the screens back before the process dies.
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = reset_displays();
            default_hook(info);
        }));

        tauri::Builder::default()
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                crate::tray::show(app, None);
            }))
            .plugin(tauri_plugin_autostart::init(
                MacosLauncher::LaunchAgent,
                Some(vec!["--minimized"]),
            ))
            .plugin(crate::shortcuts::plugin())
            .manage(crate::shortcuts::Registered::default())
            .setup(|app| {
                let dir = app.path().app_config_dir()?;
                let settings: Box<dyn SettingsStore> =
                    Box::new(FileStore::new(dir.join("settings.json")));
                let history: Box<dyn HistoryStore> =
                    Box::new(FileStore::new(dir.join("history.json")));
                let controller = Controller::start(
                    settings,
                    history,
                    Box::new(sundown_core::time::local_zone()),
                    sundown_platform::timezone_name(),
                    make_engine,
                );
                let start_hidden = controller.engine().settings().start_minimized
                    && std::env::args().any(|a| a == "--minimized");
                let shared = Arc::new(Mutex::new(controller));
                app.manage(Shared(shared.clone()));

                let handle = app.handle().clone();
                crate::tray::create(&handle)?;
                let settings = shared
                    .lock()
                    .expect("controller lock")
                    .engine()
                    .settings()
                    .clone();
                crate::commands::sync_os_integrations(&handle, &settings);
                if !start_hidden {
                    crate::tray::show(&handle, None);
                }

                std::thread::Builder::new()
                    .name("sundown-tick".into())
                    .spawn(move || {
                        loop {
                            let status = shared.lock().expect("controller lock").tick();
                            crate::tray::update(&handle, &status);
                            let _ = handle.emit("status", &status);
                            std::thread::sleep(TICK);
                        }
                    })?;
                Ok(())
            })
            .on_window_event(|window, event| {
                // Closing the window keeps Sundown running in the tray.
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            })
            .invoke_handler(tauri::generate_handler![
                crate::commands::snapshot,
                crate::commands::forecast,
                crate::commands::trends,
                crate::commands::set_preset,
                crate::commands::set_kelvin,
                crate::commands::set_wake_time,
                crate::commands::pause,
                crate::commands::pause_until_sunrise,
                crate::commands::resume,
                crate::commands::preview,
                crate::commands::toggle_darkroom,
                crate::commands::save_settings,
                crate::commands::update_routines,
                crate::commands::search_places,
                crate::commands::auto_detect,
                crate::commands::solar_window,
                crate::commands::foreground_app,
                crate::commands::expand_color_range,
            ])
            .build(tauri::generate_context!())
            .expect("failed to start Sundown")
            .run(|app, event| {
                if let RunEvent::Exit = event
                    && let Some(state) = app.try_state::<Shared>()
                {
                    state.0.lock().expect("controller lock").shutdown();
                }
            });
    }
}
