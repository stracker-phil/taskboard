//! The Settings window: built on first use and hidden on close, so it reopens on the page it showed.

use std::sync::LazyLock;

use burrow_tauri::settings_window::SettingsWindow;
use burrow_tauri::window::bring_to_front;
use tauri::AppHandle;

use super::DEV_PREFIX;
use crate::events::OPEN_SETTINGS_EVENT;

const LABEL: &str = "settings";

pub static WINDOW: LazyLock<SettingsWindow> = LazyLock::new(|| {
    SettingsWindow::new(
        LABEL,
        "Settings",
        "src/windows/settings/index.html",
        OPEN_SETTINGS_EVENT,
    )
});

/// Shows Settings at `page` when given (else where it was) and brings it forward.
pub fn open(app: &AppHandle, page: Option<&str>) {
    super::record(app, LABEL, crate::usage::WindowAction::Open);
    if let Some(window) = WINDOW.open(app, page) {
        bring_to_front(&window, DEV_PREFIX);
    }
}
