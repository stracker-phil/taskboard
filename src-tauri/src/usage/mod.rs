//! The usage log (catalog `usage-log`, ADR 0078) on Burrow's `usage`: one JSON line per thing the owner did,
//! in `<log dir>/usage/usage-YYYY-MM.jsonl`. Lines carry ids and kinds only, never what the owner typed or
//! what Jira holds (`.claude/rules/no-issue-data-on-disk.md`).

pub use burrow_core::usage::{LaunchHow, UsageEvent, Via, WindowAction};
use burrow_core::usage::{UsageLog, UsageSource};
pub use burrow_tauri::usage::{close, record};
use tauri::{AppHandle, Manager, State};

use crate::error::{AppError, AppResult};

const SOURCE: UsageSource = UsageSource {
    app: "taskboard",
    build: env!("CARGO_PKG_VERSION"),
};

/// Starts the log, recording while `enabled` (Settings → Privacy & Data).
pub fn manage(app: &AppHandle, enabled: bool) {
    burrow_tauri::usage::manage(app, SOURCE, enabled);
}

/// A command the owner ran from outside the page (menu bar, notification, link, CLI).
pub fn record_command(app: &AppHandle, id: &str, via: Via) {
    let id = id.to_string();
    record(app, UsageEvent::Command { id, via });
}

/// Starts or stops recording at once.
pub fn set_enabled(app: &AppHandle, on: bool) {
    if let Some(log) = app.try_state::<UsageLog>() {
        log.set_enabled(on);
    }
}

/// What the page saw the owner do: commands by key or palette, views, overlays and error kinds.
#[tauri::command]
pub fn usage_record(log: State<'_, UsageLog>, event: UsageEvent) {
    log.record_from_page(event);
}

/// Shows the usage folder in Finder.
pub fn show_folder(app: &AppHandle) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let io = |e: &dyn std::fmt::Display| AppError::Io(e.to_string());
    let log = app
        .try_state::<UsageLog>()
        .ok_or_else(|| io(&"no usage log"))?;
    let dir = log.dir();
    burrow_core::fs::create_private_dir(dir).map_err(|e| io(&e))?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| io(&e))
}
