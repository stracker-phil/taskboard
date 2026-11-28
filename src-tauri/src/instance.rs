//! A new process and the running Taskboard: handing a launch over, taking the instance lock, and
//! asking the running app on behalf of a subcommand.

use std::fs::File;
use std::path::Path;
use std::time::Duration;

use crate::ipc::{self, Forward, IpcError, IpcMessage};
use crate::{cli, fail};

const LOCK_NAME: &str = "taskboard.lock";
const LOCK_POLL: Duration = Duration::from_millis(200);
const LOCK_POLLS: u32 = 25;

/// Exits when a running instance takes the message; otherwise returns the instance lock, held for the
/// app's lifetime so two launches that both find no listener can't both start. Exits when the lock
/// cannot be taken at all: without it a second process could open and repair the data beside the owner.
pub fn forward_or_lock(config_dir: &Path, socket: &Path, message: &IpcMessage) -> File {
    forward(socket, message);
    match lock_instance(config_dir) {
        Ok(Some(lock)) => lock,
        Ok(None) => forward_to_starting_instance(socket, message),
        Err(e) => fail(&format!("Cannot lock the Taskboard instance: {e}")),
    }
}

/// `None` when another process holds the lock.
fn lock_instance(dir: &Path) -> std::io::Result<Option<File>> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK_NAME))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Exits when a running instance answers or refuses the message; returns when none is listening.
fn forward(socket: &Path, message: &IpcMessage) {
    match ipc::try_forward(socket, message) {
        Ok(Forward::Delivered) => std::process::exit(0),
        Ok(Forward::NoInstance) => {}
        Ok(Forward::Rejected) => fail("The running Taskboard did not accept the request"),
        Err(e) => fail(&format!("Could not reach the running Taskboard: {e}")),
    }
}

/// The lock holder may still be starting up and not listen yet.
fn forward_to_starting_instance(socket: &Path, message: &IpcMessage) -> ! {
    for _ in 0..LOCK_POLLS {
        std::thread::sleep(LOCK_POLL);
        forward(socket, message);
    }
    fail("Another Taskboard is starting but does not answer")
}

/// Sends a subcommand's message to the running app and prints its answer; returns the exit code, or
/// `None` when nothing listens.
pub fn ask(socket: &Path, message: &IpcMessage, json: bool) -> Option<i32> {
    let reply = match ipc::request(socket, message.clone()) {
        Ok(Some(reply)) => reply,
        Ok(None) => return None,
        Err(e) => fail(&format!("Could not reach the running Taskboard: {e}")),
    };
    match reply.into_result() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;

    #[test]
    fn a_free_folder_gives_the_lock() {
        let dir = temp_config_dir();

        let lock = lock_instance(dir.path()).unwrap();

        assert!(lock.is_some());
        assert!(dir.path().join(LOCK_NAME).is_file());
    }

    #[test]
    fn while_the_lock_is_held_a_second_call_gets_none() {
        let dir = temp_config_dir();
        let held = lock_instance(dir.path()).unwrap();

        let second = lock_instance(dir.path()).unwrap();

        assert!(held.is_some());
        assert!(second.is_none());
    }

    #[test]
    fn the_lock_can_be_taken_again_once_the_holder_is_gone() {
        let dir = temp_config_dir();
        drop(lock_instance(dir.path()).unwrap());

        assert!(lock_instance(dir.path()).unwrap().is_some());
    }

    #[test]
    fn a_folder_that_does_not_exist_is_an_error() {
        let dir = temp_config_dir();

        let result = lock_instance(&dir.path().join("missing"));

        assert!(result.is_err());
    }
}
