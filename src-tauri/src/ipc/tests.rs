use std::path::{Path, PathBuf};

use burrow_core::instance::InstanceLock;
use burrow_core::ipc::Handler;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use super::*;
use crate::error::{AppError, ErrorKind};
use crate::test_support::temp_config_dir;
use crate::views::Layout;

struct Answering {
    seen: mpsc::UnboundedSender<IpcMessage>,
}

impl Handler for Answering {
    type Message = IpcMessage;
    type Result = serde_json::Value;
    type Error = IpcError;

    fn kind(message: &IpcMessage) -> &'static str {
        message.kind()
    }

    async fn handle(&self, message: IpcMessage) -> Result<serde_json::Value, IpcError> {
        let _ = self.seen.send(message.clone());
        match message {
            IpcMessage::Error { message } => Err(IpcError::new(
                ErrorKind::InvalidInput,
                format!("failed: {message}"),
            )),
            other => Ok(serde_json::json!({ "handled": other.kind() })),
        }
    }

    fn malformed(&self) -> IpcError {
        IpcError::unknown_request()
    }
}

struct Served {
    socket: PathBuf,
    seen: mpsc::UnboundedReceiver<IpcMessage>,
    _lock: InstanceLock,
}

fn serve_answering(dir: &Path) -> Served {
    let socket = dir.join("tb.sock");
    let lock = burrow_core::instance::lock(dir, "tb.lock")
        .unwrap()
        .unwrap();
    let listener = burrow_core::ipc::bind(&socket, &lock).unwrap();
    let (seen_tx, seen) = mpsc::unbounded_channel();
    tokio::spawn(burrow_core::ipc::serve(
        listener,
        Answering { seen: seen_tx },
        TIMEOUT,
    ));
    Served {
        socket,
        seen,
        _lock: lock,
    }
}

async fn ask(socket: &Path, message: IpcMessage) -> Result<serde_json::Value, IpcError> {
    let socket = socket.to_path_buf();
    tokio::task::spawn_blocking(move || {
        burrow_core::ipc::request::<_, serde_json::Value, IpcError>(&socket, &message, TIMEOUT)
    })
    .await
    .unwrap()
    .unwrap()
    .expect("an instance is listening")
}

/// Sends raw bytes and returns the reply line the server writes before closing, as JSON.
async fn raw_reply(socket: &Path, bytes: &[u8]) -> serde_json::Value {
    let mut stream = tokio::net::UnixStream::connect(socket).await.unwrap();
    stream.write_all(bytes).await.unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await.unwrap();
    serde_json::from_str(reply.trim()).unwrap()
}

#[tokio::test]
async fn a_request_returns_the_handler_result() {
    let dir = temp_config_dir();
    let served = serve_answering(dir.path());

    let result = ask(&served.socket, IpcMessage::Activate { hidden: false }).await;

    assert_eq!(result, Ok(serde_json::json!({ "handled": "Activate" })));
}

#[tokio::test]
async fn an_open_request_reaches_the_handler_with_its_key() {
    let dir = temp_config_dir();
    let mut served = serve_answering(dir.path());
    let message = IpcMessage::Open {
        key: "NW-12".into(),
        new_tab: false,
    };

    let result = ask(&served.socket, message.clone()).await;

    assert_eq!(result, Ok(serde_json::json!({ "handled": "Open" })));
    assert_eq!(served.seen.recv().await, Some(message));
}

#[tokio::test]
async fn a_sync_request_reaches_the_handler_with_its_flag() {
    let dir = temp_config_dir();
    let mut served = serve_answering(dir.path());
    let message = IpcMessage::Sync { full: true };

    ask(&served.socket, message.clone()).await.unwrap();

    assert_eq!(served.seen.recv().await, Some(message));
}

#[tokio::test]
async fn a_failing_request_returns_the_handler_error() {
    let dir = temp_config_dir();
    let served = serve_answering(dir.path());

    let result = ask(
        &served.socket,
        IpcMessage::Error {
            message: "x".into(),
        },
    )
    .await;

    assert_eq!(
        result,
        Err(IpcError::new(ErrorKind::InvalidInput, "failed: x"))
    );
}

