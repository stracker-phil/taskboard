//! What a launch or a deep link asks of the page, held in Burrow's `LaunchQueue` until the page listens.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use crate::events::LAUNCH_EVENT;
use crate::ipc::IpcMessage;
use crate::nav::Location;
use crate::state::AppState;
use crate::window;

/// Something the page acts on once it listens: from the launch that started the app, a later launch,
/// or a deep link.
#[derive(Serialize, Debug, Clone, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LaunchEvent {
    Error {
        message: String,
    },
    Activate,
    /// The full Issue view over `origin`, with the issue selected there (`taskboard open`).
    OpenIssue {
        id: String,
        origin: Location,
    },
    /// The current view's Me chip: on, off, or `None` to flip it (`taskboard me`).
    OnlyMine {
        on: Option<bool>,
    },
    /// The palette with the text typed in (a `search` link).
    Search {
        text: String,
    },
}

impl LaunchEvent {
    /// What a launch message asks of the page; `None` for a hidden activation and the CLI's requests.
    pub fn from_message(message: IpcMessage) -> Option<Self> {
        match message {
            IpcMessage::Error { message } => Some(Self::Error { message }),
            IpcMessage::Activate { hidden: false } | IpcMessage::Show { .. } => {
                Some(Self::Activate)
            }
            _ => None,
        }
    }
}

pub type LaunchQueue = burrow_core::launch::LaunchQueue<LaunchEvent>;

/// Also shows the window, except for a hidden activation.
pub fn queue(handle: &AppHandle, message: IpcMessage) {
    let show = !matches!(message, IpcMessage::Activate { hidden: true });
    if let Some(event) = LaunchEvent::from_message(message) {
        send(handle, event);
    }
    if show {
        window::show_main(handle);
    }
}

/// Hands the page a request and shows the window.
pub fn queue_event(handle: &AppHandle, event: LaunchEvent) {
    send(handle, event);
    window::show_main(handle);
}

/// Hands the page a request without touching the window.
pub fn send(handle: &AppHandle, event: LaunchEvent) {
    launches(handle).send(event, |event| deliver(handle, event));
}

/// The page listens: what was held reaches it in order.
pub fn listen(handle: &AppHandle) {
    launches(handle).listen(|event| deliver(handle, event));
}

/// The page is loading again: requests wait for its next `listen`.
pub fn hold(handle: &AppHandle) {
    launches(handle).hold();
}

fn launches(handle: &AppHandle) -> &LaunchQueue {
    &handle.state::<AppState>().inner().launches
}

fn deliver(handle: &AppHandle, event: LaunchEvent) {
    if let Err(e) = handle.emit_to(window::MAIN, LAUNCH_EVENT, event) {
        log::warn!("Couldn't hand the page a launch request: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::Layout;

    fn open_issue() -> LaunchEvent {
        LaunchEvent::OpenIssue {
            id: "10042".into(),
            origin: Location {
                list_id: 1,
                view_id: 2,
            },
        }
    }

    #[test]
    fn events_sent_before_listening_are_held_then_delivered_once_in_order() {
        let queue = LaunchQueue::default();
        let mut delivered = Vec::new();
        for event in [
            open_issue(),
            LaunchEvent::Activate,
            LaunchEvent::OnlyMine { on: Some(false) },
            LaunchEvent::Search {
                text: "login".into(),
            },
        ] {
            queue.send(event, |event| delivered.push(event));
        }
        assert_eq!(delivered, vec![]);
        assert!(!queue.is_listening());

        queue.listen(|event| delivered.push(event));
        assert!(queue.is_listening());
        assert_eq!(
            delivered,
            vec![
                open_issue(),
                LaunchEvent::Activate,
                LaunchEvent::OnlyMine { on: Some(false) },
                LaunchEvent::Search {
                    text: "login".into()
                }
            ]
        );

        let mut again = Vec::new();
        queue.listen(|event| again.push(event));
        assert_eq!(again, vec![]);
    }

    #[test]
    fn an_event_sent_after_listening_goes_straight_through() {
        let queue = LaunchQueue::default();
        queue.listen(|_| panic!("nothing was held"));
        let mut delivered = Vec::new();
        queue.send(LaunchEvent::Activate, |event| delivered.push(event));
        assert_eq!(delivered, vec![LaunchEvent::Activate]);
    }

    #[test]
    fn request_events_serialize_with_a_type_tag_and_camel_case_fields() {
        assert_eq!(
            serde_json::to_value(open_issue()).unwrap(),
            serde_json::json!({
                "type": "openIssue",
                "id": "10042",
                "origin": { "listId": 1, "viewId": 2 }
            })
        );
        for (on, wire) in [
            (
                Some(true),
                serde_json::json!({ "type": "onlyMine", "on": true }),
            ),
            (None, serde_json::json!({ "type": "onlyMine", "on": null })),
        ] {
            assert_eq!(
                serde_json::to_value(LaunchEvent::OnlyMine { on }).unwrap(),
                wire,
                "{on:?}"
            );
        }
    }

    #[test]
    fn error_message_becomes_an_error_event() {
        assert_eq!(
            LaunchEvent::from_message(IpcMessage::Error {
                message: "boom".into()
            }),
            Some(LaunchEvent::Error {
                message: "boom".into()
            })
        );
    }

    #[test]
    fn visible_activation_becomes_an_activate_event() {
        assert_eq!(
            LaunchEvent::from_message(IpcMessage::Activate { hidden: false }),
            Some(LaunchEvent::Activate)
        );
    }

    #[test]
    fn hidden_activation_produces_no_event() {
        assert_eq!(
            LaunchEvent::from_message(IpcMessage::Activate { hidden: true }),
            None
        );
    }

    #[test]
    fn show_becomes_an_activate_event_whether_or_not_it_focuses() {
        for focus in [true, false] {
            assert_eq!(
                LaunchEvent::from_message(IpcMessage::Show { focus }),
                Some(LaunchEvent::Activate),
                "focus {focus}"
            );
        }
    }

    #[test]
    fn messages_for_the_cli_only_produce_no_event() {
        let messages = [
            IpcMessage::Hide,
            IpcMessage::Quit,
            IpcMessage::Status,
            IpcMessage::Open {
                key: "NW-12".into(),
                new_tab: false,
            },
            IpcMessage::Spaces,
            IpcMessage::Filters { space: None },
            IpcMessage::Views { level: None },
            IpcMessage::Go {
                level: "NW".into(),
                view: Some("Board".into()),
                new_tab: false,
            },
            IpcMessage::Me { on: Some(true) },
            IpcMessage::Layout {
                layout: Layout::Table,
            },
            IpcMessage::Search {
                text: "login".into(),
            },
            IpcMessage::Sync { full: true },
            IpcMessage::ResetCache,
        ];
        for message in messages {
            assert_eq!(
                LaunchEvent::from_message(message.clone()),
                None,
                "{message:?}"
            );
        }
    }

    #[cfg(debug_assertions)]
    #[test]
    fn eval_produces_no_event() {
        assert_eq!(
            LaunchEvent::from_message(IpcMessage::Eval { js: "1".into() }),
            None
        );
    }

    #[test]
    fn launch_events_serialize_with_a_type_tag() {
        assert_eq!(
            serde_json::to_value(LaunchEvent::Error {
                message: "boom".into()
            })
            .unwrap(),
            serde_json::json!({ "type": "error", "message": "boom" })
        );
        assert_eq!(
            serde_json::to_value(LaunchEvent::Activate).unwrap(),
            serde_json::json!({ "type": "activate" })
        );
    }
}
