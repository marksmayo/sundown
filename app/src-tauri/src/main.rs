// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `sundown --reset` restores every display's colours and exits: the
    // escape hatch if a crash ever leaves a screen tinted.
    if std::env::args().any(|a| a == "--reset") {
        let errors = sundown_app::reset_displays();
        for e in &errors {
            eprintln!("sundown: {e}");
        }
        std::process::exit(if errors.is_empty() { 0 } else { 1 });
    }
    sundown_app::run();
}
