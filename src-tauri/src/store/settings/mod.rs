//! Taskboard's configuration in `settings.json`. Missing keys read as their defaults, so a hand-edited file
//! with a missing part keeps the rest.

mod connection;
mod notifications;
mod store;
mod sync;

use crate::me_mode::{MeRule, default_rules};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::jira::capability::Capability;
use crate::look::Accent;
use crate::pins::PinDuration;
use crate::views::IssueOpening;

pub use connection::Connection;
pub use notifications::{
    Channel, Involvement, Notifications, NotifyAbout, NotifyEvent, NotifyScope,
};
pub use store::{FILE_NAME as SETTINGS_FILE, SettingsStore};
pub use sync::SyncSettings;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Changed only through the connection commands, which validate it.
    pub connection: Connection,
    /// Changed only through the sync commands, which validate it.
    pub sync: SyncSettings,
    pub appearance: Appearance,
    pub accent: Accent,
    pub behaviour: Behaviour,
    /// Changed only through `notifications_save`, which settles the recorded changes again.
    pub notifications: Notifications,
    pub privacy: Privacy,
}

/// Settings → Privacy & Data.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(default, rename_all = "camelCase")]
pub struct Privacy {
    /// Whether the usage log records (`usage`); on by default.
    pub record_usage: bool,
}

impl Default for Privacy {
    fn default() -> Self {
        Self { record_usage: true }
    }
}

/// How long an open issue takes to count as seen, the most a delay can be.
pub const MAX_SEEN_AFTER_SECONDS: u8 = 10;

/// How issues and pins behave by default (Settings → General).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(default, rename_all = "camelCase")]
pub struct Behaviour {
    /// An issue open in the peek or Issue view this long counts as seen; 0 at once.
    pub seen_after_seconds: u8,
    /// What a new pin starts with.
    pub pin_default: PinDuration,
    /// What a click on an issue opens in views that don't choose.
    pub open_issues_in: IssueOpening,
    /// Whether Taskboard may change Jira; off by default.
    pub allow_jira_changes: bool,
    /// Kinds of change switched off while changes to Jira are on (`jira::capability`).
    pub disabled_changes: Vec<Capability>,
    /// What else Me mode counts as mine, besides issues assigned to me; in the Me popup's order.
    pub me_rules: Vec<MeRule>,
}

impl Default for Behaviour {
    fn default() -> Self {
        Self {
            seen_after_seconds: 2,
            pin_default: PinDuration::UntilUnpinned,
            open_issues_in: IssueOpening::Preview,
            allow_jira_changes: false,
            disabled_changes: Vec::new(),
            me_rules: default_rules(),
        }
    }
}

/// Light or dark: following macOS (the default) or fixed.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
    Light,
    Dark,
    /// Also what an unknown value in the file reads as, so the rest of the file stays.
    #[default]
    #[serde(other)]
    System,
}

impl Settings {
    /// As loaded from a file, with an old `notifyAbout` (`old_notify_about`) carried over.
    fn loaded(mut self, notify_about: Option<NotifyAbout>) -> Self {
        if let Some(about) = notify_about {
            self.notifications = Notifications::from_notify_about(about);
        }
        self.repaired()
    }

    fn repaired(self) -> Self {
        Self {
            sync: self.sync.clamped(),
            notifications: self.notifications.tidied(),
            behaviour: Behaviour {
                seen_after_seconds: self
                    .behaviour
                    .seen_after_seconds
                    .min(MAX_SEEN_AFTER_SECONDS),
                ..self.behaviour
            },
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Settings {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn usage_recording_is_on_when_the_file_has_no_privacy_part() {
        assert!(read("{}").privacy.record_usage);
        assert!(Settings::default().privacy.record_usage);
    }

    #[test]
    fn usage_recording_is_on_when_the_privacy_part_is_empty() {
        assert!(read(r#"{"privacy":{}}"#).privacy.record_usage);
    }

    #[test]
    fn usage_recording_reads_off_from_the_file() {
        assert!(
            !read(r#"{"privacy":{"recordUsage":false}}"#)
                .privacy
                .record_usage
        );
    }

    #[test]
    fn privacy_is_sent_to_the_page_as_record_usage() {
        let value = serde_json::to_value(Privacy::default()).unwrap();
        assert_eq!(value, serde_json::json!({ "recordUsage": true }));
    }
}
