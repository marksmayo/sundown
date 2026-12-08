//! The menu bar / system tray icon and its menu.

use crate::Shared;
use sundown_core::status::Status;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

const TRAY_ID: &str = "sundown";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Sundown", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Disable for an hour", true, None::<&str>)?;
    let sunrise = MenuItem::with_id(app, "sunrise", "Disable until sunrise", true, None::<&str>)?;
    let movie = MenuItem::with_id(app, "movie", "Movie mode (2.5 hours)", true, None::<&str>)?;
    let app_toggle = MenuItem::with_id(app, "app", "Disable for current app", true, None::<&str>)?;
    let resume = MenuItem::with_id(app, "resume", "Resume", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Sundown", true, None::<&str>)?;
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &sep()?,
            &pause,
            &sunrise,
            &movie,
            &app_toggle,
            &resume,
            &sep()?,
            &settings,
            &quit,
        ],
    )?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("bundled icon"))
        .tooltip("Sundown")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show(app, None),
            "settings" => show(app, Some("settings")),
            "quit" => app.exit(0),
            id => act(app, id),
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle(), None);
            }
        })
        .build(app)?;
    Ok(())
}

fn act(app: &AppHandle, id: &str) {
    let state = app.state::<Shared>();
    let mut c = state.0.lock().expect("controller lock");
    match id {
        "pause" => c.pause(60),
        "sunrise" => c.pause_until_sunrise(),
        "movie" => c.toggle_movie_mode(),
        "resume" => c.resume(),
        "app" => {
            if let Some(name) = c.foreground_app() {
                let mut s = c.engine().settings().clone();
                if !s
                    .disabled_apps
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(&name))
                {
                    s.disabled_apps.push(name);
                    let _ = c.save_settings(s);
                }
            }
        }
        _ => {}
    }
    let status = c.status();
    drop(c);
    update(app, &status);
    let _ = app.emit("status", &status);
}

/// Shows the main window, optionally on a given view.
pub fn show(app: &AppHandle, view: Option<&str>) {
    if let Some(w) = app.get_webview_window("main") {
        if let Some(view) = view {
            let _ = w.eval(format!("location.hash = '#{view}'; location.reload();"));
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Keeps the tray tooltip in step with the status.
pub fn update(app: &AppHandle, status: &Status) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(status.tooltip()));
    }
}
