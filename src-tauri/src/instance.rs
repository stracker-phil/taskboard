//! A new process and the running Taskboard: handing a launch over or taking the instance lock, and
//! asking the running app on behalf of a subcommand (Burrow's `instance` and `ipc`, in Taskboard's
//! words).

use std::path::Path;

use burrow_core::instance::{self, InstanceLock, Launch, LaunchError, Timeouts};
use burrow_core::ipc;

use crate::ipc::{IpcError, IpcMessage, TIMEOUT};
use crate::{cli, fail};

const LOCK_NAME: &str = "taskboard.lock";
const TIMEOUTS: Timeouts = Timeouts {
    reply: TIMEOUT,
    startup: TIMEOUT,
};

/// Exits when a running instance takes the message; otherwise returns the instance lock, held for the
/// app's lifetime. Never starts unlocked: a second process could then repair the data beside the owner.
pub fn forward_or_lock(config_dir: &Path, socket: &Path, message: &IpcMessage) -> InstanceLock {
    match instance::forward_or_lock(config_dir, LOCK_NAME, socket, message, TIMEOUTS) {
        Ok(Launch::Forwarded) => std::process::exit(0),
        Ok(Launch::Owner(lock)) => lock,
        Err(LaunchError::Rejected) => fail("The running Taskboard did not accept the request"),
        Err(LaunchError::Unreachable(e)) => {
            fail(&format!("Could not reach the running Taskboard: {e}"))
        }
        Err(LaunchError::Lock(e)) => fail(&format!("Cannot lock the Taskboard instance: {e}")),
        Err(LaunchError::NoAnswer) => fail("Another Taskboard is starting but does not answer"),
    }
}

/// Sends a subcommand's message to the running app and prints its answer; returns the exit code, or
/// `None` when nothing listens.
pub fn ask(socket: &Path, message: &IpcMessage, json: bool) -> Option<i32> {
    let outcome = match ipc::request::<_, serde_json::Value, IpcError>(socket, message, TIMEOUT) {
        Ok(Some(outcome)) => outcome,
        Ok(None) => return None,
        Err(e) => fail(&format!("Could not reach the running Taskboard: {e}")),
    };
    match outcome {
        Ok(result) => {
            print_result(message, &result, json);
            Some(0)
        }
        Err(error) => {
            print_error(&error, json);
            Some(1)
        }
    }
}

fn print_error(error: &IpcError, json: bool) {
    if json {
        println!("{}", serde_json::to_value(error).unwrap_or_default());
    } else {
        eprintln!("{}", error.message);
    }
}

fn print_result(message: &IpcMessage, result: &serde_json::Value, json: bool) {
    if json {
        if !result.is_null() {
            println!("{result}");
        }
        return;
    }
    match cli::reply::render(message, result) {
        Ok(Some(text)) => println!("{text}"),
        Ok(None) => {}
        Err(e) => fail(&e),
    }
}
