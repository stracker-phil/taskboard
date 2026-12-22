//! The usage log (catalog `usage-log`, ADR 0078) on Burrow's `usage`: one JSON line per thing the owner did,
//! in `<log dir>/usage/usage-YYYY-MM.jsonl`. Lines carry ids and kinds only, never what the owner typed or
//! what Jira holds (`.claude/rules/no-issue-data-on-disk.md`).

use burrow_core::usage::UsageSource;
pub use burrow_core::usage::{UsageEvent, Via, WindowAction};
use burrow_tauri::folders::reveal;
use burrow_tauri::usage::folder;
pub use burrow_tauri::usage::{launch_how, record, record_command, set_enabled};
use tauri::AppHandle;

use crate::error::AppResult;

const SOURCE: UsageSource = UsageSource {
    app: "taskboard",
    build: env!("CARGO_PKG_VERSION"),
};

/// Starts the log, recording while `enabled` (Settings → Privacy & Data).
pub fn manage(app: &AppHandle, enabled: bool) {
    burrow_tauri::usage::manage(app, SOURCE, enabled);
}

/// What the page saw the owner do: commands by key or palette, views, overlays and error kinds.
#[tauri::command]
pub fn usage_record(app: AppHandle, event: UsageEvent) {
    burrow_tauri::usage::record_from_page(&app, event);
}

/// Shows the usage folder in Finder.
pub async fn show_folder(app: AppHandle) -> AppResult<()> {
    crate::folders::on_blocking_pool(move || reveal(&folder(&app)?)).await
}
