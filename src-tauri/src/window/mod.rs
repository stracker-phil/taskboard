//! The app's windows: the main window here, Settings in `settings`. Closing either hides it; the app keeps
//! running until it quits (ADR 0016).

pub mod settings;

use burrow_tauri::window::MainWindow;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

#[cfg(debug_assertions)]
pub use burrow_tauri::window::reload_focused;
pub use burrow_tauri::window::{close_focused, focused_label};

use crate::events::TOGGLE_SIDEBAR_EVENT;
use crate::sync::schedule::Focus;
use crate::usage::{UsageEvent, WindowAction};

/// The main window's label.
pub const MAIN: &str = "main";

/// The prefix of Taskboard's debug-build variables (`TASKBOARD_BACKGROUND`).
pub const DEV_PREFIX: &str = "TASKBOARD";

const MAIN_WINDOW: MainWindow = MainWindow::new(DEV_PREFIX);

/// Unminimizes and focuses a window other than the main one (Settings); skipped with `TASKBOARD_BACKGROUND=1`
/// in debug builds so scripts/dev never steal focus.
fn bring_to_front(window: &WebviewWindow) {
    #[cfg(debug_assertions)]
    if burrow_tauri::dev::background(DEV_PREFIX) {
        return;
    }
    // Failing only means the window is gone; there is nothing left to bring forward.
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// Records a window opening, coming to the front or closing.
pub fn record(app: &AppHandle, label: &str, action: WindowAction) {
    let event = UsageEvent::Window {
        name: label.to_string(),
        action,
    };
    crate::usage::record(app, event);
}

/// A window came to the front or went behind: recorded, and the main window's tells the sync schedule.
pub fn focused(app: &AppHandle, label: &str, focused: bool) {
    if focused {
        record(app, label, WindowAction::Focus);
    }
    if label == MAIN
        && let Some(focus) = app.try_state::<Focus>()
    {
        focus.set(focused);
    }
}

fn record_opened(app: &AppHandle) {
    if !main_visible(app) {
        record(app, MAIN, WindowAction::Open);
    }
}

/// Shows the hidden or minimized main window and brings it to the front.
pub fn show_main(app: &AppHandle) {
    record_opened(app);
    MAIN_WINDOW.show(app);
}

/// Shows the main window without bringing the app to the front.
pub fn show_main_in_background(app: &AppHandle) {
    record_opened(app);
    MAIN_WINDOW.show_in_background(app);
}

pub fn main_visible(app: &AppHandle) -> bool {
    MAIN_WINDOW.visible(app)
}

pub fn hide_main(app: &AppHandle) {
    MAIN_WINDOW.hide(app);
}

/// Hides the main window or Settings on close and returns true, so the close doesn't proceed.
pub fn close_requested(app: &AppHandle, label: &str) -> bool {
    record(app, label, WindowAction::Close);
    if label == MAIN {
        hide_main(app);
        return true;
    }
    settings::WINDOW.close_requested(app, label)
}

/// Shows the main window and asks its page to run one of its own commands (`page:<id>` from the menus).
pub fn run_page_command(app: &AppHandle, id: &str) {
    MAIN_WINDOW.run_page_command(app, id);
}

/// Shows the main window and shows or hides its sidebar.
pub fn toggle_sidebar(app: &AppHandle) {
    show_main(app);
    if let Err(e) = app.emit_to(MAIN, TOGGLE_SIDEBAR_EVENT, ()) {
        log::warn!("Couldn't toggle the sidebar: {e}");
    }
}
