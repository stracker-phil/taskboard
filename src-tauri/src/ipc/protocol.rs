//! Taskboard's side of the socket's wire format (Burrow's `ipc` frames it): the messages, the error a
//! failed request sends back, and how long either side waits.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorKind};
use crate::views::Layout;

/// Every request another process can make. Each CLI subcommand is one message; `remote::handle`
/// dispatches them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum IpcMessage {
    /// Another launch: bring the window to the front unless `hidden`.
    Activate {
        #[serde(default)]
        hidden: bool,
    },
    Error {
        message: String,
    },
    /// Shows the window; `focus` also brings it to the front.
    Show {
        focus: bool,
    },
    Hide,
    Quit,
    Status,
    /// Opens an issue by its key (`taskboard open NW-12`).
    Open {
        key: String,
        /// In a new tab; absent from older senders (Daybook's `open <KEY>`).
        #[serde(default)]
        new_tab: bool,
    },
    /// Queues a sync (`taskboard sync [--full]`).
    Sync {
        #[serde(default)]
        full: bool,
    },
    /// The tracked Spaces (`taskboard spaces`).
    Spaces,
    /// Home's lists and the Spaces' filter lists, or one Space's (`taskboard filters`).
    Filters {
        space: Option<String>,
    },
    /// A level's views, or the current level's (`taskboard views`).
    Views {
        level: Option<String>,
    },
    /// Opens a level at a view, or at its last one (`taskboard go`).
    Go {
        level: String,
        view: Option<String>,
        /// In a new tab; absent from older senders.
        #[serde(default)]
        new_tab: bool,
    },
    /// Sets or flips the current view's Me chip (`taskboard me`).
    Me {
        on: Option<bool>,
    },
    /// Shows the current view as a list, a board or a table (`taskboard layout`).
    Layout {
        layout: Layout,
    },
    /// Cached issues by key or text, as the palette finds them (`taskboard search`).
    Search {
        text: String,
    },
    /// The issue the active tab shows, or with `all` what every tab shows (`taskboard current`).
    Current {
        #[serde(default)]
        all: bool,
    },
    /// Empties the Jira mirror and fetches it again (`taskboard reset-cache`).
    ResetCache,
    /// Changes the fake Jira's demo site (`taskboard dev drift`).
    #[cfg(debug_assertions)]
    DevDrift,
    /// Serves `count` generated issues from the fake Jira and syncs them (`taskboard dev seed-synthetic`).
    #[cfg(debug_assertions)]
    DevSeedSynthetic {
        count: usize,
    },
    /// Runs JavaScript in the window (used by scripts/dev to drive the UI).
    #[cfg(debug_assertions)]
    Eval {
        js: String,
    },
}

impl IpcMessage {
    /// The message type for logs; never its contents (scripts).
    /// A command line request, not an activation, a launch error or a dev hook.
    pub fn is_request(&self) -> bool {
        match self {
            IpcMessage::Activate { .. } | IpcMessage::Error { .. } => false,
            #[cfg(debug_assertions)]
            IpcMessage::DevDrift
            | IpcMessage::DevSeedSynthetic { .. }
            | IpcMessage::Eval { .. } => false,
            _ => true,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            IpcMessage::Activate { .. } => "Activate",
            IpcMessage::Error { .. } => "Error",
            IpcMessage::Show { .. } => "Show",
            IpcMessage::Hide => "Hide",
            IpcMessage::Quit => "Quit",
            IpcMessage::Status => "Status",
            IpcMessage::Open { .. } => "Open",
            IpcMessage::Sync { .. } => "Sync",
            IpcMessage::Spaces => "Spaces",
            IpcMessage::Filters { .. } => "Filters",
            IpcMessage::Views { .. } => "Views",
            IpcMessage::Go { .. } => "Go",
            IpcMessage::Me { .. } => "Me",
            IpcMessage::Layout { .. } => "Layout",
            IpcMessage::Search { .. } => "Search",
            IpcMessage::Current { .. } => "Current",
            IpcMessage::ResetCache => "ResetCache",
            #[cfg(debug_assertions)]
            IpcMessage::DevDrift => "DevDrift",
            #[cfg(debug_assertions)]
            IpcMessage::DevSeedSynthetic { .. } => "DevSeedSynthetic",
            #[cfg(debug_assertions)]
            IpcMessage::Eval { .. } => "Eval",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activations_and_launch_errors_are_not_requests() {
        for message in [
            IpcMessage::Activate { hidden: false },
            IpcMessage::Activate { hidden: true },
            IpcMessage::Error {
                message: "no instance".into(),
            },
        ] {
            assert!(!message.is_request(), "{message:?}");
        }
    }

    #[cfg(debug_assertions)]
    #[test]
    fn dev_hooks_are_not_requests() {
        for message in [
            IpcMessage::DevDrift,
            IpcMessage::DevSeedSynthetic { count: 3 },
            IpcMessage::Eval { js: "1".into() },
        ] {
            assert!(!message.is_request(), "{message:?}");
        }
    }

    #[test]
    fn command_line_messages_are_requests() {
        for message in [
            IpcMessage::Show { focus: true },
            IpcMessage::Hide,
            IpcMessage::Quit,
            IpcMessage::Status,
            IpcMessage::Open {
                key: "NW-1".into(),
                new_tab: false,
            },
            IpcMessage::Sync { full: false },
            IpcMessage::Go {
                level: "home".into(),
                view: None,
                new_tab: false,
            },
            IpcMessage::Search {
                text: "plan".into(),
            },
            IpcMessage::ResetCache,
        ] {
            assert!(message.is_request(), "{message:?}");
        }
    }
}

/// Why a request failed, as its sender sees it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct IpcError {
    pub kind: ErrorKind,
    pub message: String,
}

impl IpcError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The answer to a line that is no message this build knows.
    pub fn unknown_request() -> Self {
        Self::new(
            ErrorKind::InvalidInput,
            "The running Taskboard does not know this request; it may be older than this command",
        )
    }
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<AppError> for IpcError {
    fn from(e: AppError) -> Self {
        Self::new(e.kind(), e.to_string())
    }
}

/// What handling a message produced: a JSON result, or an error for the sender.
pub type HandlerResult = Result<serde_json::Value, IpcError>;

/// How long either side waits for the other.
pub const TIMEOUT: Duration = Duration::from_secs(5);
