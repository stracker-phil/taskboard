//! The messages a second `taskboard` process sends the running app, and their answers. The socket itself
//! (binding, serving, forwarding, asking) is Burrow's `ipc`; `instance.rs` and `remote/` use it.

mod protocol;
#[cfg(test)]
mod tests;

pub use protocol::{HandlerResult, IpcError, IpcMessage, TIMEOUT, unknown_request};
