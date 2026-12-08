//! Tauri commands: thin adapters over [`Controller`]. Names and arguments
//! match `app/src/lib/tauri-api.ts`.

use crate::Shared;
use crate::controller::{PlaceResult, Snapshot, SolarWindow};
use chrono::{DateTime, Utc};
use sundown_core::history::Trends;
use sundown_core::preset::Preset;
use sundown_core::routines::Routines;
use sundown_core::schedule::ForecastPoint;
use sundown_core::settings::Settings;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;

type Res<T> = Result<T, String>;

/// Runs `work` on the controller and pushes the fresh status to the UI.
fn with<T>(
    app: &AppHandle,
    state: &State<'_, Shared>,
    work: impl FnOnce(&mut crate::Controller) -> T,
) -> T {
    let mut c = state.0.lock().expect("controller lock");
    let out = work(&mut c);
    let status = c.status();
    drop(c);
    crate::tray::update(app, &status);
    let _ = app.emit("status", &status);
    out
}

#[tauri::command]
pub fn snapshot(state: State<'_, Shared>) -> Snapshot {
    state.0.lock().expect("controller lock").snapshot()
}

#[tauri::command]
pub fn forecast(state: State<'_, Shared>) -> Vec<ForecastPoint> {
    state.0.lock().expect("controller lock").forecast()
}

#[tauri::command]
pub fn trends(state: State<'_, Shared>, days: u32) -> Trends {
    state.0.lock().expect("controller lock").trends(days)
}

#[tauri::command]
pub fn set_preset(app: AppHandle, state: State<'_, Shared>, preset: Preset) -> Res<()> {
    with(&app, &state, |c| c.set_preset(preset))
}

#[tauri::command]
pub fn set_kelvin(app: AppHandle, state: State<'_, Shared>, kelvin: u32) -> Res<()> {
    with(&app, &state, |c| c.set_kelvin(kelvin))
}

#[tauri::command]
pub fn set_wake_time(app: AppHandle, state: State<'_, Shared>, minutes: i32) -> Res<()> {
    with(&app, &state, |c| c.set_wake_time(minutes))
}

#[tauri::command]
pub fn pause(app: AppHandle, state: State<'_, Shared>, minutes: u32) {
    with(&app, &state, |c| c.pause(minutes))
}

#[tauri::command]
pub fn pause_until_sunrise(app: AppHandle, state: State<'_, Shared>) {
    with(&app, &state, |c| c.pause_until_sunrise())
}

#[tauri::command]
pub fn resume(app: AppHandle, state: State<'_, Shared>) {
    with(&app, &state, |c| c.resume())
}

#[tauri::command]
pub fn preview(app: AppHandle, state: State<'_, Shared>, at: Option<DateTime<Utc>>) {
    with(&app, &state, |c| c.preview(at))
}

#[tauri::command]
pub fn toggle_darkroom(app: AppHandle, state: State<'_, Shared>) -> Res<()> {
    with(&app, &state, |c| c.toggle_darkroom())
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, Shared>,
    settings: Settings,
) -> Res<Settings> {
    let saved = with(&app, &state, |c| c.save_settings(settings))?;
    sync_os_integrations(&app, &saved);
    Ok(saved)
}

#[tauri::command]
pub fn update_routines(app: AppHandle, state: State<'_, Shared>, routines: Routines) -> Res<()> {
    with(&app, &state, |c| c.update_routines(routines))
}

#[tauri::command]
pub fn search_places(state: State<'_, Shared>, query: String) -> Vec<PlaceResult> {
    state
        .0
        .lock()
        .expect("controller lock")
        .search_places(&query)
}

#[tauri::command]
pub fn auto_detect(state: State<'_, Shared>) -> Option<PlaceResult> {
    state.0.lock().expect("controller lock").auto_detect()
}

#[tauri::command]
pub fn solar_window(state: State<'_, Shared>, latitude: f64, longitude: f64) -> Res<SolarWindow> {
    state
        .0
        .lock()
        .expect("controller lock")
        .solar_window(latitude, longitude)
}

#[tauri::command]
pub fn foreground_app(state: State<'_, Shared>) -> Option<String> {
    state.0.lock().expect("controller lock").foreground_app()
}

#[tauri::command]
pub fn expand_color_range(app: AppHandle, state: State<'_, Shared>) -> Res<()> {
    sundown_platform::expand_color_range()?;
    with(&app, &state, |c| c.reset_limits());
    Ok(())
}

/// Brings launch-at-login and hotkeys in line with saved settings.
pub fn sync_os_integrations(app: &AppHandle, settings: &Settings) {
    let autostart = app.autolaunch();
    let _ = if settings.launch_at_login {
        autostart.enable()
    } else {
        autostart.disable()
    };
    crate::shortcuts::register(app, &settings.hotkeys);
}
