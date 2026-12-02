//! The bus inside the app: the app is its host, menus spawn commands, the page runs them with
//! `run_command`.

use burrow_core::bus;
use burrow_core::log_text::sanitize_log_text;
use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult};

/// The app's commands, registered once at startup and kept as Tauri state.
pub type Bus = bus::CommandBus<AppHandle, AppError>;

/// A command of the app's bus, built with `Command::new(id, title)`, then its flags and its work.
pub type Command = bus::Command<AppHandle, AppError>;

/// An empty bus whose failures from menus and other callers without a reply are logged once.
pub fn new() -> Bus {
    Bus::new(|_, id, error| log::error!("{} failed: {error}", sanitize_log_text(id)))
}

/// Runs a command without waiting for it (menu items).
pub fn spawn(app: &AppHandle, id: &str) {
    let app = app.clone();
    let id = id.to_string();
    tauri::async_runtime::spawn(async move {
        app.state::<Bus>().run(app.clone(), &id).await;
    });
}

/// The page runs commands by id; a failure comes back as the error.
#[tauri::command]
pub async fn run_command(app: AppHandle, id: String) -> AppResult<()> {
    let work = app.state::<Bus>().start(app.clone(), &id)?;
    work.await
}