#[tokio::test]
async fn a_failed_reply_carries_the_error_kind_and_message_on_the_wire() {
    let dir = temp_config_dir();
    let served = serve_answering(dir.path());

    let reply = raw_reply(
        &served.socket,
        b"{\"id\":\"7\",\"message\":{\"type\":\"error\",\"message\":\"x\"}}\n",
    )
    .await;

    assert_eq!(
        reply,
        serde_json::json!({
            "id": "7",
            "ok": false,
            "result": null,
            "error": { "kind": "invalid_input", "message": "failed: x" }
        })
    );
}

#[tokio::test]
async fn a_malformed_line_gets_the_unknown_request_error_and_reaches_no_handler() {
    let dir = temp_config_dir();
    let mut served = serve_answering(dir.path());

    let reply = raw_reply(&served.socket, b"{\"type\": nope\n").await;

    assert_eq!(
        reply,
        serde_json::json!({
            "id": "",
            "ok": false,
            "result": null,
            "error": serde_json::to_value(IpcError::unknown_request()).unwrap()
        })
    );
    assert_eq!(IpcError::unknown_request().kind, ErrorKind::InvalidInput);

    ask(&served.socket, IpcMessage::Hide).await.unwrap();
    assert_eq!(served.seen.recv().await, Some(IpcMessage::Hide));
}

#[tokio::test]
async fn a_request_with_an_unknown_message_type_gets_the_unknown_request_error_under_its_id() {
    let dir = temp_config_dir();
    let mut served = serve_answering(dir.path());

    let reply = raw_reply(
        &served.socket,
        b"{\"id\":\"7\",\"message\":{\"type\":\"teleport\"}}\n",
    )
    .await;

    assert_eq!(
        reply,
        serde_json::json!({
            "id": "7",
            "ok": false,
            "result": null,
            "error": { "kind": "invalid_input", "message": IpcError::unknown_request().message }
        })
    );

    ask(&served.socket, IpcMessage::Hide).await.unwrap();
    assert_eq!(served.seen.recv().await, Some(IpcMessage::Hide));
}

