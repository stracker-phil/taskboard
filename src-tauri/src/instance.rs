//! A new process and the running Taskboard: handing a launch over or taking the instance lock.

use std::path::Path;

use burrow_core::cli::{fail, launch_failure};
use burrow_core::instance::{self, InstanceLock, Launch, Timeouts};

use crate::PRODUCT;
use crate::ipc::{IpcMessage, TIMEOUT};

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
        Err(e) => fail(&launch_failure(&e, PRODUCT)),
    }
}
