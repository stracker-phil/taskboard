//! The usage log (catalog `usage-log`, ADR 0078): one JSON line per thing the owner did, in
//! `<log dir>/usage/usage-YYYY-MM.jsonl`, written off the main thread. Lines carry ids and kinds only, never
//! what the owner typed or what Jira holds (`.claude/rules/no-issue-data-on-disk.md`).

mod event;
mod files;
mod writer;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, State};

use event::usage_id;
pub use event::{LaunchHow, UsageEvent, Via, WindowAction};
use writer::Writer;

use crate::error::{AppError, AppResult};

/// The app's usage log, kept as Tauri state; recording is a no-op while the owner switched it off.
pub struct UsageLog {
    dir: PathBuf,
    enabled: AtomicBool,
    writer: Writer,
}

impl UsageLog {
    /// Starts the writer and drops the files older than 12 months.
    pub fn start(dir: PathBuf, enabled: bool) -> Self {
        files::prune(&dir, chrono::Local::now().date_naive());
        Self {
            writer: Writer::start(dir.clone()),
            dir,
            enabled: AtomicBool::new(enabled),
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn record(&self, event: UsageEvent) {
        if self.enabled.load(Ordering::Relaxed) {
            self.writer.send(event::line(&event, chrono::Local::now()));
        }
    }

    /// Writes what is still queued; at quit.
    pub fn close(&self) {
        self.writer.close();
    }
}

/// Records on the app's log, once it is managed; before that the event is dropped.
pub fn record(app: &AppHandle, event: UsageEvent) {
    if let Some(log) = app.try_state::<UsageLog>() {
        log.record(event);
    }
}

/// A command the owner ran from outside the page (menu bar, notification, link, CLI).
pub fn record_command(app: &AppHandle, id: &str, via: Via) {
    record(
        app,
        UsageEvent::Command {
            id: usage_id(id),
            via,
        },
    );
}

/// What the page saw the owner do: commands by key or palette, views, overlays and error kinds
/// (`UsageEvent::from_page`).
#[tauri::command]
pub fn usage_record(log: State<'_, UsageLog>, event: UsageEvent) {
    if let Some(event) = event.from_page() {
        log.record(event);
    }
}

/// Writes what is still queued and ends the writer; at quit.
pub fn close(app: &AppHandle) {
    if let Some(log) = app.try_state::<UsageLog>() {
        log.close();
    }
}

/// Shows the usage folder in Finder.
pub fn show_folder(app: &AppHandle) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let io = |e: &dyn std::fmt::Display| AppError::Io(e.to_string());
    let dir = &app.state::<UsageLog>().dir;
    burrow_core::fs::create_private_dir(dir).map_err(|e| io(&e))?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| io(&e))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use serde_json::json;

    use super::*;

    fn month_file(dir: &std::path::Path) -> PathBuf {
        dir.join(files::file_name(chrono::Local::now().date_naive()))
    }

    fn lines(dir: &std::path::Path) -> Vec<serde_json::Value> {
        std::fs::read_to_string(month_file(dir))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn palette_command(id: &str) -> UsageEvent {
        UsageEvent::Command {
            id: id.into(),
            via: Via::Palette,
        }
    }

    #[test]
    fn recorded_events_land_as_lines_in_the_current_months_file() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("usage");
        let log = UsageLog::start(dir.clone(), true);

        log.record(palette_command("sync:refresh"));
        log.record(UsageEvent::Quit);
        log.close();

        let lines = lines(&dir);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["event"], json!("command"));
        assert_eq!(lines[0]["id"], json!("sync:refresh"));
        assert_eq!(lines[0]["via"], json!("palette"));
        assert_eq!(lines[1]["event"], json!("quit"));
    }

    #[test]
    fn nothing_is_written_while_recording_is_off() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("usage");
        let log = UsageLog::start(dir.clone(), false);

        log.record(palette_command("sync:refresh"));
        log.close();

        assert!(!month_file(&dir).exists());
    }

    #[test]
    fn recording_can_be_switched_on_and_off_while_running() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("usage");
        let log = UsageLog::start(dir.clone(), true);

        log.record(palette_command("first"));
        log.set_enabled(false);
        log.record(palette_command("skipped"));
        log.set_enabled(true);
        log.record(palette_command("last"));
        log.close();

        let ids: Vec<_> = lines(&dir).iter().map(|l| l["id"].clone()).collect();
        assert_eq!(ids, [json!("first"), json!("last")]);
    }

    #[test]
    fn the_file_is_private_to_the_owner_and_so_is_the_folder() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("usage");
        let log = UsageLog::start(dir.clone(), true);

        log.record(UsageEvent::Quit);
        log.close();

        let mode =
            |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&month_file(&dir)), 0o600);
        assert_eq!(mode(&dir), 0o700);
    }

    #[test]
    fn lines_are_appended_to_what_the_file_already_holds() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("usage");
        for id in ["one", "two"] {
            let log = UsageLog::start(dir.clone(), true);
            log.record(palette_command(id));
            log.close();
        }

        let ids: Vec<_> = lines(&dir).iter().map(|l| l["id"].clone()).collect();
        assert_eq!(ids, [json!("one"), json!("two")]);
    }

    #[test]
    fn starting_deletes_files_older_than_twelve_months() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("usage");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("usage-2001-01.jsonl"), "{}\n").unwrap();
        std::fs::write(dir.join("notes.txt"), "keep").unwrap();

        let log = UsageLog::start(dir.clone(), true);
        log.close();

        assert!(!dir.join("usage-2001-01.jsonl").exists());
        assert!(dir.join("notes.txt").exists());
    }
}
