//! Panics in the log by thread and place only: Burrow's hook adds the message, which can quote an issue
//! (`.claude/rules/no-issue-data-on-disk.md`).

use std::panic::{self, PanicHookInfo};

/// Starts Burrow's log and replaces the panic hook it installs; stderr still gets Rust's own report.
pub fn start_log(level: log::LevelFilter) {
    let print = panic::take_hook();
    burrow_tauri::log::start(level);
    panic::set_hook(Box::new(move |info| {
        log::error!("{}", describe(info));
        print(info);
    }));
}

pub fn describe(info: &PanicHookInfo) -> String {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("unnamed");
    match info.location() {
        Some(at) => format!("Panic in thread {name} at {at}"),
        None => format!("Panic in thread {name}"),
    }
}