#[test]
fn messages_have_their_wire_shape() {
    let mut cases = vec![
        (
            IpcMessage::Activate { hidden: true },
            serde_json::json!({ "type": "activate", "hidden": true }),
        ),
        (
            IpcMessage::Error {
                message: "boom".into(),
            },
            serde_json::json!({ "type": "error", "message": "boom" }),
        ),
        (
            IpcMessage::Show { focus: true },
            serde_json::json!({ "type": "show", "focus": true }),
        ),
        (IpcMessage::Hide, serde_json::json!({ "type": "hide" })),
        (IpcMessage::Quit, serde_json::json!({ "type": "quit" })),
        (IpcMessage::Status, serde_json::json!({ "type": "status" })),
        (
            IpcMessage::Open {
                key: "NW-12".into(),
                new_tab: false,
            },
            serde_json::json!({ "type": "open", "key": "NW-12", "new_tab": false }),
        ),
        (
            IpcMessage::Open {
                key: "NW-12".into(),
                new_tab: true,
            },
            serde_json::json!({ "type": "open", "key": "NW-12", "new_tab": true }),
        ),
        (
            IpcMessage::Sync { full: true },
            serde_json::json!({ "type": "sync", "full": true }),
        ),
        (
            IpcMessage::Sync { full: false },
            serde_json::json!({ "type": "sync", "full": false }),
        ),
        (IpcMessage::Spaces, serde_json::json!({ "type": "spaces" })),
        (
            IpcMessage::Filters { space: None },
            serde_json::json!({ "type": "filters", "space": null }),
        ),
        (
            IpcMessage::Filters {
                space: Some("NW".into()),
            },
            serde_json::json!({ "type": "filters", "space": "NW" }),
        ),
        (
            IpcMessage::Views { level: None },
            serde_json::json!({ "type": "views", "level": null }),
        ),
        (
            IpcMessage::Go {
                level: "NW".into(),
                view: None,
                new_tab: false,
            },
            serde_json::json!({ "type": "go", "level": "NW", "view": null, "new_tab": false }),
        ),
        (
            IpcMessage::Go {
                level: "NW/Open bugs".into(),
                view: Some("Board".into()),
                new_tab: true,
            },
            serde_json::json!({
                "type": "go", "level": "NW/Open bugs", "view": "Board", "new_tab": true
            }),
        ),
        (
            IpcMessage::Me { on: None },
            serde_json::json!({ "type": "me", "on": null }),
        ),
        (
            IpcMessage::Me { on: Some(true) },
            serde_json::json!({ "type": "me", "on": true }),
        ),
        (
            IpcMessage::Layout {
                layout: Layout::Board,
            },
            serde_json::json!({ "type": "layout", "layout": "board" }),
        ),
        (
            IpcMessage::Search {
                text: "login page".into(),
            },
            serde_json::json!({ "type": "search", "text": "login page" }),
        ),
        (
            IpcMessage::Current { all: false },
            serde_json::json!({ "type": "current", "all": false }),
        ),
        (
            IpcMessage::Current { all: true },
            serde_json::json!({ "type": "current", "all": true }),
        ),
        (
            IpcMessage::ResetCache,
            serde_json::json!({ "type": "resetCache" }),
        ),
    ];
    #[cfg(debug_assertions)]
    cases.push((
        IpcMessage::Eval { js: "1 + 1".into() },
        serde_json::json!({ "type": "eval", "js": "1 + 1" }),
    ));
    #[cfg(debug_assertions)]
    cases.push((
        IpcMessage::DevDrift,
        serde_json::json!({ "type": "devDrift" }),
    ));
    #[cfg(debug_assertions)]
    cases.push((
        IpcMessage::DevSeedSynthetic { count: 5000 },
        serde_json::json!({ "type": "devSeedSynthetic", "count": 5000 }),
    ));
    for (message, wire) in cases {
        assert_eq!(serde_json::to_value(&message).unwrap(), wire, "{wire}");
        assert_eq!(
            serde_json::from_value::<IpcMessage>(wire.clone()).unwrap(),
            message,
            "{wire}"
        );
    }
}

#[test]
fn ipc_error_from_an_app_error_keeps_its_kind_and_display_text() {
    let cases = [
        (
            AppError::InvalidField {
                field: "title".into(),
                message: "must not be empty".into(),
            },
            IpcError::new(ErrorKind::InvalidInput, "`title`: must not be empty"),
        ),
        (
            AppError::Io("denied".into()),
            IpcError::new(ErrorKind::Io, "File error: denied"),
        ),
        (
            AppError::NotConnected("Connect to Jira first".into()),
            IpcError::new(ErrorKind::NotConnected, "Connect to Jira first"),
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(IpcError::from(error.clone()), expected, "{error:?}");
    }
}

#[test]
fn activate_without_hidden_deserializes_as_not_hidden() {
    let message: IpcMessage = serde_json::from_str(r#"{"type":"activate"}"#).unwrap();
    assert_eq!(message, IpcMessage::Activate { hidden: false });
}

#[test]
fn current_without_all_deserializes_as_the_active_tab_only() {
    let current: IpcMessage = serde_json::from_str(r#"{"type":"current"}"#).unwrap();
    assert_eq!(current, IpcMessage::Current { all: false });
    assert_eq!(current.kind(), "Current");
}

#[test]
fn open_and_go_without_new_tab_deserialize_as_the_same_tab() {
    let open: IpcMessage = serde_json::from_str(r#"{"type":"open","key":"NW-12"}"#).unwrap();
    assert_eq!(
        open,
        IpcMessage::Open {
            key: "NW-12".into(),
            new_tab: false
        }
    );
    let go: IpcMessage = serde_json::from_str(r#"{"type":"go","level":"NW","view":null}"#).unwrap();
    assert_eq!(
        go,
        IpcMessage::Go {
            level: "NW".into(),
            view: None,
            new_tab: false
        }
    );
}

#[test]
fn sync_without_full_deserializes_as_not_full() {
    let message: IpcMessage = serde_json::from_str(r#"{"type":"sync"}"#).unwrap();
    assert_eq!(message, IpcMessage::Sync { full: false });
}
