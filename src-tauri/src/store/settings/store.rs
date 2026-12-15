//! `settings.json` on disk.

use std::path::{Path, PathBuf};

use burrow_core::json_file::Loaded;

use super::Settings;
use super::notifications::old_notify_about;
use crate::error::{AppError, AppResult};
use crate::store::json_store::JsonStore;

pub const FILE_NAME: &str = "settings.json";

#[derive(Clone)]
pub struct SettingsStore {
    store: JsonStore<Settings>,
    moved_aside: Option<PathBuf>,
}

impl SettingsStore {
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FILE_NAME);
        let notify_about = old_notify_about(&path);
        let (store, loaded) =
            JsonStore::open_reported(path, move |s: Settings| s.loaded(notify_about));
        let moved_aside = match loaded {
            Loaded::MovedAside { to } => Some(to),
            _ => None,
        };
        Self { store, moved_aside }
    }

    /// Where a broken settings file was moved at launch; the app started from defaults then.
    pub fn moved_aside(&self) -> Option<&Path> {
        self.moved_aside.as_deref()
    }

    pub fn get(&self) -> Settings {
        self.store.read(Settings::clone)
    }

    /// Changes the settings in place and returns what was saved.
    pub async fn edit(
        &self,
        change: impl FnOnce(&mut Settings) + Send + 'static,
    ) -> AppResult<Settings> {
        self.store
            .update_async(move |current| {
                change(current);
                current.clone()
            })
            .await
            .map_err(AppError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jira::capability::Capability;
    use crate::pins::PinDuration;
    use crate::store::settings::{
        Appearance, Behaviour, Connection, MAX_SEEN_AFTER_SECONDS, Notifications, NotifyEvent,
        SyncSettings,
    };
    use crate::test_support::temp_config_dir;
    use crate::views::IssueOpening;
    use std::fs;

    fn file_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn without_a_file_the_defaults_load_and_nothing_is_created() {
        let dir = temp_config_dir();
        assert_eq!(SettingsStore::open(dir.path()).get(), Settings::default());
        assert!(file_names(dir.path()).is_empty());
    }

    #[test]
    fn unknown_keys_load_and_the_file_is_not_quarantined() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"fromTheFuture": {"enabled": true}}"#,
        )
        .unwrap();

        assert_eq!(SettingsStore::open(dir.path()).get(), Settings::default());
        assert_eq!(file_names(dir.path()), vec![FILE_NAME.to_string()]);
    }

    #[test]
    fn a_corrupt_file_reports_where_it_was_moved() {
        let dir = temp_config_dir();
        fs::write(dir.path().join(FILE_NAME), "{ not json").unwrap();

        let store = SettingsStore::open(dir.path());

        let moved = store.moved_aside().expect("moved aside");
        assert_eq!(moved.parent(), Some(dir.path()));
        assert_ne!(moved.file_name().unwrap(), FILE_NAME);
        assert!(moved.exists());
    }

    #[test]
    fn a_missing_or_readable_file_reports_nothing_moved() {
        let missing = temp_config_dir();
        assert_eq!(SettingsStore::open(missing.path()).moved_aside(), None);

        let valid = temp_config_dir();
        fs::write(valid.path().join(FILE_NAME), "{}").unwrap();
        assert_eq!(SettingsStore::open(valid.path()).moved_aside(), None);
    }

    #[test]
    fn a_corrupt_file_loads_defaults_and_is_moved_to_a_backup() {
        let dir = temp_config_dir();
        fs::write(dir.path().join(FILE_NAME), "{ not json").unwrap();

        assert_eq!(SettingsStore::open(dir.path()).get(), Settings::default());

        let names = file_names(dir.path());
        assert_eq!(names.len(), 1);
        assert!(
            names[0].starts_with("settings.json.") && names[0].ends_with(".corrupt"),
            "{names:?}"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(&names[0])).unwrap(),
            "{ not json"
        );
    }

    fn connected() -> Connection {
        Connection {
            site_url: "https://example.atlassian.net/".into(),
            email: "alex.morgan@example.com".into(),
            display_name: Some("Alex Morgan".into()),
            ..Connection::default()
        }
    }

    async fn store_with_connection_and_sync(dir: &Path) -> SettingsStore {
        let store = SettingsStore::open(dir);
        store
            .edit(|s| {
                s.connection = connected();
                s.sync.focused_minutes = 10;
                s.sync.scope_override = Some("project = NW".into());
            })
            .await
            .unwrap();
        store
    }

    #[tokio::test]
    async fn edit_changes_the_settings_returns_them_and_persists_them() {
        let dir = temp_config_dir();
        let store = SettingsStore::open(dir.path());

        let saved = store.edit(|s| s.sync.keep_done_days = 30).await.unwrap();

        let expected = Settings {
            sync: SyncSettings {
                keep_done_days: 30,
                ..SyncSettings::default()
            },
            ..Settings::default()
        };
        assert_eq!(saved, expected);
        assert_eq!(store.get(), expected);
        assert_eq!(SettingsStore::open(dir.path()).get(), expected);
    }

    #[test]
    fn a_file_without_appearance_reads_as_system() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"sync":{"focusedMinutes":10}}"#,
        )
        .unwrap();

        let settings = SettingsStore::open(dir.path()).get();

        assert_eq!(settings.appearance, Appearance::System);
        assert_eq!(settings.sync.focused_minutes, 10);
    }

    #[tokio::test]
    async fn each_appearance_round_trips_through_the_store_and_the_file() {
        let dir = temp_config_dir();
        let store = SettingsStore::open(dir.path());
        for (appearance, name) in [
            (Appearance::Light, "light"),
            (Appearance::Dark, "dark"),
            (Appearance::System, "system"),
        ] {
            let saved = store
                .edit(move |s| s.appearance = appearance)
                .await
                .unwrap();

            assert_eq!(saved.appearance, appearance, "{name}");
            assert_eq!(store.get().appearance, appearance, "{name}");
            assert_eq!(
                SettingsStore::open(dir.path()).get().appearance,
                appearance,
                "{name}"
            );
            let file: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(dir.path().join(FILE_NAME)).unwrap())
                    .unwrap();
            assert_eq!(file["appearance"], serde_json::json!(name), "{name}");
        }
    }

    #[tokio::test]
    async fn an_edit_that_changes_nothing_writes_nothing() {
        let fresh = temp_config_dir();
        let store = SettingsStore::open(fresh.path());
        store.edit(|_| {}).await.unwrap();
        assert!(file_names(fresh.path()).is_empty());

        let dir = temp_config_dir();
        let store = SettingsStore::open(dir.path());
        store
            .edit(|s| s.appearance = Appearance::Dark)
            .await
            .unwrap();
        let before = fs::read(dir.path().join(FILE_NAME)).unwrap();

        store
            .edit(|s| s.appearance = Appearance::Dark)
            .await
            .unwrap();

        assert_eq!(fs::read(dir.path().join(FILE_NAME)).unwrap(), before);
        assert_eq!(file_names(dir.path()), vec![FILE_NAME.to_string()]);
    }

    #[test]
    fn an_unknown_appearance_in_the_file_reads_as_system_and_keeps_the_rest() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"appearance":"sepia","sync":{"focusedMinutes":10}}"#,
        )
        .unwrap();

        let settings = SettingsStore::open(dir.path()).get();

        assert_eq!(
            settings,
            Settings {
                appearance: Appearance::System,
                sync: SyncSettings {
                    focused_minutes: 10,
                    ..SyncSettings::default()
                },
                ..Settings::default()
            }
        );
        assert_eq!(file_names(dir.path()), vec![FILE_NAME.to_string()]);
    }

    #[tokio::test]
    async fn changing_the_appearance_keeps_the_connection_and_sync_settings() {
        let dir = temp_config_dir();
        let store = store_with_connection_and_sync(dir.path()).await;
        let stored = store.get();

        let saved = store
            .edit(|s| s.appearance = Appearance::Dark)
            .await
            .unwrap();

        assert_eq!(
            saved,
            Settings {
                appearance: Appearance::Dark,
                ..stored
            }
        );
        assert_eq!(saved.connection, connected());
        assert_eq!(saved.sync.focused_minutes, 10);
        assert_eq!(saved.sync.scope_override.as_deref(), Some("project = NW"));
        assert_eq!(SettingsStore::open(dir.path()).get(), saved);
    }

    #[test]
    fn a_file_without_accent_reads_as_system() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"sync":{"focusedMinutes":10}}"#,
        )
        .unwrap();

        let settings = SettingsStore::open(dir.path()).get();

        assert_eq!(settings.accent, crate::look::Accent::System);
        assert_eq!(settings.sync.focused_minutes, 10);
    }

    #[test]
    fn an_old_accent_name_in_the_file_reads_as_its_nearest_hue() {
        let dir = temp_config_dir();
        fs::write(dir.path().join(FILE_NAME), r#"{"accent":"pink"}"#).unwrap();

        let settings = SettingsStore::open(dir.path()).get();

        assert_eq!(settings.accent, crate::look::Accent::Magenta);
    }

    #[tokio::test]
    async fn the_accent_round_trips_through_the_store_and_the_file() {
        use crate::look::Accent;
        for (accent, name) in [(Accent::Teal, "teal"), (Accent::Graphite, "graphite")] {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());

            let saved = store.edit(move |s| s.accent = accent).await.unwrap();

            assert_eq!(saved.accent, accent, "{name}");
            assert_eq!(store.get().accent, accent, "{name}");
            assert_eq!(
                SettingsStore::open(dir.path()).get().accent,
                accent,
                "{name}"
            );
            let file: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(dir.path().join(FILE_NAME)).unwrap())
                    .unwrap();
            assert_eq!(file["accent"], serde_json::json!(name), "{name}");
        }
    }

    #[test]
    fn an_unknown_accent_in_the_file_reads_as_system_and_keeps_the_rest() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"accent":"chartreuse","sync":{"focusedMinutes":10}}"#,
        )
        .unwrap();

        let settings = SettingsStore::open(dir.path()).get();

        assert_eq!(
            settings,
            Settings {
                sync: SyncSettings {
                    focused_minutes: 10,
                    ..SyncSettings::default()
                },
                ..Settings::default()
            }
        );
    }

    #[test]
    fn settings_serialize_with_the_camel_case_appearance() {
        let settings = Settings {
            appearance: Appearance::Light,
            ..Settings::default()
        };

        assert_eq!(
            serde_json::to_value(&settings).unwrap()["appearance"],
            serde_json::json!("light")
        );
    }

    #[test]
    fn a_file_without_behavior_reads_as_two_seconds_and_until_unpinned() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"sync":{"focusedMinutes":10}}"#,
        )
        .unwrap();

        let settings = SettingsStore::open(dir.path()).get();

        assert_eq!(
            settings.behaviour,
            Behaviour {
                seen_after_seconds: 2,
                pin_default: PinDuration::UntilUnpinned,
                open_issues_in: IssueOpening::Preview,
                allow_jira_changes: false,
                disabled_changes: Vec::new(),
                me_rules: crate::me_mode::default_rules(),
            }
        );
    }

    #[test]
    fn a_file_without_me_rules_reads_as_the_default_rules_all_off() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"behaviour":{"allowJiraChanges":true}}"#,
        )
        .unwrap();

        let behaviour = SettingsStore::open(dir.path()).get().behaviour;

        assert_eq!(behaviour.me_rules, crate::me_mode::default_rules());
        assert!(behaviour.me_rules.iter().all(|rule| !rule.on));
    }

    #[test]
    fn the_default_behavior_opens_issues_in_the_preview() {
        assert_eq!(Behaviour::default().open_issues_in, IssueOpening::Preview);
    }

    #[test]
    fn a_behavior_serializes_the_opening_choice_as_open_issues_in() {
        for (opening, text) in [
            (IssueOpening::Preview, "preview"),
            (IssueOpening::Full, "full"),
        ] {
            let behaviour = Behaviour {
                open_issues_in: opening,
                ..Behaviour::default()
            };

            assert_eq!(
                serde_json::to_value(behaviour).unwrap()["openIssuesIn"],
                serde_json::json!(text),
                "{text}"
            );
        }
    }

    #[test]
    fn a_behavior_in_the_file_without_the_opening_choice_reads_as_preview() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"behaviour":{"seenAfterSeconds":4,"pinDefault":"week"}}"#,
        )
        .unwrap();

        let behaviour = SettingsStore::open(dir.path()).get().behaviour;

        assert_eq!(
            behaviour,
            Behaviour {
                seen_after_seconds: 4,
                pin_default: PinDuration::Week,
                open_issues_in: IssueOpening::Preview,
                allow_jira_changes: false,
                disabled_changes: Vec::new(),
                me_rules: crate::me_mode::default_rules(),
            }
        );
    }

    #[test]
    fn the_opening_choice_in_the_file_is_read_and_an_unknown_one_reads_as_preview() {
        for (text, expected) in [
            ("full", IssueOpening::Full),
            ("preview", IssueOpening::Preview),
            ("sidebar", IssueOpening::Preview),
        ] {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join(FILE_NAME),
                format!(r#"{{"behaviour":{{"openIssuesIn":"{text}"}}}}"#),
            )
            .unwrap();

            let behaviour = SettingsStore::open(dir.path()).get().behaviour;

            assert_eq!(behaviour.open_issues_in, expected, "{text}");
        }
    }

    #[tokio::test]
    async fn the_behavior_round_trips_through_the_store_and_the_file() {
        let dir = temp_config_dir();
        let store = SettingsStore::open(dir.path());
        let behaviour = Behaviour {
            seen_after_seconds: 5,
            pin_default: PinDuration::TwoDays,
            open_issues_in: IssueOpening::Full,
            allow_jira_changes: true,
            disabled_changes: vec![Capability::Comment, Capability::AddWebLink],
            me_rules: vec![
                crate::me_mode::MeRule {
                    rule: crate::me_mode::MeMatch::Mentioned,
                    on: true,
                },
                crate::me_mode::MeRule {
                    rule: crate::me_mode::MeMatch::Field {
                        field: "customfield_10071".into(),
                    },
                    on: false,
                },
            ],
        };
        let stored = behaviour.clone();

        let saved = store.edit(move |s| s.behaviour = stored).await.unwrap();

        assert_eq!(saved.behaviour, behaviour);
        assert_eq!(store.get().behaviour, behaviour);
        assert_eq!(SettingsStore::open(dir.path()).get().behaviour, behaviour);
        let file: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.path().join(FILE_NAME)).unwrap()).unwrap();
        assert_eq!(
            file["behaviour"],
            serde_json::json!({"seenAfterSeconds": 5, "pinDefault": "twoDays", "openIssuesIn": "full", "allowJiraChanges": true, "disabledChanges": ["comment", "addWebLink"], "meRules": [{"rule": {"kind": "mentioned"}, "on": true}, {"rule": {"kind": "field", "field": "customfield_10071"}, "on": false}]})
        );
    }

    #[test]
    fn a_behavior_in_the_file_without_disabled_changes_reads_as_none_disabled() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"behaviour":{"allowJiraChanges":true}}"#,
        )
        .unwrap();

        let behaviour = SettingsStore::open(dir.path()).get().behaviour;

        assert!(behaviour.allow_jira_changes);
        assert_eq!(behaviour.disabled_changes, Vec::<Capability>::new());
    }

    #[test]
    fn a_seen_delay_above_the_maximum_in_the_file_loads_as_the_maximum() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"behaviour":{"seenAfterSeconds":99,"pinDefault":"week"}}"#,
        )
        .unwrap();

        let behaviour = SettingsStore::open(dir.path()).get().behaviour;

        assert_eq!(
            behaviour,
            Behaviour {
                seen_after_seconds: MAX_SEEN_AFTER_SECONDS,
                pin_default: PinDuration::Week,
                open_issues_in: IssueOpening::Preview,
                allow_jira_changes: false,
                disabled_changes: Vec::new(),
                me_rules: crate::me_mode::default_rules(),
            }
        );
        assert_eq!(MAX_SEEN_AFTER_SECONDS, 10);
    }

    #[test]
    fn an_unknown_pin_default_in_the_file_reads_as_until_unpinned_and_keeps_the_rest() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"behaviour":{"seenAfterSeconds":4,"pinDefault":"fortnight"},"sync":{"focusedMinutes":10}}"#,
        )
        .unwrap();

        let settings = SettingsStore::open(dir.path()).get();

        assert_eq!(
            settings,
            Settings {
                behaviour: Behaviour {
                    seen_after_seconds: 4,
                    pin_default: PinDuration::UntilUnpinned,
                    open_issues_in: IssueOpening::Preview,
                    allow_jira_changes: false,
                    disabled_changes: Vec::new(),
                    me_rules: crate::me_mode::default_rules(),
                },
                sync: SyncSettings {
                    focused_minutes: 10,
                    ..SyncSettings::default()
                },
                ..Settings::default()
            }
        );
        assert_eq!(file_names(dir.path()), vec![FILE_NAME.to_string()]);
    }

    fn written_file(dir: &Path) -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(dir.join(FILE_NAME)).unwrap()).unwrap()
    }

    #[test]
    fn an_old_choice_of_nothing_loads_with_the_macos_events_off() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"behaviour":{"notifyAbout":"nothing"}}"#,
        )
        .unwrap();

        let notifications = SettingsStore::open(dir.path()).get().notifications;

        assert_eq!(
            notifications,
            Notifications {
                mac: Vec::new(),
                ..Notifications::default()
            }
        );
    }

    #[test]
    fn the_other_old_choices_load_the_default_notifications() {
        for about in ["mentionsAndAssignments", "myIssues"] {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join(FILE_NAME),
                format!(r#"{{"behaviour":{{"notifyAbout":"{about}"}}}}"#),
            )
            .unwrap();

            assert_eq!(
                SettingsStore::open(dir.path()).get().notifications,
                Notifications::default(),
                "{about}"
            );
        }
    }

    #[test]
    fn a_file_with_notifications_ignores_the_old_choice() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"behaviour":{"notifyAbout":"nothing"},"notifications":{"mac":["newComment"]}}"#,
        )
        .unwrap();

        let notifications = SettingsStore::open(dir.path()).get().notifications;

        assert_eq!(
            notifications,
            Notifications {
                mac: vec![NotifyEvent::NewComment],
                ..Notifications::default()
            }
        );
    }

    #[tokio::test]
    async fn the_old_choice_is_not_written_back_and_the_converted_notifications_stay() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"behaviour":{"notifyAbout":"nothing"}}"#,
        )
        .unwrap();
        let store = SettingsStore::open(dir.path());

        store.edit(|s| s.sync.keep_done_days = 30).await.unwrap();

        let file = written_file(dir.path());
        assert_eq!(file["behaviour"].get("notifyAbout"), None);
        assert_eq!(file["notifications"]["mac"], serde_json::json!([]));
        assert_eq!(
            SettingsStore::open(dir.path()).get().notifications.mac,
            Vec::<NotifyEvent>::new()
        );
    }

    #[test]
    fn an_out_of_range_value_in_the_file_is_repaired_and_the_rest_stays_default() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join(FILE_NAME),
            r#"{"sync":{"focusedMinutes":0}}"#,
        )
        .unwrap();

        let settings = SettingsStore::open(dir.path()).get();

        assert_eq!(
            settings,
            Settings {
                sync: SyncSettings {
                    focused_minutes: 1,
                    ..SyncSettings::default()
                },
                ..Settings::default()
            }
        );
    }
}
