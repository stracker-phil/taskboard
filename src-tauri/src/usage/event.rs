//! What one line of the usage log says.

use chrono::{DateTime, SecondsFormat, TimeZone};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The longest text a line keeps.
const MAX_TEXT: usize = 80;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum LaunchHow {
    /// Finder, the Dock or Spotlight.
    Dock,
    Login,
    Cli,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum WindowAction {
    Open,
    Focus,
    Close,
}

/// Where a command came from.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum Via {
    Key,
    Menu,
    Palette,
    Notification,
    Cli,
    Link,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum OverlayAction {
    Open,
    Close,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum UsageEvent {
    Launch {
        how: LaunchHow,
    },
    Quit,
    /// `main` or `settings`.
    Window {
        name: String,
        action: WindowAction,
    },
    /// The kind of page shown (`issue`, `list/board`, `settings/shortcuts`), never which issue or list.
    View {
        route: String,
    },
    Command {
        id: String,
        via: Via,
    },
    /// A sheet or popover opening or closing.
    Overlay {
        kind: String,
        action: OverlayAction,
    },
    /// The kind of an error toast the owner saw.
    Error {
        kind: String,
    },
}

impl UsageEvent {
    /// Cleans the text of the events a page may send; None for the ones only Rust reports.
    pub fn from_page(self) -> Option<Self> {
        match self {
            Self::View { route } => Some(Self::View {
                route: clean_text(&route),
            }),
            Self::Command { id, via } => Some(Self::Command {
                id: usage_id(&id),
                via,
            }),
            Self::Overlay { kind, action } => Some(Self::Overlay {
                kind: clean_text(&kind),
                action,
            }),
            Self::Error { kind } => Some(Self::Error {
                kind: clean_text(&kind),
            }),
            Self::Launch { .. } | Self::Quit | Self::Window { .. } => None,
        }
    }
}

fn clean_text(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | ':'))
        .take(MAX_TEXT)
        .collect()
}

/// A command id without the argument of a family (`issue:open:NW-1` is `issue:open`).
pub fn usage_id(id: &str) -> String {
    let id = clean_text(id);
    match id.match_indices(':').nth(1) {
        Some((cut, _)) => id[..cut].to_string(),
        None => id,
    }
}

#[derive(Serialize)]
struct Line<'a> {
    v: u8,
    at: String,
    app: &'static str,
    build: &'static str,
    #[serde(flatten)]
    event: &'a UsageEvent,
}

/// Writes `at` with its own offset, so the line reads in local time.
pub fn line<Tz: TimeZone>(event: &UsageEvent, at: DateTime<Tz>) -> String
where
    Tz::Offset: std::fmt::Display,
{
    let line = Line {
        v: 1,
        at: at.to_rfc3339_opts(SecondsFormat::Secs, false),
        app: "taskboard",
        build: env!("CARGO_PKG_VERSION"),
        event,
    };
    serde_json::to_string(&line).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, TimeZone};
    use serde_json::json;

    use super::*;

    fn parsed_line(event: &UsageEvent) -> serde_json::Value {
        let at = FixedOffset::east_opt(3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 15, 9, 30, 5)
            .unwrap();
        serde_json::from_str(&line(event, at)).unwrap()
    }

    fn command(id: &str, via: Via) -> UsageEvent {
        UsageEvent::Command { id: id.into(), via }
    }

    #[test]
    fn a_command_line_carries_the_envelope_and_the_flattened_event() {
        let event = command("page:issue.openInJira", Via::Palette);
        assert_eq!(
            parsed_line(&event),
            json!({
                "v": 1,
                "at": "2026-12-15T09:30:05+01:00",
                "app": "taskboard",
                "build": env!("CARGO_PKG_VERSION"),
                "event": "command",
                "id": "page:issue.openInJira",
                "via": "palette",
            })
        );
    }

    #[test]
    fn a_quit_line_has_only_the_event_tag_besides_the_envelope() {
        assert_eq!(
            parsed_line(&UsageEvent::Quit),
            json!({
                "v": 1,
                "at": "2026-12-15T09:30:05+01:00",
                "app": "taskboard",
                "build": env!("CARGO_PKG_VERSION"),
                "event": "quit",
            })
        );
    }

    #[test]
    fn a_line_is_a_single_line_of_text() {
        let text = line(&command("a", Via::Key), chrono::Utc::now());
        assert!(!text.contains('\n'));
    }

    #[test]
    fn the_argument_of_a_command_family_is_dropped() {
        for (id, expected) in [
            ("issue:open:NW-1", "issue:open"),
            ("page:issue.openInJira", "page:issue.openInJira"),
            ("app:settings:meMode", "app:settings"),
            ("app:settings", "app:settings"),
            ("sync:refresh", "sync:refresh"),
        ] {
            assert_eq!(usage_id(id), expected, "{id}");
        }
    }

    #[test]
    fn an_id_keeps_only_id_characters_and_at_most_80() {
        assert_eq!(usage_id("a b\n<c>é;d/e_f-g.h"), "abcd/e_f-g.h");
        assert_eq!(usage_id(&"x".repeat(200)), "x".repeat(80));
    }

    #[test]
    fn page_text_is_cleaned_like_an_id() {
        let long = "k".repeat(100);
        let cases = [
            (
                UsageEvent::View {
                    route: "list/board ?x=1".into(),
                },
                UsageEvent::View {
                    route: "list/boardx1".into(),
                },
            ),
            (
                UsageEvent::Overlay {
                    kind: "sheet<b>".into(),
                    action: OverlayAction::Open,
                },
                UsageEvent::Overlay {
                    kind: "sheetb".into(),
                    action: OverlayAction::Open,
                },
            ),
            (
                UsageEvent::Error { kind: long.clone() },
                UsageEvent::Error {
                    kind: "k".repeat(80),
                },
            ),
            (
                command("issue:open:NW-1 ", Via::Key),
                command("issue:open", Via::Key),
            ),
        ];
        for (from_page, expected) in cases {
            let shown = format!("{from_page:?}");
            assert_eq!(from_page.from_page(), Some(expected), "{shown}");
        }
    }

    #[test]
    fn the_page_cannot_report_launch_quit_or_window_events() {
        for event in [
            UsageEvent::Launch {
                how: LaunchHow::Dock,
            },
            UsageEvent::Quit,
            UsageEvent::Window {
                name: "main".into(),
                action: WindowAction::Open,
            },
        ] {
            let shown = format!("{event:?}");
            assert_eq!(event.from_page(), None, "{shown}");
        }
    }
}
