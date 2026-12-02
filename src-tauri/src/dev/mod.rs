//! Debug-build conveniences for driving the app from scripts/dev: `burrow_tauri::dev` under Taskboard's
//! prefix, and the fake Jira (`fake.rs`). Only compiled into debug builds (`#[cfg(debug_assertions)]` on the
//! module and its call sites).

mod fake;

pub use fake::{drift, seed_synthetic, start_fake_jira};

const PREFIX: &str = "TASKBOARD";

/// `TASKBOARD_BACKGROUND=1` keeps the windows from taking focus.
pub fn background() -> bool {
    burrow_tauri::dev::background(PREFIX)
}

/// Runs JavaScript sent by `scripts/dev/js.sh` in the main window, or in another one named by a first
/// line `@<label>`.
pub fn eval(app: &tauri::AppHandle, js: &str) {
    burrow_tauri::dev::eval(app, crate::window::MAIN, js);
}

/// `TASKBOARD_WINDOW_FRAME="x,y,width,height"` (logical points) places the main window.
pub fn apply_window_frame(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let (Some(frame), Some(window)) = (
        burrow_tauri::dev::window_frame(PREFIX),
        app.get_webview_window(crate::window::MAIN),
    ) {
        burrow_tauri::dev::place(&window, frame);
    }
}
